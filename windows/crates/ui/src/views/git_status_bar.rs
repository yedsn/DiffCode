use crate::app::search::QuickOpenMode;
use crate::app::App;
use crate::core::{lang::l, lf};
use crate::geom::{Color, Rect, Size};
use crate::icons::Icon;
use crate::paint::{Overflow, Weight};
use crate::ui::{Align, Id, Ui};

pub(super) fn height(ui: &Ui) -> f32 {
    ui.theme.s(25.0) + 1.0
}

pub(super) fn draw(app: &mut App, ui: &mut Ui, bar: Rect) {
    let t = ui.theme;
    ui.fill(bar, t.panel);
    ui.hline(bar.x, bar.y, bar.w, t.hairline);
    let Some(project) = app.git_status_project() else { return };
    let id = project.id;
    let branch = project.branch_label();
    let status = &project.status;
    let activity = project.activity.clone();
    let sync = status.upstream.as_ref().map(|_| format!("↑{} ↓{}", status.ahead, status.behind)).unwrap_or_default();
    let sync_color = if status.upstream.is_some() && (status.ahead > 0 || status.behind > 0) { t.text } else { t.text2 };
    let sync_tip = activity.clone().or_else(|| status.upstream.as_ref().map(|name| {
        lf!("Compared with {name} as of the last fetch", "与 {name} 比较，以上次获取为准")
    })).unwrap_or_else(|| l("Fetch, pull, push or show the Git graph", "获取、拉取、推送或打开 Git 树"));
    let count = status.conflict_count();
    let operation = match count {
        0 => status.operation.map(|operation| operation.title()),
        1 => Some(l("1 conflict", "1 个冲突")),
        _ => Some(lf!("{count} conflicts", "{count} 个冲突")),
    };
    let row = bar.inset_by(t.s(4.0), 1.0 + t.s(2.0), t.s(4.0), t.s(2.0));
    let gap = t.s(2.0);
    let font = t.font_w(11.0, Weight::Medium);
    let item_width = |ui: &mut Ui, text: &str| {
        if text.is_empty() { t.s(24.0) } else { ui.text_width(text, font).ceil() + t.s(29.0) }
    };
    let sync_w = item_width(ui, &sync).min(row.w * 0.29);
    let op_w = operation.as_deref().map_or(0.0, |s| item_width(ui, s).min(row.w * 0.37));
    let branch_w = (item_width(ui, &branch) + t.s(12.0)).min(t.s(220.0)).min((row.w - sync_w - op_w - gap * 2.0).max(0.0));

    let branch_button = Rect::new(row.x, row.y, branch_w, row.h);
    let branch_tip = lf!("Switch branch · {branch}", "切换分支 · {branch}");
    if item(ui, "status-branch", branch_button, Icon::Branch, &branch, &branch_tip, t.text2, t.text2, false, true) {
        app.show_quick_open(QuickOpenMode::Checkout);
    }
    let sync_button = Rect::new(branch_button.right() + gap, row.y, sync_w, row.h);
    if item(ui, "status-sync", sync_button, Icon::ArrowSync, &sync, &sync_tip, t.text2, sync_color, activity.is_some(), false) {
        let items = app.git_status_sync_items(id);
        app.open_menu_from(sync_button, items);
    }
    if let Some(operation) = operation {
        let button = Rect::new(sync_button.right() + gap, row.y, op_w, row.h);
        let icon = if count > 0 { Icon::Warning } else { Icon::Merge };
        if item(ui, "status-operation", button, icon, &operation, &operation, t.warning, t.warning, false, false) {
            app.reveal_git_operation(id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn item(ui: &mut Ui, id: &str, rect: Rect, icon: Icon, label: &str, tip: &str, icon_color: Color, text_color: Color, busy: bool, branch: bool) -> bool {
    let t = ui.theme;
    let hit = ui.interact(Id::new(id), rect);
    if hit.hovered { ui.round(rect, t.s(4.0), if hit.dragging { t.pressed } else { t.hover }); }
    ui.tooltip(&hit, tip);
    ui.clipped(rect, |ui| {
        let icon_size = t.s(12.0);
        let icon_box = Rect::new(rect.x + t.s(6.0), rect.center().y - icon_size / 2.0, icon_size, icon_size);
        if busy {
            super::components::spinner(ui, icon_box.center(), t.s(5.0), icon_color);
        } else {
            let size = if icon == Icon::ArrowSync { t.s(10.0) } else { icon_size };
            ui.icon(icon, icon_box.centered(Size::new(size, size)), icon_color);
        }
        let x = icon_box.right() + t.s(4.0);
        if !label.is_empty() {
            let tail = t.s(if branch { 18.0 } else { 6.0 });
            let text = Rect::new(x, rect.y, (rect.right() - x - tail).max(0.0), rect.h);
            ui.label_with(text, label, t.font_w(11.0, Weight::Medium), text_color, Align::Left, Overflow::EllipsisMiddle);
        }
        if branch {
            let size = t.s(9.0);
            let chevron = Rect::new(rect.right() - t.s(6.0) - size, rect.center().y - size / 2.0, size, size);
            ui.icon(Icon::ChevronDown, chevron, icon_color);
        }
    });
    hit.clicked
}
