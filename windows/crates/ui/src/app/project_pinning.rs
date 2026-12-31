use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::project::{Project, ProjectId};
use super::settings::ProjectPlace;
use super::{project_tree, App};

pub(crate) fn can_pin(project: &Project) -> bool {
    !project.is_derived && project.worktree_of.is_none()
        && !project.error_message.as_ref().is_some_and(|error| error.starts_with("fatal: not a git repository"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::settings::{ProjectOrder, Settings};
    use std::path::PathBuf;

    #[test]
    fn pin_order_and_membership_survive_settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.ini");
        let mut app = App::new(Settings::load(&file));
        assert!(app.settings.pinned_projects.is_empty());
        let group = dir.path().join("team");
        let paths = [group.join("api"), PathBuf::from("ssh://me@example.com/srv/Web"), dir.path().join("tools"), dir.path().join("api-fix")];
        app.projects = paths.iter().enumerate().map(|(i, p)| Project::new(i as ProjectId + 1, p.clone())).collect();
        app.projects[3].worktree_of = Some(1);
        app.projects[3].is_derived = true;
        app.selected = Some(3);
        app.settings.groups = vec![group.clone()];
        app.settings.collapsed = vec![group.clone()];
        app.settings.inactive = vec![group];
        app.settings.inactive_folded = true;
        app.settings.project_order = ProjectOrder::Recent;

        app.toggle_pinned_project(1);
        app.toggle_pinned_project(2);
        app.step_pinned_project(1, false);
        app.toggle_pinned_project(3);
        app.toggle_pinned_project(4);
        assert_eq!(app.pinned_project_indices(), [2, 0, 1]);
        app.move_pinned_project(3, None);
        assert_eq!(app.pinned_project_indices(), [0, 1, 2]);
        assert_eq!(app.selected, Some(3));
        assert_eq!(app.settings.pinned_projects[1], "ssh://me@example.com/srv/Web");
        assert_eq!(Settings::load(&file).pinned_projects, app.settings.pinned_projects);

        app.settings.project_place = ProjectPlace::Rail;
        assert!(app.pinned_project_indices().is_empty());
        app.settings.project_place = ProjectPlace::List;
        assert_eq!(app.pinned_project_indices(), [0, 1, 2]);
        app.projects.remove(0);
        app.persist_projects();
        app.projects.push(Project::new(5, paths[0].clone()));
        assert!(!app.is_pinned_project(&paths[0]));
        assert_eq!(Settings::load(&file).pinned_projects, app.settings.pinned_projects);
    }
}

fn pinned_project_key(path: &Path) -> String {
    crate::core::ssh::location(path).map_or_else(
        || project_tree::key(path),
        |location| location.to_path().to_string_lossy().into_owned(),
    )
}

impl App {
    pub fn shows_pinned_projects(&self) -> bool {
        self.is_main_window() && self.settings.project_place == ProjectPlace::List
    }

    pub fn pinned_project_indices(&self) -> Vec<usize> {
        if !self.shows_pinned_projects() || self.settings.pinned_projects.is_empty() {
            return Vec::new();
        }
        let by_key: HashMap<_, _> = self.projects.iter().enumerate().filter(|(_, p)| can_pin(p))
            .map(|(index, p)| (pinned_project_key(&p.url), index)).collect();
        self.settings.pinned_projects.iter().filter_map(|key| by_key.get(key).copied()).collect()
    }

    pub fn toggle_pinned_project(&mut self, id: ProjectId) {
        if !self.shows_pinned_projects() {
            return;
        }
        let Some(project) = self.project(id).filter(|p| can_pin(p)) else { return };
        let key = pinned_project_key(&project.url);
        let order = &mut self.settings.pinned_projects;
        if let Some(index) = order.iter().position(|p| p == &key) {
            order.remove(index);
        } else {
            order.insert(0, key);
        }
        self.settings.save();
        self.update_dormancy();
    }

    pub fn is_pinned_project(&self, path: &Path) -> bool {
        self.settings.pinned_projects.contains(&pinned_project_key(path))
    }

    pub fn move_pinned_project(&mut self, id: ProjectId, before: Option<ProjectId>) {
        if before == Some(id) {
            return;
        }
        let Some(key) = self.project(id).map(|p| pinned_project_key(&p.url)) else { return };
        let next = match before {
            Some(id) => {
                let Some(p) = self.project(id) else { return };
                Some(pinned_project_key(&p.url))
            }
            None => None,
        };
        let order = &mut self.settings.pinned_projects;
        let Some(from) = order.iter().position(|p| p == &key) else { return };
        let to = match next {
            Some(key) => {
                let Some(index) = order.iter().position(|p| p == &key) else { return };
                index
            }
            None => order.len(),
        };
        let to = to - usize::from(from < to);
        if to != from {
            let key = order.remove(from);
            order.insert(to, key);
            self.settings.save();
        }
    }

    pub fn step_pinned_project(&mut self, id: ProjectId, down: bool) {
        let ids: Vec<_> = self.pinned_project_indices().iter().map(|&index| self.projects[index].id).collect();
        let Some(index) = ids.iter().position(|&p| p == id) else { return };
        let before = if down && index + 1 < ids.len() {
            ids.get(index + 2).copied()
        } else if !down && index > 0 {
            Some(ids[index - 1])
        } else {
            return;
        };
        self.move_pinned_project(id, before);
    }

    pub(super) fn clean_pinned_projects(&mut self) -> bool {
        if self.settings.pinned_projects.is_empty() {
            return false;
        }
        let mut listed: HashSet<_> = self.projects.iter().filter(|p| can_pin(p)).map(|p| pinned_project_key(&p.url)).collect();
        let before = self.settings.pinned_projects.len();
        self.settings.pinned_projects.retain(|key| listed.remove(key));
        self.settings.pinned_projects.len() != before
    }

    pub(super) fn save_clean_pinned_projects(&mut self) {
        if self.is_main_window() && self.clean_pinned_projects() {
            self.settings.save();
        }
    }
}
