//! The left column: the projects, and under them the file tree of the one that is selected. Also the screens shown
//! where the panels would be: the welcome screen, and the one for a machine without Git.

use super::components::{self, ViewState};
use super::file_tree;
use crate::app::project::ProjectId;
use crate::app::project_tree;
use crate::app::{self, ids, App, MenuItem, PlatformRequest, Popup};
use crate::core::lang::l;
use crate::core::lf;
use crate::geom::{Color, Point, Rect, Size};
use crate::icons::Icon;
use crate::input::{Event, Key, MouseButton};
use crate::paint::{Overflow, Weight};
use crate::platform::Platform;
use crate::text_field::FieldOutcome;
use crate::ui::{Align, Id, Response, Ui};
use crate::widgets::{badge, button, button_width, icon_button, scroll_area, splitter_clicks, ButtonKind};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ROW_SPACING: f32 = 2.0;
const BOTTOM_PADDING: f32 = 6.0;
/// The file tree's least: its filter bar and the path bar under it, so it can be put nearly out of the way and still
/// be found.
const TREE_MINIMUM: f32 = 56.0;

pub fn sidebar(app: &mut App, vs: &mut ViewState, ui: &mut Ui, platform: &mut dyn Platform, rect: Rect) {
    let t = ui.theme;
    if app.icon_thumbnailer.is_none() {
        app.icon_thumbnailer = Some(platform.thumbnailer());
    }
    ui.fill(rect, t.sidebar);
    let mut area = rect;

    // All that shows (#43): a top bar of its own holds the layout button, clear of the caption buttons.
    if app.hosts_switches(crate::layout::Region::Sidebar) {
        let bar = area.take_top(super::caption::bar_height(ui));
        let right = bar.right() - t.s(8.0) - app.caption_width;
        super::layout_switches::button(app, ui, right, bar.center().y, true);
    }

    // With the projects as tabs (#64) or pictures (#148) of their own, the sidebar holds what is in the tab on screen and
    // the file tree, unless that is a tab of the list (#167).
    let tabs = app.has_project_tabs();
    if !tabs {
        // The header: a caption, the search button and the add button.
        let header = area.take_top(t.s(34.0));
        // Expand All and Collapse All only once something can fold (#132): a plain list looks as it always did.
        let folds = app.has_folding_projects();
        let label_w = header.w - t.s(if folds { 142.0 } else { 88.0 });
        components::section_label(ui, header.x + t.s(16.0), header.center().y + t.s(1.0), label_w, &l("Projects", "项目"));
        let b = Rect::new(header.right() - t.s(8.0) - t.s(26.0), header.center().y - t.s(12.0) + t.s(1.0), t.s(26.0), t.s(24.0));
        add_button(app, ui, b);
        let s = Rect::new(b.x - t.s(1.0) - b.w, b.y, b.w, b.h);
        if folds {
            let collapse = Rect::new(s.x - t.s(1.0) - b.w, b.y, b.w, b.h);
            let expand = Rect::new(collapse.x - t.s(1.0) - b.w, b.y, b.w, b.h);
            let (can_expand, can_collapse) = (app.can_expand_all_projects(), app.can_collapse_all_projects());
            if icon_button(ui, Id::new("projects-expand"), expand, Icon::ArrowExpandAll, &l("Expand All", "全部展开"), can_expand, false).clicked {
                app.expand_all_projects();
            }
            if icon_button(ui, Id::new("projects-collapse"), collapse, Icon::ArrowCollapseAll, &l("Collapse All", "全部折叠"), can_collapse, false)
                .clicked
            {
                app.collapse_all_projects();
            }
        }
        let searching = app.project_search.is_some();
        if icon_button(ui, Id::new("search-projects"), s, Icon::Search, &l("Search Projects", "搜索项目"), true, searching).clicked {
            if searching {
                app.end_project_search();
            } else {
                app.project_search = Some(Default::default());
                app.project_search_from_list = false;
                app.focus_request = Some(ids::project_search());
            }
        }
        if app.project_search.is_some() {
            let row = area.take_top(t.s(32.0));
            search_field(app, ui, platform, Rect::new(row.x + t.s(8.0), row.y, row.w - t.s(16.0), t.s(26.0)));
        }
    }

    let footer = area.take_bottom(t.s(34.0));
    ui.hline(footer.x, footer.y, footer.w, t.hairline.alpha(0.5));
    sidebar_footer(app, ui, footer);

    if app.vscode_launch.open {
        app.update_vscode_launch();
        let height = t.s(210.0).min(area.h * 0.4);
        let run = area.take_bottom(height);
        ui.hline(run.x, run.y, run.w, t.hairline);
        ui.clipped(run, |ui| super::vscode_launch::panel(app, vs, ui, run));
    }

    let shows_tree = app.current_project().is_some() && !app.needs_missing_git() && !app.settings.tree_in_list;
    if tabs {
        // The tab's projects take the room they need, over the file tree up to about a third, and scroll past that.
        let Some(key) = app.active_tab() else { return };
        area.take_top(t.s(6.0));
        let row = t.s(40.0);
        let step = row + ROW_SPACING;
        let count = app.tab_lines(&key).len().max(1) as f32;
        let all = count * step - ROW_SPACING + BOTTOM_PADDING;
        let limit = if shows_tree { (step * 1.5).max((step * 6.5).min(area.h * 0.34)) } else { area.h };
        let h = if all <= limit { all } else { ((limit / step - 0.5).floor() + 0.5) * step };
        let tree_min = if shows_tree { t.s(TREE_MINIMUM) } else { 0.0 };
        let list = area.take_top(h.min((area.h - 1.0 - tree_min).max(0.0)));
        projects(app, vs, ui, list, Some(&key));
        if shows_tree {
            ui.hline(area.x, area.y, area.w, t.hairline);
            area.take_top(1.0);
            ui.clipped(area, |ui| file_tree::file_tree(app, vs, ui, platform, area));
        }
    } else if shows_tree {
        // The projects take the room they need, up to about a third; once the divider has been dragged, exactly that
        // much, blank space and all. The tree keeps at least its bar.
        let room = area.h;
        let tree_min = t.s(TREE_MINIMUM);
        let chosen = app.settings.projects_height.map(|v| v * t.scale);
        let (rows, extra) = list_size(app, ui);
        let h = projects_height(t.s(40.0), rows, extra, rect.h, chosen, room, tree_min);
        let list = area.take_top(h.min(area.h));
        projects(app, vs, ui, list, None);
        let line = area.y;
        ui.hline(area.x, area.y, area.w, t.hairline);
        area.take_top(1.0);
        ui.clipped(area, |ui| file_tree::file_tree(app, vs, ui, platform, area));
        // Over the line and after both panes, so a drag there resizes rather than scrolls or selects.
        let mut value = h;
        let (lo, hi) = choice_range(t.s(40.0), room, tree_min);
        let (ended, reset) = splitter_clicks(ui, Id::new("split-projects"), Rect::new(area.x, line - 3.0, area.w, 7.0), false, &mut value, lo, hi, 1.0);
        if reset {
            // Back to the height that follows the number of projects.
            app.settings.projects_height = None;
            app.settings.save();
        } else if value != h && ui.st.is_active(Id::new("split-projects")) && (ui.mouse().y - ui.press_pos().y).abs() >= 1.0 {
            // Only a drag that moved: a click on the divider leaves the height as it was, automatic or not.
            app.settings.projects_height = Some(value / t.scale);
        }
        if ended {
            app.settings.save();
        }
    } else {
        projects(app, vs, ui, area, None);
    }
}

/// The button that adds a project; right-click for one over SSH.
pub(super) fn add_button(app: &mut App, ui: &mut Ui, b: Rect) {
    let tip = app.tip(l("Add Project", "添加项目"), "project.add") + &add_menu_hint(app);
    let add = icon_button(ui, Id::new("add-project"), b, Icon::Add, &tip, true, false);
    if add.clicked {
        app.present_add_project();
    }
    if add.secondary {
        let items = add_menu_items(app);
        app.open_menu(ui.mouse(), items);
    }
}

pub(super) fn add_menu_hint(app: &App) -> String {
    if app.is_main_window() {
        l(" · right-click for groups or SSH", " · 右键可新建分组或通过 SSH 添加")
    } else {
        l(" · right-click for SSH", " · 右键可通过 SSH 添加")
    }
}

pub(super) fn add_menu_items(app: &App) -> Vec<MenuItem> {
    let mut items = vec![MenuItem::new(l("Add Project…", "添加项目…"), |app| app.present_add_project()).shortcut("Ctrl+N")];
    if app.is_main_window() {
        items.push(MenuItem::new(l("New Project Group…", "新建项目分组…"), |app| app.ask_new_project_group()));
    }
    items.push(MenuItem::new(l("Add Repository over SSH…", "通过 SSH 添加仓库…"), |app| app.present_add_ssh_project()));
    items
}

/// The search over the projects: by name, and for a repository inside another by its path from there. Up and Down
/// select the projects found in turn, Enter picks one and ends the search, Escape ends it.
pub(super) fn search_field(app: &mut App, ui: &mut Ui, platform: &mut dyn Platform, rect: Rect) {
    let id = ids::project_search();
    if ui.has_focus(id) && !ui.is_consumed() {
        let step = match ui.key() {
            Some((Key::Down, mods)) if mods.none() => Some(1),
            Some((Key::Up, mods)) if mods.none() => Some(-1),
            Some((Key::PageDown, mods)) if mods.none() => Some(10),
            Some((Key::PageUp, mods)) if mods.none() => Some(-10),
            _ => None,
        };
        if let Some(step) = step {
            ui.consume();
            app.step_project_found(step);
        }
    }
    let Some(field) = app.project_search.as_mut() else { return };
    match components::filter_field_with(ui, platform, id, rect, field, &l("Search projects", "搜索项目"), Icon::Search) {
        FieldOutcome::Submit => app.pick_project_found(),
        FieldOutcome::Cancel => app.end_project_search(),
        // Every new search starts with everything open: what was found must be in sight (#132).
        FieldOutcome::Changed => app.search_collapsed.clear(),
        _ => {}
    }
}

/// What a drag of the divider may ask for: a row and a half at least, and room left for the tree's bar.
fn choice_range(row: f32, room: f32, tree_min: f32) -> (f32, f32) {
    let least = ((row + ROW_SPACING) * 1.5).round();
    (least, (room - 1.0 - tree_min).max(least))
}

/// Every project when they fit; otherwise a cut that leaves half a row showing, so the list reads as scrollable.
/// A height the user dragged to (`chosen`) is kept as it is, even where it leaves room below the projects: that room
/// takes folders dropped to add them. `room` is what the projects, the divider and the tree share.
fn projects_height(row: f32, count: usize, extra: f32, available: f32, chosen: Option<f32>, room: f32, tree_min: f32) -> f32 {
    let step = row + ROW_SPACING;
    let all = count.max(1) as f32 * step - ROW_SPACING + BOTTOM_PADDING + extra;
    if let Some(chosen) = chosen {
        let (lo, hi) = choice_range(row, room, tree_min);
        return chosen.clamp(lo, hi).round();
    }
    let limit = (step * 2.5).max((step * 6.5).min(available * 0.34));
    let auto = if all <= limit { all } else { ((limit / step - 0.5).floor() + 0.5) * step };
    auto.min(room - 1.0 - tree_min).max(0.0)
}

/// The divider between the projects in use and those set aside as less used (#64).
const DIVIDER_HEIGHT: f32 = 26.0;
const PINNED_DIVIDER_HEIGHT: f32 = 7.0;
const PROJECT_DRAG_HOLD: Duration = Duration::from_millis(300);

/// The rows the list shows when nothing is searched for, and the room the divider takes: what its height follows.
fn list_size(app: &App, ui: &Ui) -> (usize, f32) {
    let (kept, aside) = app.project_sections(app.project_lines());
    let pinned = if app.project_query().is_empty() { pinned_rows(app) } else { Vec::new() };
    let rows = kept.len() + if app.settings.inactive_folded { 0 } else { aside.len() };
    // Not the one a drag shows at the end while nothing is set aside: the list keeps its height meanwhile.
    let extra = if aside.is_empty() { 0.0 } else { ui.theme.s(DIVIDER_HEIGHT) + ROW_SPACING }
        + if pinned.is_empty() { 0.0 } else { ui.theme.s(PINNED_DIVIDER_HEIGHT) + ROW_SPACING };
    (rows + pinned.len(), extra)
}

fn pinned_rows(app: &App) -> Vec<Shown> {
    let mut rows = Vec::new();
    for index in app.pinned_project_indices() {
        let project = &app.projects[index];
        let row = project_tree::Row { index, depth: 0, has_children: false, parent: None };
        rows.push(Shown {
            kind: Item::Project(project.id, row, None, None), aside: false, pinned: true,
            top: Some((vec![project.id], project.url.clone())), key: String::new(),
        });
        for (child, worktree) in app.projects.iter().enumerate().filter(|(_, p)| p.worktree_of == Some(project.id)) {
            let row = project_tree::Row { index: child, depth: 0, has_children: false, parent: None };
            rows.push(Shown { kind: Item::Project(worktree.id, row, None, None),
                aside: false, pinned: true, top: None, key: String::new() });
        }
    }
    rows
}

/// The projects' list: all of them, or with the projects as tabs (#64) only those in the tab `tab` (its key), which
/// neither searches, nor shows the divider, nor drags.
pub(super) fn projects(app: &mut App, vs: &mut ViewState, ui: &mut Ui, rect: Rect, tab: Option<&str>) {
    let t = ui.theme;
    let row_h = t.s(40.0);
    let divider_h = t.s(DIVIDER_HEIGHT);
    let all = match tab {
        Some(key) => app.tab_lines(key),
        None => app.project_lines(),
    };
    let query = if tab.is_some() { String::new() } else { app.project_query() };
    let searching = !query.is_empty();
    let found = if query.is_empty() { HashSet::new() } else { app.project_matches(&query) };
    let lines = if query.is_empty() { all.clone() } else { app.project_lines_matching(&found) };
    // Room for the arrows only when something can be folded, so a plain list looks as it always did.
    let nested = all.iter().any(|line| match line {
        project_tree::Line::Project(r) => r.has_children || r.depth > 0,
        project_tree::Line::Group { .. } => true,
    });
    // Below the divider, the less used (#64); it shows once something is there, or while a drag could put it there.
    // While searching nothing folds, and nothing is dragged.
    if searching {
        app.project_drag = None;
    }
    let (kept, aside) = if tab.is_some() { (lines, Vec::new()) } else { app.project_sections(lines) };
    let uses_hold = ui.st.double_click_interval.is_some();
    let tracks_drag = uses_hold && tab.is_none() && !searching;
    if tab.is_none() && (searching || !ui.st.buttons[0] || matches!(ui.event, Some(Event::MouseDown { button: MouseButton::Left, .. }))) {
        vs.project_drag_press = None;
    }
    let aside_count = aside.iter().filter(|l| project_tree::top_level(l)).count();
    // A drag belongs to the whole list, not to a tab's.
    let drag_here = tab.is_none() && app.project_drag.is_some();
    let divider = !aside.is_empty() || (drag_here && app.project_drag.as_ref().is_some_and(|d| !d.pinned && d.source_group.is_none()));
    let folded = app.settings.inactive_folded && !searching;
    let first_aside = aside.first().map(|line| first_root(app, line));
    let item = |line: &project_tree::Line, aside: bool| -> Shown {
        let top = project_tree::top_level(line).then(|| (block_roots(app, line), app.line_path(line)));
        let kind = match line {
            project_tree::Line::Group { index, members } => Item::Group(app.settings.groups[*index].clone(), members.clone()),
            project_tree::Line::Project(r) => {
                let id = app.projects[r.index].id;
                let group = app.group_of_project(id).map(|g| app.settings.groups[g].clone());
                Item::Project(id, *r, r.parent.map(|p| app.projects[p].id), group)
            }
        };
        Shown { kind, aside, top, key: app.line_key(line), pinned: false }
    };
    let can_pin = tab.is_none() && app.shows_pinned_projects();
    let mut items = if can_pin && !searching { pinned_rows(app) } else { Vec::new() };
    let pinned_count = items.len();
    let selected_in_pins = app.selected_pinned.is_some()
        && app.selected_pinned == app.selected
        && items.iter().any(|item| {
        matches!(item.kind, Item::Project(id, ..) if app.selected == Some(id))
    });
    let first_pin = items.iter().find_map(|s| s.top.as_ref().and_then(|(ids, _)| ids.first().copied()));
    let last_pin = items.iter().rev().find_map(|s| s.top.as_ref().and_then(|(ids, _)| ids.first().copied()));
    items.extend(kept.iter().map(|l| item(l, false)));
    if divider {
        items.push(Shown { kind: Item::Divider, aside: false, top: None, key: String::new(), pinned: false });
    }
    if !folded {
        items.extend(aside.iter().map(|l| item(l, true)));
    }
    // The rows picked with Ctrl or Shift (#121), of those shown.
    let shown_keys: Vec<String> = items.iter().filter(|s| !s.pinned && !matches!(s.kind, Item::Divider)).map(|s| s.key.clone()).collect();
    let picked = app.project_picks.picked(&shown_keys);
    // A click gives the list the keyboard (#132): the sidebar's, not a tab's or the one dropped down from the tabs.
    let focus = tab.is_none() && !app.has_project_tabs();
    let picks = Picks { shown: &shown_keys, picked: &picked, query: &query, focus, selected_in_pins };
    // Each item's top in the list, and the list's height.
    let mut tops = Vec::with_capacity(items.len());
    let mut y = 0.0;
    let pinned_end = pinned_count as f32 * (row_h + ROW_SPACING);
    let pin_divider_h = t.s(PINNED_DIVIDER_HEIGHT);
    for (index, shown) in items.iter().enumerate() {
        if pinned_count > 0 && index == pinned_count {
            y += pin_divider_h + ROW_SPACING;
        }
        tops.push(y);
        y += if matches!(shown.kind, Item::Divider) { divider_h } else { row_h } + ROW_SPACING;
    }
    let content = (y - ROW_SPACING + BOTTOM_PADDING).max(0.0);
    let divider_top = items.iter().position(|s| matches!(s.kind, Item::Divider)).map(|i| tops[i]);

    let salt = if tab.is_some() { "tab" } else { "all" };
    let mouse = ui.mouse();
    let press = vs.project_drag_press;
    let drag_row = press.filter(|(row, start, _)| {
        tracks_drag && ui.st.is_active(*row) && (mouse.x - start.x).hypot(mouse.y - start.y) >= t.s(5.0)
    }).and_then(|(row, _, began)| {
        vs.project_drag_press = None;
        (ui.now.saturating_duration_since(began) >= PROJECT_DRAG_HOLD).then_some(row)
    });
    let mut new_press = None;
    let scroll = vs.scroll(Id::new("projects").with(salt));
    if tab.is_none() && std::mem::take(&mut app.reveal_selected_project) {
        // The selected project in sight, as a search that ended leaves the whole list.
        let group = app.selected_group.as_ref().map(|g| project_tree::key(g));
        let at = items.iter().position(|s| group.as_ref().is_some_and(|g| *g == s.key))
            .or_else(|| items.iter().position(|s| !s.pinned && matches!(s.kind, Item::Project(id, ..) if Some(id) == app.selected)));
        if let Some(i) = at {
            scroll.offset = scroll.offset.min(tops[i]).max(tops[i] + row_h + BOTTOM_PADDING - rect.h);
        }
    }
    if drag_here && (!uses_hold || ui.st.buttons[0] && rect.contains(mouse)) {
        // Near an edge the list scrolls along.
        let edge = t.s(24.0);
        let most = (content - rect.h).max(0.0);
        if mouse.y < rect.y + edge && scroll.offset > 0.0 {
            scroll.offset = (scroll.offset - t.s(8.0)).max(0.0);
            ui.request_repaint();
        } else if mouse.y > rect.bottom() - edge && scroll.offset < most {
            scroll.offset = (scroll.offset + t.s(8.0)).min(most);
            ui.request_repaint();
        }
    }
    ui.block(Id::new("projects-back").with(salt), rect);
    scroll_area(ui, Id::new("projects-scroll").with(salt), rect, content, scroll);
    let offset = scroll.offset;
    let group_clicks = &mut vs.project_group_clicks;

    // Where a drop would go: below the divider or above it, before the block whose middle is past the pointer.
    let mut drop_line: Option<f32> = None;
    let mut drop_on_divider = false;
    let at = mouse.y - rect.y + offset;
    let valid_drop = drag_here && rect.contains(mouse) && app.project_drag.as_ref().is_some_and(|d| {
        if d.pinned { at >= 0.0 && at < pinned_end } else { pinned_count == 0 || at >= pinned_end }
    });
    let orders_by_hand = app.orders_projects_by_hand();
    let drag = app.project_drag.as_mut().filter(|_| valid_drop);
    let drop_group = drag.as_ref().filter(|d| d.can_join_group).and_then(|drag| {
        items.iter().zip(&tops).find_map(|(shown, top)| {
            let Item::Group(folder, _) = &shown.kind else { return None };
            let inside = at >= *top + row_h / 4.0 && at < *top + row_h * 3.0 / 4.0;
            (inside && drag.source_group.as_ref() != Some(folder)).then(|| folder.clone())
        })
    });
    let mut group_sort = None;
    if let Some(drag) = drag.filter(|_| drop_group.is_none()) {
        if let Some(folder) = &drag.source_group {
            if orders_by_hand {
                group_sort = group_sort_target(&items, &tops, folder, at, row_h);
                drop_line = group_sort.map(|(_, line_y)| rect.y + line_y - offset);
            }
        } else {
            let below = divider_top.is_some_and(|d| at >= d);
            let slots: Vec<(ProjectId, f32)> = items
                .iter()
                .zip(&tops)
                .filter(|(s, _)| s.pinned == drag.pinned && s.aside == below && s.top.is_some())
                .filter_map(|(s, top)| s.top.as_ref()?.0.first().map(|id| (*id, *top)))
                .collect();
            drag.aside = below;
            if below && folded {
                drag.before = first_aside;
                drop_on_divider = true;
            } else {
                let next = slots.iter().find(|(_, top)| top + row_h / 2.0 > at);
                drag.before = next.map(|(id, _)| *id);
                let end = if drag.pinned { pinned_end } else if below { y } else { divider_top.unwrap_or(y) };
                let line_y = next.map_or(end, |(_, top)| *top) - ROW_SPACING / 2.0;
                if below && slots.is_empty() {
                    drop_on_divider = true;
                } else {
                    drop_line = Some(rect.y + line_y - offset);
                }
            }
        }
    }

    let dragged = app.project_drag.as_ref().filter(|_| drag_here).map(|d| d.row);
    let dragging_pin = app.project_drag.as_ref().is_some_and(|d| d.pinned);
    ui.clipped(rect, |ui| {
        if pinned_count > 0 {
            let region = Rect::new(rect.x + t.s(4.0), rect.y - offset, rect.w - t.s(8.0), pinned_end - ROW_SPACING);
            ui.round(region, t.s(9.0), t.chip.alpha(0.42));
            ui.hline(rect.x + t.s(10.0), rect.y + pinned_end + pin_divider_h / 2.0 - offset,
                     rect.w - t.s(20.0), t.hairline);
        }
        for (shown, top) in items.into_iter().zip(tops) {
            let y = rect.y + top - offset;
            let h = if matches!(shown.kind, Item::Divider) { divider_h } else { row_h };
            let row = Rect::new(rect.x + t.s(8.0), y, rect.w - t.s(16.0), h);
            if row.bottom() < rect.y || row.y > rect.bottom() {
                continue;
            }
            let can_start_drag = dragged.is_none() && if uses_hold {
                drag_row.is_some()
            } else {
                !searching && tab.is_none() && ui.st.buttons[0] && (mouse.y - ui.press_pos().y).abs() >= t.s(5.0)
            };
            let source = can_start_drag.then(|| match &shown.kind {
                Item::Project(id, tree, None, group) if !shown.pinned && app.is_main_window() && !app.projects[tree.index].is_derived => {
                    Some((vec![*id], app.projects[tree.index].url.clone(), true, group.clone()))
                }
                _ => shown.top.map(|(roots, path)| (roots, path, false, None)),
            }).flatten();
            let r = match shown.kind {
                // While searching it folds for the search only (#132); it is there for the projects found in it.
                Item::Group(folder, members) => {
                    let r = group_row(app, ui, &folder, &members, row, picks, drop_group.as_ref() == Some(&folder));
                    group_clicks.handle(app, ui, &folder, r, picks);
                    r
                }
                Item::Project(id, tree, parent, group) => {
                    // While searching the arrows fold for the search only (#132); a project shown only because one
                    // found is inside it is dimmed, and what was found is marked in the names.
                    let dim = !query.is_empty() && !found.contains(&tree.index);
                    let pin = if shown.pinned {
                        RowPin::Shortcut { up: first_pin != Some(id), down: last_pin != Some(id) }
                    } else if can_pin { RowPin::Available } else { RowPin::Hidden };
                    project_row(app, ui, id, row, tree, nested && !shown.pinned, parent, group, dim, picks, pin)
                }
                Item::Divider => {
                    if aside_count > 0 || drop_on_divider {
                        divider_row(app, ui, row, aside_count, folded, drop_on_divider, !searching);
                    }
                    continue;
                }
            };
            if dragged == Some(r.id) {
                ui.round(row, t.s(8.0), t.sidebar.alpha(0.55));
            }
            if tracks_drag && r.pressed {
                new_press = Some((r.id, mouse, ui.now));
            }
            if let Some((roots, path, can_join_group, source_group)) = source.filter(|_| r.dragging && (!uses_hold || drag_row == Some(r.id))) {
                app.project_drag = Some(app::ProjectDrag { row: r.id, roots, path, before: None, aside: shown.aside,
                    pinned: shown.pinned, can_join_group, source_group });
                ui.request_repaint();
            }
        }
        if let Some(line_y) = drop_line.filter(|_| dragging_pin || orders_by_hand) {
            let left = t.s(if group_sort.is_some() { 28.0 } else { 10.0 });
            ui.round(Rect::new(rect.x + left, line_y - 1.0, rect.w - left - t.s(10.0), 2.0), 1.0, t.accent);
        }
    });
    if let Some(press) = new_press {
        vs.project_drag_press = Some(press);
    }
    group_clicks.finish(app, ui, picks);
    if drag_here {
        let released = matches!(ui.event, Some(Event::MouseUp { button: MouseButton::Left, .. })) || !ui.st.buttons[0];
        if released {
            if uses_hold { ui.request_repaint(); }
            if let Some(drag) = app.project_drag.take().filter(|_| valid_drop && (!uses_hold || matches!(ui.event, Some(Event::MouseUp { button: MouseButton::Left, .. })))) {
                if let Some(folder) = drop_group {
                    app.move_projects_to_group(&drag.roots, folder);
                } else if drag.pinned {
                    if let Some(&id) = drag.roots.first() { app.move_pinned_project(id, drag.before); }
                } else if let Some(folder) = drag.source_group {
                    if let (Some(&id), Some((before, _))) = (drag.roots.first(), group_sort) {
                        app.move_project_within_group(id, &folder, before);
                    }
                } else {
                    if app.is_set_aside(&drag.path) != drag.aside {
                        app.set_aside(drag.path.clone(), drag.aside);
                    }
                    // Ordered by the last change (#142), a drag only takes a project across the divider.
                    if app.orders_projects_by_hand() {
                        app.move_projects_before(&drag.roots, drag.before);
                    }
                }
            }
        }
    }
    if focus && ui.has_focus(ids::projects()) {
        list_keys(app, ui, rect);
    }
    if !query.is_empty() && kept.is_empty() && aside.is_empty() {
        let text = l("No projects match", "没有匹配的项目");
        ui.label_with(Rect::new(rect.x, rect.y + t.s(12.0), rect.w, t.s(18.0)), &text, t.font(12.0), t.text3, Align::Center, Overflow::Ellipsis);
    }
}

#[derive(Default)]
pub(super) struct GroupClicks {
    press: Option<(Id, Instant, bool)>,
    pending: Option<(Id, PathBuf, Instant)>,
}

impl GroupClicks {
    fn handle(&mut self, app: &mut App, ui: &mut Ui, folder: &Path, row: Response, picks: Picks) {
        let Some(interval) = ui.st.double_click_interval else {
            if row.double_clicked {
                app.toggle_group_collapsed(folder.to_path_buf());
            } else if row.clicked {
                Self::select(app, folder, picks, ui.mods());
            }
            return;
        };

        if row.pressed {
            let double = ui.mods().none() && row.double_clicked
                && self.pending.as_ref().is_some_and(|(id, _, _)| *id == row.id);
            self.pending = None;
            if row.triple_clicked && ui.mods().none() { return; }
            self.press = Some((row.id, ui.now + interval + Duration::from_millis(1), double));
        }
        if row.clicked {
            let Some((id, deadline, double)) = self.press.take().filter(|(id, _, _)| *id == row.id) else { return };
            if double {
                app.toggle_group_collapsed(folder.to_path_buf());
                ui.request_repaint();
            } else if !ui.mods().none() || ui.now >= deadline {
                Self::select(app, folder, picks, ui.mods());
                ui.request_repaint();
            } else {
                self.pending = Some((id, folder.to_path_buf(), deadline));
            }
        }
    }

    fn finish(&mut self, app: &mut App, ui: &mut Ui, picks: Picks) {
        if !ui.st.buttons[0] { self.press = None; }
        let Some((_, folder, deadline)) = &self.pending else { return };
        if matches!(ui.event, Some(Event::MouseDown { .. } | Event::Key { .. } | Event::FocusChanged(false)))
            || !picks.shown.contains(&project_tree::key(folder))
        {
            self.pending = None;
        } else if ui.now >= *deadline {
            if let Some((_, folder, _)) = self.pending.take() {
                Self::select(app, &folder, picks, crate::input::Modifiers::NONE);
                ui.request_repaint();
            }
        } else {
            ui.repaint_after(*deadline - ui.now);
        }
    }

    fn select(app: &mut App, folder: &Path, picks: Picks, mods: crate::input::Modifiers) {
        app.click_project_row(&project_tree::key(folder), picks.shown, mods);
        if picks.focus {
            app.focus_request = Some(ids::projects());
        }
    }
}

/// The insertion point inside an expanded group. Descendants occupy space but do not offer their own slots.
fn group_sort_target(
    items: &[Shown], tops: &[f32], folder: &Path, at: f32, row_h: f32,
) -> Option<(Option<ProjectId>, f32)> {
    let header = items.iter().position(|shown| matches!(&shown.kind, Item::Group(path, _) if path == folder))?;
    let rows = items.iter().zip(tops).skip(header + 1)
        .take_while(|(shown, _)| !shown.pinned && shown.top.is_none() && matches!(shown.kind, Item::Project(..)));
    let (_, last) = rows.clone().last()?;
    let end = last + row_h + ROW_SPACING;
    if at < tops[header] + row_h || at >= end {
        return None;
    }
    let next = rows.filter_map(|(shown, &top)| match &shown.kind {
        Item::Project(id, _, None, Some(group)) if group == folder => Some((*id, top)),
        _ => None,
    }).find(|(_, top)| at < top + row_h / 2.0);
    Some((next.map(|(id, _)| id), next.map_or(end, |(_, top)| top) - ROW_SPACING / 2.0))
}

enum Item {
    Group(PathBuf, Vec<usize>),
    Project(ProjectId, project_tree::Row, Option<ProjectId>, Option<PathBuf>),
    Divider,
}

/// An item of the list as shown: below the divider or not, and for a top-level row what a drag of it moves.
struct Shown {
    kind: Item,
    aside: bool,
    pinned: bool,
    top: Option<(Vec<ProjectId>, PathBuf)>,
    /// What the row goes by among the rows picked (`App::line_key`).
    key: String,
}

/// What every row of the list goes by: the rows (their keys), those picked together (#121), what is searched for
/// (#132), and whether a click gives the list the keyboard.
#[derive(Clone, Copy)]
struct Picks<'a> {
    shown: &'a [String],
    picked: &'a HashSet<String>,
    query: &'a str,
    focus: bool,
    selected_in_pins: bool,
}

/// The keys of the projects' list while it has the keyboard (#132): Up and Down move through the rows, Enter takes the
/// keyboard to the list of changes, Escape leaves one row picked, and text typed opens the search with it in. An
/// input method composes here as it would in the field, which then takes the composition on.
fn list_keys(app: &mut App, ui: &mut Ui, rect: Rect) {
    let t = ui.theme;
    ui.st.ime_area = Some(Rect::new(rect.x + t.s(8.0), rect.y, rect.w - t.s(16.0), t.s(26.0)));
    if ui.is_consumed() {
        return;
    }
    match ui.key() {
        Some((Key::Down, mods)) if mods.none() => {
            ui.consume();
            app.step_project_row(1);
        }
        Some((Key::Up, mods)) if mods.none() => {
            ui.consume();
            app.step_project_row(-1);
        }
        Some((Key::Enter, mods)) if mods.none() => {
            ui.consume();
            if app.list_visible {
                app.focus_list();
            }
        }
        Some((Key::Escape, mods)) if mods.none() && !app.project_picks.is_empty() => {
            ui.consume();
            app.project_picks.clear();
        }
        _ => {
            if let Some(event) = ui.event.clone() {
                if app.type_into_project_search(&event) {
                    ui.consume();
                    ui.st.ime_hand_over = true;
                }
            }
        }
    }
}

impl Picks<'_> {
    /// Whether a row looks selected: one of those picked, or with none the one on screen.
    fn lit(&self, key: &str, on_screen: bool) -> bool {
        if self.picked.is_empty() { on_screen } else { self.picked.contains(key) }
    }
}

/// The top-level projects a block moves with: the project, or its group's.
fn block_roots(app: &App, line: &project_tree::Line) -> Vec<ProjectId> {
    match line {
        project_tree::Line::Group { members, .. } => members.iter().map(|i| app.projects[*i].id).collect(),
        project_tree::Line::Project(r) => vec![app.projects[r.index].id],
    }
}

fn first_root(app: &App, line: &project_tree::Line) -> ProjectId {
    block_roots(app, line).first().copied().unwrap_or_default()
}

/// The divider (#64): a click folds the less used away or shows them; projects are dragged across it.
fn divider_row(app: &mut App, ui: &mut Ui, row: Rect, count: usize, folded: bool, drop_here: bool, can_fold: bool) {
    let t = ui.theme;
    let r = ui.interact(Id::new("projects-divider"), row);
    if drop_here {
        ui.round(row, t.s(6.0), t.accent.alpha(0.16));
    } else if r.hovered && count > 0 {
        ui.round(row, t.s(6.0), t.hover);
    }
    let left = row.x + t.s(8.0);
    let gutter = Rect::new(left - t.s(5.0), row.y, t.s(16.0), row.h);
    let s = t.s(10.0);
    if count > 0 {
        let icon = if folded { Icon::ChevronRight } else { Icon::ChevronDown };
        ui.icon(icon, Rect::new(gutter.center().x - s / 2.0, gutter.center().y - s / 2.0, s, s), if r.hovered { t.text } else { t.text3 });
    }
    let label = if count == 0 { l("Drop here to set it aside as less used", "拖到这里，放进不常用") } else { lf!("Less Used · {count}", "不常用 · {count}") };
    let font = t.font_w(11.0, Weight::Medium);
    let text_x = gutter.right() + t.s(3.0);
    let mut right = row.right() - t.s(8.0);
    let changes = if folded { app.set_aside_changes() } else { 0 };
    if changes > 0 {
        let b = badge(ui, right, row.center().y, &changes.to_string(), t.chip, t.text2);
        right = b.x - t.s(6.0);
    }
    let w = ui.text_width(&label, font).min((right - text_x).max(0.0));
    ui.label_with(Rect::new(text_x, row.center().y - t.s(8.0), w, t.s(16.0)), &label, font, if drop_here { t.accent } else { t.text2 }, Align::Left, Overflow::Ellipsis);
    let line_x = text_x + w + t.s(8.0);
    if right > line_x {
        ui.hline(line_x, row.center().y, right - line_x, t.hairline);
    }
    if count > 0 {
        let tip = if folded {
            l("Show the less used projects · drag projects across the line to move them", "展开不常用的项目 · 把项目拖过这条线即可移进移出")
        } else {
            l("Fold the less used projects away · drag projects across the line to move them", "收起不常用的项目 · 把项目拖过这条线即可移进移出")
        };
        ui.tooltip(&r, &tip);
    }
    if r.clicked && can_fold && count > 0 {
        app.toggle_inactive_folded();
    }
    if r.secondary && count > 0 {
        let items = vec![
            MenuItem::new(if folded { l("Expand", "展开") } else { l("Collapse", "收起") }, |app| app.toggle_inactive_folded()),
            MenuItem::new(l("Move All Out of Less Used", "全部移出不常用"), |app| app.bring_all_back()),
        ];
        app.open_menu(ui.mouse(), items);
    }
}

/// A plain folder the user added, with its repositories under it (#32): it folds them away, and counts their changes.
fn group_row(app: &mut App, ui: &mut Ui, folder: &Path, members: &[usize], row: Rect, picks: Picks, drop_here: bool) -> Response {
    let t = ui.theme;
    let collapsed = app.is_group_collapsed(folder);
    let searching = !picks.query.is_empty();
    let inside = app.projects_in_group(members);
    let changes: usize = inside.iter().filter_map(|id| app.project(*id)).map(|p| p.changed_files().len()).sum();
    let repositories = inside.iter().filter_map(|id| app.project(*id)).filter(|p| p.worktree_of.is_none()).count();
    let key = project_tree::key(folder);
    let selected = app.group_in_view().is_some_and(|g| project_tree::key(&g) == key);
    let mut r = ui.interact(Id::new("group-row").with(&key), row);
    if drop_here {
        ui.round(row, t.s(8.0), t.accent.alpha(0.18));
    } else if picks.lit(&key, selected) {
        ui.round(row, t.s(8.0), t.selection);
    } else if r.hovered {
        ui.round(row, t.s(8.0), t.hover);
    }
    let left = row.x + t.s(8.0);
    let gutter = Rect::new(left - t.s(5.0), row.y, t.s(16.0), row.h);
    // The arrow folds the repositories away in the sidebar; a click elsewhere shows all their changes.
    let arrow_hit = if members.is_empty() {
        false
    } else {
        let hit = ui.interact(Id::new("group-fold").with(&key), gutter);
        let s = t.s(10.0);
        let icon = if collapsed { Icon::ChevronRight } else { Icon::ChevronDown };
        ui.icon(icon, Rect::new(gutter.center().x - s / 2.0, gutter.center().y - s / 2.0, s, s), if hit.hovered { t.text } else { t.text3 });
        ui.tooltip(&hit, &if collapsed { l("Expand", "展开") } else { l("Collapse", "折叠") });
        if hit.clicked {
            app.toggle_group_collapsed(folder.to_path_buf());
        }
        hit.hovered
    };
    let avatar = t.s(24.0);
    let mark = Rect::new(gutter.right() + t.s(3.0), row.center().y - avatar / 2.0, avatar, avatar);
    ui.round(mark, avatar * 0.28, t.chip);
    ui.icon(if collapsed { Icon::Folder } else { Icon::FolderOpen }, mark.inset(t.s(5.0)), t.text2);
    let text_x = mark.right() + t.s(9.0);
    let mut right = row.right() - t.s(8.0);
    if changes > 0 {
        let (fill, color) = if selected { (t.accent, t.on_accent) } else { (t.chip, t.text2) };
        let b = badge(ui, right, row.center().y, &changes.to_string(), fill, color);
        right = b.x - t.s(4.0);
    }
    let name = app.group_name(folder);
    let name_rect = Rect::new(text_x, row.y + t.s(4.0), (right - text_x).max(0.0), t.s(17.0));
    let marks = project_tree::match_positions(&name, picks.query);
    components::fuzzy_label(ui, name_rect, &name, &marks, 0, t.text, t.font_w(13.0, Weight::Medium), Overflow::Ellipsis);
    let count = if repositories == 1 { l("1 repository", "1 个仓库") } else { lf!("{repositories} repositories", "{repositories} 个仓库") };
    ui.label_with(Rect::new(text_x, row.y + t.s(21.0), (right - text_x).max(0.0), t.s(16.0)), &count, t.font(11.0), t.text2, Align::Left, Overflow::Ellipsis);
    if searching {
        ui.round(row, t.s(8.0), t.sidebar.alpha(0.5));
    }
    let mut tip = app.group_description(folder);
    if changes > 0 {
        tip.push('\n');
        tip.push_str(&lf!("{changes} changes in its repositories", "其中各仓库共有 {changes} 处改动"));
    }
    if !arrow_hit {
        ui.tooltip(&r, &tip);
    }
    // The release that ends a drag of it is not a click.
    let dragged = app.project_drag.as_ref().is_some_and(|d| d.row == r.id);
    if arrow_hit || dragged {
        r.clicked = false;
        r.double_clicked = false;
    }
    if r.secondary && !picked_menu(app, &key, picks, ui.mouse()) {
        group_menu(app, folder.to_path_buf(), ui.mouse());
    }
    r
}

/// A right-click inside several picked rows (#121): they go together. False when the row isn't one of them, or none of
/// them can go: the row's own menu opens then.
fn picked_menu(app: &mut App, key: &str, picks: Picks, at: Point) -> bool {
    if !picks.picked.contains(key) {
        return false;
    }
    let n = app.removable_projects(picks.picked).len();
    if n == 0 {
        return false;
    }
    let title = if n == 1 {
        l("Remove 1 Project from DiffCode…", "从 DiffCode 中移除 1 个项目…")
    } else {
        lf!("Remove {n} Projects from DiffCode…", "从 DiffCode 中移除 {n} 个项目…")
    };
    let keys = picks.picked.clone();
    let group_keys = picks.picked.clone();
    app.open_menu(at, vec![
        MenuItem::new(l("Move to Group…", "移到分组…"), move |app| app.show_picked_project_group_choices(&group_keys, at)),
        MenuItem::separator(),
        MenuItem::new(title, move |app| app.remove_picked_projects(keys)),
    ]);
    true
}

pub(super) fn group_menu(app: &mut App, folder: PathBuf, at: Point) {
    let collapsed = app.is_group_collapsed(&folder);
    let empty = app.group_projects(&folder).is_empty();
    let manual = app.is_manual_group(&folder);
    let show = folder.clone();
    let aside = app.is_set_aside(&folder);
    let set = folder.clone();
    let rename = folder.clone();
    let refresh = folder.clone();
    let delete = folder.clone();
    let mut items = vec![
        MenuItem::new(l("Show Changes of All Repositories", "查看所有仓库的改动"), move |app| app.select_group(show)).disabled(empty),
        MenuItem::new(l("Rename Group…", "重命名分组…"), move |app| app.ask_rename_project_group(rename)),
        MenuItem::new(if aside { l("Move Out of Less Used", "移出不常用") } else { l("Move to Less Used", "移到不常用") }, move |app| app.set_aside(set, !aside)),
    ];
    if !empty {
        let fold = folder.clone();
        items.push(MenuItem::new(if collapsed { l("Expand", "展开") } else { l("Collapse", "折叠") }, move |app| app.toggle_group_collapsed(fold)));
    }
    if manual {
        let add = folder.clone();
        items.push(MenuItem::new(l("Add Repository to Group…", "添加仓库到分组…"), move |app| app.show_group_repository_choices(add, at)));
    } else {
        let reveal = folder.clone();
        let terminal = folder.clone();
        let path = folder.display().to_string();
        items.extend([
            MenuItem::new(l("Reveal in File Explorer", "在资源管理器中显示"), move |app| app.requests.push(PlatformRequest::Reveal(reveal))),
            MenuItem::new(l("Copy Path", "复制路径"), move |app| app.copy_text(path)),
            MenuItem::new(l("Open Terminal Here", "在这里打开终端"), move |app| app.open_terminal_in_group(terminal)),
        ]);
    }
    items.push(MenuItem::new(l("Refresh", "刷新"), move |app| app.refresh_group(refresh)).disabled(empty));
    items.push(MenuItem::separator());
    items.push(MenuItem::new(l("Delete Group", "删除分组"), move |app| app.ungroup(delete)));
    if !manual {
        items.push(MenuItem::new(l("Remove Group and Repositories…", "移除分组及仓库…"), move |app| app.remove_group(folder)));
    }
    app.open_menu(at, items);
}

#[allow(clippy::too_many_arguments)]
fn project_row(
    app: &mut App,
    ui: &mut Ui,
    id: ProjectId,
    row: Rect,
    tree: project_tree::Row,
    nested: bool,
    parent: Option<ProjectId>,
    group: Option<PathBuf>,
    dim: bool,
    picks: Picks,
    pin: RowPin,
) -> Response {
    let t = ui.theme;
    let shortcut = matches!(pin, RowPin::Shortcut { .. });
    let row_id = Id::new("project-row").with(id).with(shortcut);
    // While a group's changes are on screen the group is what is selected, not the repository the diff is from.
    let selected = app.selected == Some(id) && shortcut == picks.selected_in_pins && app.group_in_view().is_none();
    let collapsed = app.is_collapsed(id);
    let hidden = if shortcut { 0 } else { app.hidden_changes(id) };
    // Under its parent a repository goes by its path from there, and so it does in a group.
    let parent_key = parent.and_then(|p| app.project(p)).map(|p| project_tree::key(&p.url)).or(group.map(|g| project_tree::key(&g)));
    // Its own icon, looked for once the row first shows.
    let thumbnailer = app.icon_thumbnailer.clone().flatten();
    if let Some(p) = app.project_mut(id).filter(|p| p.worktree_of.is_none()) {
        p.look_for_icon(thumbnailer, false);
        if !p.icon_pictures.is_empty() {
            p.take_icon(ui.backend);
        }
    }
    let Some(p) = app.project(id) else { return ui.interact(row_id, Rect::default()) };
    let avatar_name = p.name.clone();
    let icon = p.icon.clone();
    let url = p.url.clone();
    let (worktree, derived) = (p.worktree_of.is_some(), p.is_derived);
    // Under its parent a repository goes by its path from there ("services/core"); a work tree by its folder's
    // name, wherever that folder is. A name given in DiffCode (#127) wins over both.
    let name = match &parent_key {
        Some(parent) if p.display_name.is_none() && !worktree && project_tree::key(&p.url).starts_with(&(parent.clone() + "/")) => {
            let full = p.url.to_string_lossy().replace('\\', "/");
            full.trim_end_matches('/').chars().skip(parent.chars().count() + 1).collect::<String>()
        }
        _ => p.name.clone(),
    };
    let remote = crate::core::ssh::location(&p.url).map(|at| at.target.label());
    let mut path = crate::core::ssh::display(&p.url);
    if worktree {
        path = format!("{} · {path}", l("Worktree", "Worktree"));
    }
    let error = p.error_message.clone();
    let can_pin = !matches!(pin, RowPin::Hidden) && app::project_pinning::can_pin(p);
    let count = p.changed_files().len() + hidden;
    if hidden > 0 {
        path.push('\n');
        path.push_str(&lf!("{hidden} changes folded away under it", "折叠起来的项目里有 {hidden} 处改动"));
    }
    let r = ui.interact(row_id, row);
    let key = project_tree::key(&url);
    let lit = if shortcut { selected } else { picks.lit(&key, selected) };
    let fill = if lit {
        t.selection
    } else if r.hovered {
        t.hover
    } else {
        Color::TRANSPARENT
    };
    if fill.a > 0.0 {
        ui.round(row, t.s(8.0), fill);
    }
    // The arrow that folds the repositories inside, and the room each level takes.
    let mut left = row.x + t.s(8.0);
    let mut arrow_hit = false;
    if nested {
        let gutter = Rect::new(left + tree.depth as f32 * t.s(14.0) - t.s(5.0), row.y, t.s(16.0), row.h);
        if tree.has_children {
            let hit = ui.interact(Id::new("project-fold").with(id), gutter);
            let s = t.s(10.0);
            let icon = if collapsed { Icon::ChevronRight } else { Icon::ChevronDown };
            ui.icon(icon, Rect::new(gutter.center().x - s / 2.0, gutter.center().y - s / 2.0, s, s), if hit.hovered { t.text } else { t.text3 });
            ui.tooltip(&hit, &if collapsed { l("Expand", "展开") } else { l("Collapse", "折叠") });
            arrow_hit = hit.hovered;
            if hit.clicked {
                app.toggle_collapsed(id);
            }
        }
        left = gutter.right() + t.s(3.0);
    }
    let avatar = t.s(24.0);
    let mark = Rect::new(left, row.center().y - avatar / 2.0, avatar, avatar);
    if worktree {
        // A work tree of the repository above, not a repository of its own: a quiet mark, no monogram.
        ui.round(mark, avatar * 0.28, t.chip);
        ui.icon(Icon::Copy, mark.inset(t.s(6.0)), t.text2);
    } else if let Some((image, size)) = &icon {
        components::project_icon(ui, mark, image, *size);
    } else {
        components::avatar(ui, mark, &avatar_name);
    }
    let text_x = left + avatar + t.s(9.0);
    let mut right = row.right() - t.s(8.0);
    if can_pin {
        let size = t.s(24.0);
        let button = Rect::new(right - size, row.center().y - size / 2.0, size, size);
        right = button.x - t.s(4.0);
        if row.intersect(&ui.clip_rect()).contains(ui.mouse()) {
            let pinned = app.is_pinned_project(&url);
            let icon = if pinned { Icon::PinFilled } else { Icon::Pin };
            let tip = if pinned { l("Unpin Project", "取消置顶") } else { l("Pin Project", "置顶项目") };
            if icon_button(ui, row_id.with("pin"), button, icon, &tip, true, false).clicked {
                app.toggle_pinned_project(id);
            }
        } else if shortcut {
            let glyph = t.s(15.0);
            ui.icon(Icon::PinFilled, button.centered(Size::new(glyph, glyph)), t.text3);
        }
    }

    // What sits at the end of the row: a warning, or how many files changed.
    if let Some(message) = &error {
        let s = t.s(13.0);
        let w = Rect::new(right - s, row.center().y - s / 2.0, s, s);
        ui.icon(Icon::Warning, w, Color::hex(0xF0A030));
        let hover = ui.interact(row_id.with("error"), w.inset(-t.s(3.0)));
        ui.tooltip(&hover, message);
        right = w.x - t.s(4.0);
    } else if count > 0 {
        let (fill, color) = if selected { (t.accent, t.on_accent) } else { (t.chip, t.text2) };
        let b = badge(ui, right, row.center().y, &count.to_string(), fill, color);
        right = b.x - t.s(4.0);
    }
    let terminals = app.terminals.for_project(id).count();
    if terminals > 0 {
        let waiting = app.terminals.needs_attention(id);
        let cy = row.center().y;
        let color = if waiting { Color::hex(if t.dark { 0xFF9F0A } else { 0xFF9500 }) } else { t.text2 };
        let count = terminals.to_string();
        let font = t.font_w(11.0, Weight::Semibold);
        let icon_size = t.s(13.0);
        let padding = t.s(5.0);
        let gap = t.s(4.0);
        let count_w = ui.text_width(&count, font).ceil() + t.s(1.0);
        let width = padding * 2.0 + icon_size + gap + count_w;
        let height = t.s(18.0);
        let chip = Rect::new(right - width, cy - height / 2.0, width, height);
        let hover = ui.interact(row_id.with("terminal"), Rect::new(chip.x, row.y, chip.w, row.h));
        let fill = if hover.hovered { t.chip.lerp(t.text, 0.08) } else { t.chip };
        ui.round(chip, t.s(5.0), fill);
        let icon = Rect::new(chip.x + padding, cy - icon_size / 2.0, icon_size, icon_size);
        ui.icon(Icon::WindowConsole, icon, color);
        let label = Rect::new(icon.right() + gap, chip.y, count_w, chip.h);
        ui.label_with(label, &count, font, color, Align::Center, Overflow::Clip);
        let mut tip = if terminals == 1 { l("1 open terminal", "1 个打开的终端") } else { lf!("{terminals} open terminals", "{terminals} 个打开的终端") };
        if waiting {
            tip.push_str(&l(" · A terminal wants attention", " · 有终端在等你"));
        }
        ui.tooltip(&hover, &tip);
        if hover.clicked {
            if let Some(session) = app.active_terminal(id) {
                if shortcut { app.select_pinned_entry(id); } else { app.select(id); }
                app.terminals.visible = true;
                app.focus_terminal_session(session);
            }
        }
        right = chip.x - t.s(4.0);
    }
    // On another computer (#13).
    if let Some(host) = &remote {
        let s = t.s(13.0);
        let icon = Rect::new(right - s, row.center().y - s / 2.0, s, s);
        ui.icon(Icon::Globe, icon, t.text3);
        let hover = ui.interact(row_id.with("remote"), icon.inset(-t.s(3.0)));
        ui.tooltip(&hover, &lf!("On {host}, over SSH", "在 {host} 上，通过 SSH"));
        right = icon.x - t.s(4.0);
    }
    let name_rect = Rect::new(text_x, row.y + t.s(4.0), (right - text_x).max(0.0), t.s(17.0));
    let marks = project_tree::match_positions(&name, picks.query);
    components::fuzzy_label(ui, name_rect, &name, &marks, 0, t.text, t.font_w(13.0, Weight::Medium), Overflow::Ellipsis);
    let branch_rect = Rect::new(text_x, row.y + t.s(21.0), (right - text_x).max(0.0), t.s(16.0));
    branch_label(app, ui, id, branch_rect);

    if dim {
        // Faded into the sidebar, as the Mac version shows it at half strength.
        ui.round(row, t.s(8.0), t.sidebar.alpha(0.5));
    }
    ui.tooltip(&r, &path);
    // The release that ends a drag of it is not a click.
    let dragged = app.project_drag.as_ref().is_some_and(|d| d.row == r.id);
    if r.clicked && !arrow_hit && !dragged {
        if shortcut { app.select_pinned_entry(id); } else { app.click_project_row(&key, picks.shown, ui.mods()); }
        if picks.focus {
            app.focus_request = Some(ids::projects());
        }
    }
    if r.secondary {
        if !shortcut && picked_menu(app, &key, picks, ui.mouse()) {
            return r;
        }
        let pinned_order = match pin {
            RowPin::Shortcut { up, down } if !worktree => Some((up, down)),
            _ => None,
        };
        project_menu(app, id, ui.mouse(), tree.has_children, derived, tree.depth == 0, pinned_order);
    }
    r
}

#[derive(Clone, Copy)]
enum RowPin {
    Hidden,
    Available,
    Shortcut { up: bool, down: bool },
}

/// The branch and Git status under a project's name.
fn branch_label(app: &App, ui: &mut Ui, id: ProjectId, rect: Rect) {
    let Some(project) = app.project(id) else { return };
    let t = ui.theme;
    let icon = t.s(11.0);
    let gap = t.s(3.0);
    let cy = rect.center().y;
    ui.icon(Icon::Branch, Rect::new(rect.x, cy - icon / 2.0, icon, icon), t.text2);
    let x = rect.x + icon + gap;
    let mut label = project.branch_label();
    if project.status.ahead > 0 { label.push_str(&format!(" ↑{}", project.status.ahead)); }
    if project.status.behind > 0 { label.push_str(&format!(" ↓{}", project.status.behind)); }
    if let Some(operation) = project.status.operation {
        label.push_str(" · ");
        label.push_str(&operation.title());
    }
    ui.label_with(Rect::new(x, rect.y, (rect.right() - x).max(0.0), rect.h), &label, t.font(11.0), t.text2, Align::Left, Overflow::EllipsisMiddle);
}

pub(super) fn project_menu(
    app: &mut App,
    id: ProjectId,
    at: Point,
    has_children: bool,
    derived: bool,
    top_level: bool,
    pinned_order: Option<(bool, bool)>,
) {
    // Another DiffCode window may have changed the scripts of every project (#136).
    app.settings.read_global_scripts();
    let Some(p) = app.project(id) else { return };
    let url = p.url.clone();
    let (up, down) = (app.can_move_project(id, -1), app.can_move_project(id, 1));
    let collapsed = app.is_collapsed(id);
    let aside = app.is_set_aside(&url);
    let set = url.clone();
    let path = url.to_string_lossy().to_string();
    let remote = crate::core::ssh::is_remote(&url);
    let path = if remote { crate::core::ssh::display(&url) } else { path };
    // Pull and Push want a branch, and say themselves when there is no remote (#130). Both dialogs can go to another
    // branch than the one it follows (#143).
    let status = &p.status;
    let can_pull = status.branch.is_some() && status.operation.is_none();
    let can_push = status.branch.is_some();
    let mut items = Vec::new();
    // On another computer (#13): no editor or file manager here can open it.
    if !remote {
        items.push(app.open_project_in_editor_item(id));
        items.push(MenuItem::new(l("Reveal in File Explorer", "在资源管理器中显示"), move |app| app.requests.push(PlatformRequest::Reveal(url))));
    }
    items.push(MenuItem::new(l("Copy Path", "复制路径"), move |app| app.copy_text(path)));
    items.push(MenuItem::new(l("Refresh", "刷新"), move |app| app.refresh_and_discover(id)));
    // Its name in DiffCode only (#127): the folder keeps its own.
    items.push(MenuItem::new(l("Rename…", "重命名…"), move |app| app.ask_project_name(id)));
    // That project's current branch, shown or not (#130).
    items.extend([
        MenuItem::separator(),
        MenuItem::new(l("Update Project (Pull)…", "更新项目 (拉取)…"), move |app| app.ask_to_pull(None, id)).disabled(!can_pull),
        MenuItem::new(l("Push…", "推送…"), move |app| app.push_project(id)).disabled(!can_push),
        MenuItem::new(l("Fetch", "获取远程更新"), move |app| app.fetch_project(id)),
    ]);
    items.push(MenuItem::separator());
    items.push(MenuItem::new(l("Open Terminal Here", "在这里打开终端"), move |app| app.open_terminal_in_project(id)));
    items.extend(app.run_script_item(id, at));
    // Worktrees of a repository here (#104).
    if !remote {
        items.push(MenuItem::separator());
        items.push(MenuItem::new(l("New Worktree…", "新建 worktree…"), move |app| app.new_worktree(id)));
        if app.project(id).is_some_and(|p| p.worktree_of.is_some()) {
            items.push(MenuItem::new(l("Remove Worktree", "删除 worktree"), move |app| app.remove_worktree(id)));
        }
    }
    items.push(MenuItem::separator());
    if has_children {
        let title = if collapsed { l("Expand", "展开") } else { l("Collapse", "折叠") };
        items.push(MenuItem::new(title, move |app| app.toggle_collapsed(id)));
    }
    // A work tree git lists follows git: nothing to order or to remove here.
    if !derived {
        if app.can_move_to_project_group(id) && app.settings.groups.iter().any(|group| app.is_manual_group(group)) {
            items.push(MenuItem::new(l("Move to Group…", "移到分组…"), move |app| app.show_project_group_choices(id, at)));
            if app.can_leave_manual_group(id) {
                items.push(MenuItem::new(l("Remove from Group", "移出分组"), move |app| app.leave_manual_group(id)));
            }
        }
        items.extend([
            MenuItem::new(l("Move Up", "上移"), move |app| app.move_project(id, -1)).disabled(!up),
            MenuItem::new(l("Move Down", "下移"), move |app| app.move_project(id, 1)).disabled(!down),
        ]);
        // Below the sidebar's divider, or back (#64): a project at the top level, as a group's go with their group.
        if top_level {
            let title = if aside { l("Move Out of Less Used", "移出不常用") } else { l("Move to Less Used", "移到不常用") };
            items.push(MenuItem::new(title, move |app| app.set_aside(set, !aside)));
        }
        items.extend([
            MenuItem::separator(),
            MenuItem::new(l("Remove from DiffCode", "从 DiffCode 中移除"), move |app| app.remove_project(id)),
        ]);
    }
    if let Some((up, down)) = pinned_order {
        items.push(MenuItem::separator());
        items.push(MenuItem::new(l("Move Up in Pinned Projects", "在置顶项目中上移"), move |app| app.step_pinned_project(id, false)).disabled(!up));
        items.push(MenuItem::new(l("Move Down in Pinned Projects", "在置顶项目中下移"), move |app| app.step_pinned_project(id, true)).disabled(!down));
    }
    app.open_menu(at, items);
}

fn sidebar_footer(app: &mut App, ui: &mut Ui, rect: Rect) {
    let t = ui.theme;
    // The whole point of DiffCode is being light; keep the number honest and visible.
    let icon = t.s(11.0);
    let x = rect.x + t.s(14.0);
    ui.icon(Icon::Flash, Rect::new(x, rect.center().y - icon / 2.0, icon, icon), t.text3);
    let text = format!("{:.0} MB", app.memory_mb);
    let font = t.font_w(11.0, Weight::Medium);
    let w = ui.text_width(&text, font).ceil();
    let label = Rect::new(x + icon + t.s(4.0), rect.y, w + 1.0, rect.h);
    ui.label_with(label, &text, font, t.text3, Align::Left, Overflow::Clip);
    let hover = ui.interact(Id::new("memory"), Rect::new(x, rect.y, label.right() - x, rect.h));
    ui.tooltip(&hover, &l("Memory used by DiffCode right now", "DiffCode 当前占用的内存"));

    let size = Size::new(t.s(26.0), t.s(24.0));
    let settings = Rect::new(rect.right() - t.s(8.0) - size.w, rect.center().y - size.h / 2.0, size.w, size.h);
    let keymap = settings.offset(-(size.w + t.s(2.0)), 0.0);
    let run = keymap.offset(-(size.w + t.s(2.0)), 0.0);
    if icon_button(ui, Id::new("footer-run"), run, Icon::Play, &l("Run", "运行"), true, app.vscode_launch.open).clicked {
        app.toggle_vscode_launch();
        ui.request_repaint();
    }
    if icon_button(ui, Id::new("footer-keymap"), keymap, Icon::Keyboard, &app.tip(l("Keymap", "快捷键"), "help.keymap"), true, false).clicked {
        app.present(Popup::Keymap);
    }
    if icon_button(ui, Id::new("footer-settings"), settings, Icon::Settings, &app.tip(l("Settings", "设置"), "app.settings"), true, false).clicked {
        app.present(Popup::Settings);
    }

    // A newer release: a quiet pill until it is installed or skipped (just the arrow when the sidebar is narrow);
    // while it downloads, how far it has got, then Restart to finish it (#67).
    use crate::app::update::Install;
    let pill = match &app.update.install {
        Some(install @ Install::Downloading { version, .. }) => {
            Some((install.progress_text(), lf!("Downloading DiffCode {version}…", "正在下载 DiffCode {version}…"), install.fraction().or(Some(0.0))))
        }
        Some(Install::Ready { version, .. }) => Some((l("Restart", "重启"), lf!("Restart to update to DiffCode {version}", "重启以更新到 DiffCode {version}"), None)),
        None => app.update_offered().map(|release| {
            let v = &release.version;
            (l("Update", "更新"), lf!("DiffCode {v} is available", "DiffCode {v} 已发布"), None)
        }),
    };
    if let Some((text, tip, fraction)) = pill {
        let font = t.font_w(11.0, Weight::Semibold);
        let glyph = t.s(12.0);
        let full = t.s(8.0) + glyph + t.s(4.0) + ui.text_width(&text, font).ceil() + t.s(9.0);
        let right = if cfg!(windows) { run.x } else { keymap.x } - t.s(6.0);
        let w = if right - full >= label.right() + t.s(8.0) { full } else { t.s(26.0) };
        let r = Rect::new(right - w, rect.center().y - t.s(11.0), w, t.s(22.0));
        let hit = ui.interact(Id::new("footer-update"), r);
        ui.round(r, t.s(11.0), t.accent.alpha(if hit.hovered { 0.24 } else { 0.14 }));
        if let Some(f) = fraction {
            ui.push_clip(Rect::new(r.x, r.y, r.w * f, r.h));
            ui.round(r, t.s(11.0), t.accent.alpha(0.22));
            ui.pop_clip();
        }
        let gx = if w == full { r.x + t.s(8.0) } else { r.center().x - glyph / 2.0 };
        ui.icon(Icon::ArrowDownload, Rect::new(gx, r.center().y - glyph / 2.0, glyph, glyph), t.accent);
        if w == full {
            ui.label_with(Rect::new(gx + glyph + t.s(4.0), r.y, r.right() - gx - glyph - t.s(4.0), r.h), &text, font, t.accent, Align::Left, Overflow::Clip);
        }
        ui.tooltip(&hit, &tip);
        if hit.clicked {
            app.show_update_dialog();
        }
    }
}

/// Shown when there are no projects yet.
pub fn welcome(app: &mut App, ui: &mut Ui, platform: &mut dyn Platform, area: Rect) {
    let t = ui.theme;
    let button_h = t.s(36.0);
    let (glyph, y) = super::notice_layout(
        ui,
        area,
        &l("Welcome to DiffCode", "欢迎使用 DiffCode"),
        &l("A featherweight viewer for Git changes.", "一个极轻量的 Git 变更查看器。"),
        button_h + t.s(18.0) + t.s(18.0) + t.s(26.0),
    );
    // The app's own icon, at the size in the icon nearest the pixels it covers.
    let pixels = (glyph.w * ui.painter.scale()).round() as u32;
    if app.app_icon.as_ref().is_none_or(|(p, _)| *p != pixels) {
        app.app_icon = platform.app_icon(pixels).map(|png| (pixels, crate::paint::ImageSource::new(png)));
    }
    match &app.app_icon {
        Some((_, icon)) => ui.painter.image(icon, glyph),
        None => {
            ui.round(glyph, t.s(12.0), Color::hex(0x2B2D35));
            ui.icon(Icon::ArrowSwap, glyph.inset(t.s(11.0)), Color::hex(0x4C8DFF));
        }
    }

    let label = l("Add a Git Repository", "添加 Git 仓库");
    let font = t.font_w(13.0, Weight::Medium);
    let caps = "Ctrl+N";
    let caps_w = components::key_caps_width(ui, caps, 11.0);
    let icon = t.s(14.0);
    let w = t.s(16.0) + icon + t.s(8.0) + ui.text_width(&label, font).ceil() + t.s(8.0) + caps_w + t.s(16.0);
    let b = Rect::new(area.center().x - w / 2.0, y, w, button_h).snapped(ui.painter.scale());
    let r = ui.interact(Id::new("welcome-add"), b);
    ui.round(b, t.s(9.0), if r.hovered { t.selection.alpha(1.5f32.min(1.0 / t.selection.a.max(0.01))) } else { t.selection });
    let mut x = b.x + t.s(16.0);
    ui.icon(Icon::Add, Rect::new(x, b.center().y - icon / 2.0, icon, icon), t.text);
    x += icon + t.s(8.0);
    let lw = ui.text_width(&label, font).ceil();
    ui.label_with(Rect::new(x, b.y, lw + 1.0, b.h), &label, font, t.text, Align::Left, Overflow::Clip);
    x += lw + t.s(8.0);
    components::key_caps(ui, x, b.center().y, caps, 11.0);
    if r.clicked {
        app.present_add_project();
    }
    ui.label_with(
        Rect::new(area.x, b.bottom() + t.s(14.0), area.w, t.s(18.0)),
        &l("…or drop folders anywhere in this window", "…或者把文件夹拖进这个窗口"),
        t.font(12.0),
        t.text3,
        Align::Center,
        Overflow::Ellipsis,
    );
    // A repository on another computer (#13).
    let link = l("Add a repository over SSH…", "通过 SSH 添加仓库…");
    let font = t.font(12.0);
    let lw = ui.text_width(&link, font).ceil() + t.s(8.0);
    let lr = Rect::new(area.center().x - lw / 2.0, b.bottom() + t.s(38.0), lw, t.s(20.0));
    let hit = ui.interact(Id::new("welcome-add-ssh"), lr);
    if hit.hovered {
        ui.round(lr, t.s(5.0), t.hover);
    }
    ui.label_with(lr, &link, font, t.accent, Align::Center, Overflow::Clip);
    if hit.clicked {
        app.present_add_ssh_project();
    }
}

/// Shown instead of a project's panels (or the welcome) when it needs Git and none is found. Repositories inside WSL
/// work without it, with the distro's own git (#112): with WSL there, the page says so and offers to add one.
pub fn git_missing(app: &mut App, ui: &mut Ui, platform: &mut dyn Platform, area: Rect) {
    let t = ui.theme;
    let distros = app.wsl_distros.get_or_insert_with(|| platform.wsl_distros()).clone();
    let button_h = t.s(32.0);
    let link_h = if distros.is_empty() { 0.0 } else { t.s(14.0) + t.s(20.0) };
    let detail = if distros.is_empty() {
        l(
            "It uses Git for Windows. Install it from git-scm.com (the default options are fine), then check again.",
            "DiffCode 使用 Git for Windows。请从 git-scm.com 安装（默认选项即可），装好后再检查一次。",
        )
    } else {
        l(
            "Folders on Windows need Git for Windows: install it from git-scm.com (the default options are fine), then check again. Repositories inside WSL work without it, with the distro's own git.",
            "Windows 里的文件夹要用 Git for Windows：请从 git-scm.com 安装（默认选项即可），装好后再检查一次。WSL 里的仓库不用装，用的是发行版自己的 git。",
        )
    };
    let (glyph, y) = super::notice_layout(ui, area, &l("DiffCode needs Git", "DiffCode 需要 Git"), &detail, button_h + link_h);
    ui.icon(Icon::Cube, glyph.inset(t.s(4.0)), t.text3);
    let download = l("Download Git for Windows", "下载 Git for Windows");
    let again = l("Check Again", "重新检查");
    let w1 = button_width(ui, &download) + t.s(8.0);
    let w2 = button_width(ui, &again) + t.s(8.0);
    let gap = t.s(10.0);
    let x = area.center().x - (w1 + gap + w2) / 2.0;
    if button(ui, Id::new("git-download"), Rect::new(x, y, w1, button_h), &download, ButtonKind::Primary, true).clicked {
        app.requests.push(PlatformRequest::OpenUrl("https://git-scm.com/download/win".into()));
    }
    if button(ui, Id::new("git-again"), Rect::new(x + w1 + gap, y, w2, button_h), &again, ButtonKind::Secondary, true).clicked {
        app.check_git_again();
    }
    // The picker opens on the default distro's files, which hold its repositories.
    if let Some(distro) = distros.first() {
        let link = l("Add a Repository in WSL…", "添加 WSL 里的仓库…");
        let font = t.font(12.0);
        let lw = ui.text_width(&link, font).ceil() + t.s(8.0);
        let lr = Rect::new(area.center().x - lw / 2.0, y + button_h + t.s(14.0), lw, t.s(20.0));
        let hit = ui.interact(Id::new("git-add-wsl"), lr);
        if hit.hovered {
            ui.round(lr, t.s(5.0), t.hover);
        }
        ui.label_with(lr, &link, font, t.accent, Align::Center, Overflow::Clip);
        if hit.clicked {
            app.present_add_wsl_project(distro);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_drag_requires_a_hold_before_moving() {
        use crate::app::{project::Project, settings::Settings};
        use crate::input::Modifiers;
        use crate::markdown::{export::NoPainter, layout::tests::FakeBackend};
        use crate::theme::Theme;
        use crate::ui::UiState;
        use std::time::Instant;

        let mut app = App::new(Settings::default());
        for (id, name) in [(1, "first"), (2, "second")] {
            let mut project = Project::new(id, PathBuf::from(name));
            project.icon_looked = true;
            app.projects.push(project);
        }
        let theme = Theme::new(crate::theme_file::builtin("default").unwrap(), false, 13.0, 13.0);
        let mut state = UiState::default();
        state.double_click_interval = Some(Duration::from_millis(500));
        let mut vs = ViewState::default();
        let rect = Rect::new(0.0, 0.0, 250.0, 200.0);
        let start = Instant::now();
        let mut frame = |app: &mut App, millis, event: Option<Event>| {
            if let Some(event) = &event { state.observe(event); }
            let mut painter = NoPainter;
            let mut ui = Ui::begin(&mut state, &mut painter, &FakeBackend, &theme, event, rect.size());
            ui.now = start + Duration::from_millis(millis);
            projects(app, &mut vs, &mut ui, rect, None);
            ui.finish();
        };
        let source = Point::new(95.0, 20.0);
        let drift = Point::new(103.0, 20.0);
        let target = Point::new(103.0, 73.0);
        let press = || Event::MouseDown { pos: source, button: MouseButton::Left, clicks: 1, mods: Modifiers::NONE };
        let release = |pos| Event::MouseUp { pos, button: MouseButton::Left, mods: Modifiers::NONE };

        frame(&mut app, 0, Some(Event::MouseMove(source)));
        frame(&mut app, 10, Some(press()));
        assert!(app.project_drag.is_none());
        frame(&mut app, 20, Some(Event::MouseMove(drift)));
        assert!(app.project_drag.is_none());
        frame(&mut app, 320, None);
        assert!(app.project_drag.is_none(), "an early move cancels the hold");
        frame(&mut app, 330, Some(release(drift)));
        assert_eq!(app.selected, Some(1), "a quick move within the row still allows a click");

        frame(&mut app, 400, Some(press()));
        frame(&mut app, 700, None);
        assert!(app.project_drag.is_none(), "holding alone has no drag feedback");
        frame(&mut app, 701, Some(Event::MouseMove(drift)));
        assert!(app.project_drag.is_some());
        frame(&mut app, 720, Some(release(target)));
        assert!(app.project_drag.is_none());
        assert_eq!(app.projects.iter().map(|p| p.id).collect::<Vec<_>>(), [2, 1]);
    }

    #[test]
    fn a_windows_group_double_click_only_changes_folding() {
        use crate::app::{project::Project, settings::Settings};
        use crate::input::Modifiers;
        use crate::markdown::{export::NoPainter, layout::tests::FakeBackend};
        use crate::theme::Theme;
        use crate::ui::UiState;

        let mut app = App::new(Settings::default());
        let old = PathBuf::from("diffcode-group:old");
        let group = PathBuf::from("diffcode-group:team");
        app.settings.groups = vec![old.clone(), group.clone()];
        for (id, name, owner) in [(1, "first", &old), (2, "second", &group)] {
            let mut project = Project::new(id, PathBuf::from(name));
            project.icon_looked = true;
            app.settings.manual_group_members.insert(project_tree::key(&project.url), project_tree::key(owner));
            app.projects.push(project);
        }
        app.selected = Some(1);
        app.selected_group = Some(old.clone());
        app.list_visible = false;
        let theme = Theme::new(crate::theme_file::builtin("default").unwrap(), false, 13.0, 13.0);
        let mut state = UiState::default();
        state.double_click_interval = Some(Duration::from_millis(500));
        state.focus = Some(ids::canvas());
        let mut vs = ViewState::default();
        let rect = Rect::new(0.0, 0.0, 250.0, 200.0);
        let start = Instant::now();
        let mut frame = |app: &mut App, millis, event: Option<Event>| {
            if let Some(event) = &event { state.observe(event); }
            let mut painter = NoPainter;
            let mut ui = Ui::begin(&mut state, &mut painter, &FakeBackend, &theme, event, rect.size());
            ui.now = start + Duration::from_millis(millis);
            projects(app, &mut vs, &mut ui, rect, None);
            ui.finish();
            assert_eq!(state.focus, Some(ids::canvas()));
        };
        let pos = Point::new(95.0, 104.0);
        let down = |clicks| Event::MouseDown { pos, button: MouseButton::Left, clicks, mods: Modifiers::NONE };
        let up = || Event::MouseUp { pos, button: MouseButton::Left, mods: Modifiers::NONE };
        frame(&mut app, 0, Some(Event::MouseMove(pos)));
        frame(&mut app, 10, Some(down(1)));
        frame(&mut app, 30, Some(up()));
        assert_eq!(app.selected_group.as_ref(), Some(&old));
        assert_eq!(app.focus_request, None);
        frame(&mut app, 150, Some(down(2)));
        frame(&mut app, 170, Some(up()));
        frame(&mut app, 700, None);
        assert!(app.is_group_collapsed(&group));
        assert_eq!(app.selected_group.as_ref(), Some(&old));
        assert_eq!(app.selected, Some(1));
        assert_eq!(app.focus_request, None);
        assert!(!app.list_visible);

        frame(&mut app, 800, Some(down(1)));
        frame(&mut app, 820, Some(up()));
        assert_eq!(app.selected, Some(1));
        frame(&mut app, 1302, None);
        assert_eq!(app.selected_group, Some(group));
        assert_eq!(app.selected, Some(2));
        assert_eq!(app.focus_request, Some(ids::projects()));
        assert!(app.list_visible);
    }

    #[test]
    fn group_sort_uses_member_boundaries_and_stops_at_the_next_block() {
        let folder = PathBuf::from("diffcode-group:team");
        let row_h = 40.0;
        let step = row_h + ROW_SPACING;
        let row = project_tree::Row { index: 0, depth: 1, has_children: false, parent: None };
        let shown = |kind, top| Shown { kind, aside: true, pinned: false, top, key: String::new() };
        let items = [
            shown(Item::Group(folder.clone(), vec![0, 2]), None),
            shown(Item::Project(1, row, None, Some(folder.clone())), None),
            shown(Item::Project(2, row, Some(1), None), None),
            shown(Item::Project(3, row, None, Some(folder.clone())), None),
            shown(Item::Project(4, row, None, None), Some((vec![4], PathBuf::from("outside")))),
        ];
        let tops = [0.0, step, 2.0 * step, 3.0 * step, 4.0 * step];
        let target = |at| group_sort_target(&items, &tops, &folder, at, row_h);
        assert_eq!(target(step + 1.0), Some((Some(1), step - ROW_SPACING / 2.0)));
        assert_eq!(target(2.0 * step + row_h / 2.0), Some((Some(3), 3.0 * step - ROW_SPACING / 2.0)));
        assert_eq!(target(3.0 * step + row_h - 1.0), Some((None, 4.0 * step - ROW_SPACING / 2.0)));
        assert_eq!(target(4.0 * step), None);
        assert_eq!(target(row_h / 2.0), None);
    }

    /// The divider goes where it is dragged, from a row and a half down to the file tree's bar.
    #[test]
    fn a_dragged_height_is_kept_as_it_is() {
        let (row, room, tree) = (40.0, 700.0, 56.0);
        assert_eq!(projects_height(row, 40, 0.0, 800.0, Some(600.0), room, tree), 600.0);
        assert_eq!(projects_height(row, 40, 0.0, 800.0, Some(5000.0), room, tree), room - 1.0 - tree);
        // With a few projects the space under them stays, to drop folders on.
        assert_eq!(projects_height(row, 3, 0.0, 800.0, Some(600.0), room, tree), 600.0);
        assert_eq!(projects_height(row, 40, 0.0, 800.0, Some(0.0), room, tree), 63.0);
        // Automatic: about a third, cut mid-row.
        let auto = projects_height(row, 40, 0.0, 800.0, None, room, tree);
        assert!(auto <= 800.0 * 0.34);
        assert!(((auto / 42.0) - (auto / 42.0).floor() - 0.5).abs() < 0.01);
    }
}
