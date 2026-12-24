use super::{components, ViewState};
use crate::app::App;
use crate::core::lang::l;
use crate::geom::{Rect, Size};
use crate::icons::Icon;
use crate::paint::Overflow;
use crate::ui::{Align, Id, Ui};
use crate::widgets::{icon_button, scroll_area};

pub(super) fn panel(app: &mut App, vs: &mut ViewState, ui: &mut Ui, mut area: Rect) {
    let theme = ui.theme;
    let revision = app.vscode_launch.revision;
    let project = app.vscode_launch.project;
    let header = area.take_top(theme.s(32.0));
    let refresh = Rect::new(header.right() - theme.s(34.0), header.y, theme.s(26.0), header.h);
    components::section_label(
        ui,
        header.x + theme.s(16.0),
        header.center().y,
        refresh.x - header.x - theme.s(20.0),
        &l("Run", "运行"),
    );
    if icon_button(
        ui,
        Id::new("vscode-run-refresh"),
        refresh,
        Icon::ArrowClockwise,
        &l("Reload launch.json", "刷新 launch.json"),
        project.is_some(),
        false,
    )
    .clicked
    {
        app.refresh_vscode_launch();
    }
    let rows = match (&app.vscode_launch.result, project) {
        (_, None) => return notice(ui, area, &l("Select a repository", "请选择一个仓库")),
        (None, _) => {
            components::spinner(ui, area.center(), theme.s(6.0), theme.text3);
            return;
        }
        (Some(Err(message)), _) => return notice(ui, area, message),
        (Some(Ok(rows)), _) if rows.is_empty() => return notice(ui, area, &l("No launch configurations", "没有运行配置")),
        (Some(Ok(rows)), _) => rows,
    };
    let step = theme.s(38.0);
    let id = Id::new("vscode-run-list");
    let appeared = vs.appeared(id);
    let scroll = vs.scroll(id);
    if appeared {
        *scroll = Default::default();
    }
    scroll_area(ui, id, area, step * rows.len() as f32, scroll);
    let mut picked = None;
    ui.clipped(area, |ui| {
        let first = (scroll.offset / step) as usize;
        let visible = (area.h / step).ceil() as usize + 1;
        for (index, row) in rows.iter().enumerate().skip(first).take(visible) {
            let bounds = Rect::new(
                area.x + theme.s(8.0),
                area.y + step * index as f32 - scroll.offset,
                area.w - theme.s(20.0),
                step,
            );
            let action = Rect::new(bounds.x, bounds.y, theme.s(28.0), step);
            let (enabled, icon, detail) = match &row.command {
                Ok(command) => (true, Icon::Play, command.line.as_str()),
                Err(reason) => (false, Icon::Warning, reason.as_str()),
            };
            let row_id = Id::new("vscode-run-command").with((revision, index));
            if icon_button(ui, row_id, action, icon, detail, enabled, false).clicked {
                picked = Some(index);
            }
            let x = action.right() + theme.s(4.0);
            let width = (bounds.right() - x).max(0.0);
            let name = Rect::new(x, bounds.y + theme.s(2.0), width, theme.s(17.0));
            let summary = Rect::new(x, name.bottom(), width, theme.s(16.0));
            ui.label_with(name, &row.name, theme.font(12.5), theme.text, Align::Left, Overflow::Ellipsis);
            ui.label_with(summary, detail, theme.font(11.0), theme.text3, Align::Left, Overflow::Ellipsis);
            let hint = ui.interact(row_id.with("detail"), Rect::new(x, bounds.y, width, step));
            ui.tooltip(&hint, detail);
        }
    });
    if let Some(index) = picked {
        app.run_vscode_configuration(revision, index);
    }
}

fn notice(ui: &mut Ui, area: Rect, message: &str) {
    let theme = ui.theme;
    let bounds = area.centered(Size::new((area.w - theme.s(28.0)).max(0.0), theme.s(28.0)));
    ui.label_with(bounds, message, theme.font(12.0), theme.text2, Align::Center, Overflow::Ellipsis);
    let hit = ui.interact(Id::new("vscode-run-notice"), bounds);
    ui.tooltip(&hit, message);
}
