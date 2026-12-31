use super::change_tree::{self, ChangeRow};
use super::project::{Project, ProjectId, ProjectTab};
use super::{App, MenuItem};
use crate::core::git::ChangeKind;
use crate::core::lang::l;

impl App {
    pub(crate) fn git_status_project(&self) -> Option<&Project> {
        if self.needs_missing_git() || self.is_comparison_window() || self.group_in_view().is_some() {
            return None;
        }
        self.current_project().filter(|p| p.has_loaded && p.error_message.is_none())
    }

    pub(crate) fn git_status_sync_items(&self, id: ProjectId) -> Vec<MenuItem> {
        let Some(project) = self.git_status_project().filter(|p| p.id == id) else { return Vec::new() };
        let status = &project.status;
        let busy = project.activity.is_some();
        let can_push = !busy && status.branch.is_some();
        let can_pull = can_push && status.operation.is_none();
        let same = move |app: &App| app.git_status_project().is_some_and(|p| p.id == id && p.activity.is_none());
        vec![
            MenuItem::new(l("Fetch", "获取远程更新"), move |app| { if same(app) { app.fetch_project(id); } }).disabled(busy),
            MenuItem::new(l("Update Project (Pull)…", "更新项目 (拉取)…"), move |app| { if same(app) { app.ask_to_pull(None, id); } }).disabled(!can_pull),
            MenuItem::new(l("Push…", "推送…"), move |app| { if same(app) { app.push_project(id); } }).disabled(!can_push),
            MenuItem::separator(),
            MenuItem::new(l("Branches and Git Graph…", "分支与 Git 树…"), move |app| {
                if app.git_status_project().is_some_and(|p| p.id == id) { app.toggle_git_graph(); }
            }),
        ]
    }

    pub(crate) fn reveal_git_operation(&mut self, id: ProjectId) {
        if self.git_status_project().is_none_or(|p| p.id != id) {
            return;
        }
        self.leave_maximized_terminal();
        self.end_comparison_in(id);
        self.set_tab(ProjectTab::Changes);
        let Some(p) = self.project_mut(id) else { return };
        if let Some(conflict) = p.changes().iter().find(|change| change.kind == ChangeKind::Conflicted).cloned() {
            p.filter.set_text("");
            for folder in change_tree::ancestors(&conflict.path, &p.collapsed) {
                p.collapsed.remove(&folder);
            }
            let row = ChangeRow::change_id(&conflict);
            p.selected_change_id = Some(row.clone());
            p.selected_change_ids = [row].into_iter().collect();
            p.reveal_change = true;
            self.change_selection_changed(id);
            self.viewer_visible = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::settings::Settings;
    use crate::core::git::FileChange;
    use crate::core::remote::RepoOperation;

    #[test]
    fn git_status_reveals_a_conflict_and_keeps_operations_scoped() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(Settings::load(&temp.path().join("settings.ini")));
        let mut project = Project::new(1, temp.path().to_path_buf());
        project.has_loaded = true;
        project.status.branch = Some("main".into());
        project.status.changes.push(FileChange::new("nested/conflict.txt", None, ChangeKind::Conflicted));
        project.status.operation = Some(RepoOperation::Merge);
        project.tab = ProjectTab::Log;
        project.filter.set_text("no match");
        app.projects.push(project);
        app.selected = Some(1);
        app.list_visible = false;
        app.terminals.maximized = true;
        let items = app.git_status_sync_items(1);
        assert_eq!(items.len(), 5);
        assert!(items[3].separator && items[4].enabled);
        app.project_mut(1).unwrap().activity = Some("Fetching".into());
        let items = app.git_status_sync_items(1);
        assert!(items[..3].iter().all(|item| !item.enabled));
        assert!(items[4].enabled);
        app.project_mut(1).unwrap().activity = None;
        assert!(app.git_status_sync_items(2).is_empty());
        assert!(!app.jobs.busy());

        app.reveal_git_operation(1);

        assert!(app.list_visible);
        assert!(!app.terminals.maximized);
        let project = app.current_project().unwrap();
        assert_eq!(project.tab, ProjectTab::Changes);
        assert!(project.filter.text.is_empty());
        assert_eq!(project.selected_change_id, Some(ChangeRow::change_id(&project.changes()[0])));
        assert_eq!(app.viewer.request.as_ref().map(|r| r.path.as_str()), Some("nested/conflict.txt"));

        let project = app.project_mut(1).unwrap();
        project.status.changes.clear();
        project.status.operation = Some(RepoOperation::Rebase);
        app.set_tab(ProjectTab::Log);
        app.reveal_git_operation(1);
        let project = app.current_project().unwrap();
        assert_eq!(project.tab, ProjectTab::Changes);
        assert_eq!(project.status.operation, Some(RepoOperation::Rebase));
        assert_eq!(project.status.conflict_count(), 0);
    }
}
