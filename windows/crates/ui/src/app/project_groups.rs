use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::dialog::{DialogRequest, DialogStyle};
use super::project::ProjectId;
use super::{project_names, project_tree, App, MenuItem};
use crate::core::lang::l;
use crate::core::lf;
use crate::geom::Point;
use crate::icons::Icon;

// Manual groups use a stable identifier in the slots that hold a scanned group's directory.
const MANUAL_GROUP_PREFIX: &str = "diffcode-group:";

pub(super) fn is_manual(group: &Path) -> bool {
    group.to_str().is_some_and(|s| s.starts_with(MANUAL_GROUP_PREFIX))
}

impl App {
    pub fn is_manual_group(&self, group: &Path) -> bool {
        is_manual(group)
    }

    pub fn group_name(&self, group: &Path) -> String {
        self.settings
            .group_names
            .get(&project_tree::key(group))
            .cloned()
            .unwrap_or_else(|| folder_name(group))
    }

    pub fn group_description(&self, group: &Path) -> String {
        if is_manual(group) {
            self.group_name(group)
        } else {
            group.display().to_string()
        }
    }

    pub(super) fn project_group_index(&self, project: &str, groups: &[String]) -> Option<usize> {
        self.settings
            .manual_group_members
            .get(project)
            .and_then(|group| groups.iter().position(|g| g == group))
            .or_else(|| project_tree::group_of(project, groups))
    }

    pub(super) fn project_group_indices(&self, keys: &[String], groups: &[String]) -> Vec<Option<usize>> {
        keys.iter().map(|key| self.project_group_index(key, groups)).collect()
    }

    pub(super) fn lines_with_groups(&self, rows: &[project_tree::Row], collapsed: &[String], query: Option<&str>) -> Vec<project_tree::Line> {
        let keys = self.project_keys();
        let groups = self.group_keys();
        let owners = self.project_group_indices(&keys, &groups);
        let empty = self.settings.groups.iter().enumerate().filter_map(|(i, folder)| {
            (is_manual(folder) && query.is_none_or(|q| project_tree::matches(&[&self.group_name(folder)], q))).then_some(i)
        });
        project_tree::lines(rows, &groups, collapsed, |i| owners[i], empty)
    }

    pub fn ask_new_project_group(&mut self) {
        if !self.is_main_window() {
            return;
        }
        let request = DialogRequest::new(
            DialogStyle::Info,
            Icon::Folder,
            l("New Project Group", "新建项目分组"),
            l("Create", "创建"),
        )
        .with_input(l("Group name", "分组名称"), "", required_name)
        .answer(|app, answer| app.create_project_group(&answer.text));
        self.ask(request);
    }

    fn create_project_group(&mut self, name: &str) {
        let Some(name) = project_names::cleaned(name, "") else { return };
        let mut id = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let folder = loop {
            let folder = PathBuf::from(format!("{MANUAL_GROUP_PREFIX}{id}"));
            if !self.settings.groups.contains(&folder) {
                break folder;
            }
            id += 1;
        };
        self.settings.group_names.insert(project_tree::key(&folder), name);
        self.settings.groups.push(folder.clone());
        self.select_group(folder);
        self.reveal_selected_project = true;
        self.persist_projects();
    }

    pub fn ask_rename_project_group(&mut self, folder: PathBuf) {
        let name = self.group_name(&folder);
        let manual = is_manual(&folder);
        let request = DialogRequest::new(
            DialogStyle::Info,
            Icon::Edit,
            lf!("Rename “{name}”", "重命名“{name}”"),
            l("Rename", "重命名"),
        )
        .with_input(
            l("Group name", "分组名称"),
            &name,
            move |text| if manual { required_name(text) } else { None },
        )
        .answer(move |app, answer| {
            if !app.settings.groups.contains(&folder) {
                return;
            }
            let key = project_tree::key(&folder);
            let original_name = if manual { String::new() } else { folder_name(&folder) };
            if let Some(name) = project_names::cleaned(&answer.text, &original_name) {
                app.settings.group_names.insert(key, name);
            } else if !manual {
                app.settings.group_names.remove(&key);
            }
            app.settings.save();
        });
        self.ask(request);
    }

    pub fn can_move_to_project_group(&self, id: ProjectId) -> bool {
        self.is_main_window()
            && self
                .projects
                .iter()
                .position(|p| p.id == id && !p.is_derived)
                .is_some_and(|i| self.project_parents()[i].is_none())
    }

    pub fn can_leave_manual_group(&self, id: ProjectId) -> bool {
        self.group_of_project(id).is_some_and(|i| is_manual(&self.settings.groups[i]))
    }

    pub fn show_project_group_choices(&mut self, id: ProjectId, at: Point) {
        if !self.can_move_to_project_group(id) {
            return;
        }
        let current = self.group_of_project(id);
        let items: Vec<_> = self
            .settings
            .groups
            .iter()
            .enumerate()
            .filter(|(_, folder)| is_manual(folder))
            .map(|(i, folder)| {
                let folder = folder.clone();
                MenuItem::new(self.group_name(&folder), move |app| app.move_to_project_group(id, Some(folder))).checked(current == Some(i))
            })
            .collect();
        self.open_choice_menu(at, items);
    }

    pub fn show_picked_project_group_choices(&mut self, keys: &std::collections::HashSet<String>, at: Point) {
        let ids: Vec<ProjectId> = self
            .projects
            .iter()
            .filter(|p| keys.contains(&project_tree::key(&p.url)) && self.can_move_to_project_group(p.id))
            .map(|p| p.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let items: Vec<_> = self
            .settings
            .groups
            .iter()
            .filter(|folder| is_manual(folder))
            .map(|folder| {
                let folder = folder.clone();
                let selected = ids.iter().all(|id| self.group_of_project(*id).is_some_and(|i| self.settings.groups[i] == folder));
                let moved = ids.clone();
                MenuItem::new(self.group_name(&folder), move |app| app.move_projects_to_group(&moved, folder.clone())).checked(selected)
            })
            .collect();
        if !items.is_empty() {
            self.open_choice_menu(at, items);
        }
    }

    pub fn leave_manual_group(&mut self, id: ProjectId) {
        if self.can_leave_manual_group(id) {
            self.move_to_project_group(id, None);
        }
    }

    pub fn show_group_repository_choices(&mut self, folder: PathBuf, at: Point) {
        if !is_manual(&folder) || !self.settings.groups.contains(&folder) {
            return;
        }
        let members = self.group_projects(&folder);
        let parents = self.project_parents();
        let mut items = self
            .projects
            .iter()
            .enumerate()
            .filter(|(i, p)| parents[*i].is_none() && !p.is_derived && !members.contains(&p.id))
            .map(|(_, p)| {
                let (id, folder) = (p.id, folder.clone());
                MenuItem::new(p.name.clone(), move |app| app.move_to_project_group(id, Some(folder))).shortcut(crate::core::ssh::display(&p.url))
            })
            .collect::<Vec<_>>();
        items.push(MenuItem::separator());
        items.push(MenuItem::new(l("Choose a Git Repository…", "选择 Git 仓库…"), move |app| {
            app.pick_repository_for_group(folder)
        }));
        self.open_menu(at, items);
    }

    fn pick_repository_for_group(&mut self, folder: PathBuf) {
        self.requests.push(super::PlatformRequest::PickFolder {
            title: l("Choose a Git repository", "选择 Git 仓库"),
            then: Box::new(move |app, path| app.add_projects_to_group(vec![path], Some(folder))),
        });
    }

    pub fn move_projects_to_group(&mut self, ids: &[ProjectId], folder: PathBuf) {
        if !self.settings.groups.contains(&folder) {
            return;
        }
        for id in ids {
            if !self.can_move_to_project_group(*id) {
                continue;
            }
            let Some(project) = self.project(*id).map(|p| project_tree::key(&p.url)) else {
                continue;
            };
            self.settings.manual_group_members.insert(project, project_tree::key(&folder));
        }
        self.select_group(folder);
        self.reveal_selected_project = true;
        self.update_dormancy();
        self.persist_projects();
    }

    fn move_to_project_group(&mut self, id: ProjectId, folder: Option<PathBuf>) {
        if !self.can_move_to_project_group(id) {
            return;
        }
        let Some(project) = self.project(id).map(|p| project_tree::key(&p.url)) else {
            return;
        };
        match &folder {
            Some(folder) if is_manual(folder) && self.settings.groups.contains(folder) => {
                self.settings.manual_group_members.insert(project, project_tree::key(folder));
            }
            Some(_) => return,
            None => {
                self.settings.manual_group_members.remove(&project);
            }
        }
        if let Some(folder) = folder {
            self.select_group(folder);
        } else {
            self.select(id);
        }
        self.reveal_selected_project = true;
        self.update_dormancy();
        self.persist_projects();
    }
}

fn required_name(text: &str) -> Option<String> {
    project_names::cleaned(text, "")
        .is_none()
        .then(|| l("Enter a group name", "请输入分组名称"))
}

fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| folder.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::settings::Settings;

    fn answer_name(app: &mut App, name: &str) {
        app.dialog.as_mut().unwrap().input.as_mut().unwrap().field.set_text(name);
        app.answer_dialog(true);
    }

    #[test]
    fn sorting_group_members_keeps_the_group_in_place_and_saves_order() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.ini");
        let folder = PathBuf::from("diffcode-group:team");
        let paths = ["first", "outside", "first/child", "second", "third"].map(|name| dir.path().join(name));
        let mut app = App::new(Settings::load(&settings));
        let [first, outside, child, second, third] = paths.clone().map(|path| app.install(path));
        app.settings.groups.push(folder.clone());
        for i in [0, 3, 4] {
            app.settings.manual_group_members.insert(project_tree::key(&paths[i]), project_tree::key(&folder));
        }

        app.move_project_within_group(third, &folder, Some(first));
        app.move_project_within_group(first, &folder, None);
        app.move_project_within_group(first, &folder, Some(outside));
        assert_eq!(app.group_projects(&folder), [third, second, first, child]);
        assert_eq!(Settings::load(&settings).projects, [4, 1, 2, 3, 0].map(|i| paths[i].clone()));
    }

    #[test]
    fn manual_group_keeps_its_name_and_members_across_launches() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.ini");
        let folder = dir.path().join("imported");
        let first = folder.join("first");
        let second = dir.path().join("elsewhere").join("second");
        let nested = second.join("nested");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&nested).unwrap();

        let mut app = App::new(Settings::load(&settings));
        app.settings.groups.push(folder.clone());
        let a = app.install(first.clone());
        let b = app.install(second.clone());
        let c = app.install(nested.clone());
        app.ask_rename_project_group(folder.clone());
        answer_name(&mut app, "Imported repos");
        assert_eq!(app.group_name(&folder), "Imported repos");

        app.ask_new_project_group();
        answer_name(&mut app, " ");
        assert!(app.dialog.is_some(), "the name is required");
        answer_name(&mut app, "Release checklist");
        let group = app.group_in_view().unwrap();
        assert!(app.group_projects(&group).is_empty());
        assert!(app.project_tabs().iter().any(|tab| tab.path == group && tab.roots.is_empty()));
        assert_eq!(Settings::load(&settings).group_names[&project_tree::key(&group)], "Release checklist");

        app.move_to_project_group(a, Some(group.clone()));
        app.move_to_project_group(b, Some(group.clone()));
        assert_eq!(app.group_projects(&group), [a, b, c]);
        assert!(app.group_projects(&folder).is_empty());
        app.ask_rename_project_group(group.clone());
        answer_name(&mut app, "发布准备");
        assert_eq!(app.group_in_view(), Some(group.clone()));
        assert_eq!(app.project_matches("发布准备"), [0, 1].into_iter().collect());

        let mut reopened = App::new(Settings::load(&settings));
        let a = reopened.install(first.clone());
        let b = reopened.install(second.clone());
        let c = reopened.install(nested.clone());
        assert_eq!(reopened.group_name(&group), "发布准备");
        assert_eq!(reopened.group_name(&folder), "Imported repos");
        assert_eq!(reopened.group_projects(&group), [a, b, c]);
        assert_eq!(reopened.tab_key_of(c), Some(project_tree::key(&group)));

        reopened.move_to_project_group(a, None);
        assert_eq!(reopened.group_projects(&folder), [a]);
        assert_eq!(reopened.group_projects(&group), [b, c]);
        reopened.ungroup(group.clone());
        assert!(reopened.settings.manual_group_members.is_empty());
        assert!(reopened.project(b).is_some() && reopened.project(c).is_some());
        assert!(first.is_dir() && second.is_dir() && nested.is_dir());
        assert!(!Settings::load(&settings).groups.contains(&group));
    }

    #[test]
    fn a_repository_chosen_on_disk_is_imported_into_the_manual_group() {
        if !crate::core::git::is_available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        crate::core::git::cmd(&repo, ["init", "-q"]).run().unwrap();

        let mut app = App::new(Settings::default());
        app.create_project_group("Work");
        let group = app.group_in_view().unwrap();
        app.pick_repository_for_group(group.clone());
        let Some(super::super::PlatformRequest::PickFolder { then, .. }) = app.requests.pop() else { panic!("opens the folder picker") };
        then(&mut app, repo.clone());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        while std::time::Instant::now() < deadline {
            app.tick();
            if !app.jobs.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let members = app.group_projects(&group);
        assert_eq!(members.len(), 1);
        assert!(super::super::same_path(&app.project(members[0]).unwrap().url, &repo));
        assert_eq!(app.group_in_view(), Some(group.clone()));

        app.remove_project(members[0]);
        assert!(app.group_projects(&group).is_empty());
        assert_eq!(app.group_in_view(), Some(group));
        assert!(repo.join(".git").is_dir());
    }
}
