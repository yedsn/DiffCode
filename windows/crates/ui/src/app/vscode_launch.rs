use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{App, ProjectId};
use crate::core::lang::l;
use crate::core::lf;
use crate::theme_file::Json;

#[derive(Default)]
pub(crate) struct Panel {
    pub open: bool,
    pub revision: u64,
    pub project: Option<ProjectId>,
    pub result: Option<Result<Vec<Configuration>, String>>,
}

impl Panel {
    fn complete(&mut self, revision: u64, result: Result<Vec<Configuration>, String>) {
        if self.open && self.revision == revision {
            self.result = Some(result);
        }
    }
}

impl App {
    fn vscode_project(&self) -> Option<ProjectId> {
        if self.group_in_view().is_some() {
            return None;
        }
        self.current_project().map(|project| project.id)
    }

    pub(crate) fn toggle_vscode_launch(&mut self) {
        self.vscode_launch.open = !self.vscode_launch.open;
        self.refresh_vscode_launch();
    }

    pub(crate) fn update_vscode_launch(&mut self) {
        if self.vscode_launch.open && self.vscode_launch.project != self.vscode_project() {
            self.refresh_vscode_launch();
        }
    }

    pub(crate) fn refresh_vscode_launch(&mut self) {
        let project = self.vscode_launch.open.then(|| self.vscode_project()).flatten();
        let panel = &mut self.vscode_launch;
        panel.revision += 1;
        panel.project = project;
        panel.result = None;
        let Some(id) = project else { return };
        let Some(root) = self.project(id).map(|project| project.url.clone()) else {
            return;
        };
        if crate::core::wsl::location(&root).is_some() {
            self.vscode_launch.result = Some(Err(l("Select a Windows or SSH repository", "请选择 Windows 或 SSH 仓库")));
            return;
        }
        let revision = self.vscode_launch.revision;
        let chinese = crate::core::lang::is_chinese();
        self.jobs.spawn(
            move || crate::core::lang::speaking(chinese, || read(&root)),
            move |app, result| app.vscode_launch.complete(revision, result),
        );
    }

    pub(crate) fn run_vscode_configuration(&mut self, revision: u64, index: usize) {
        let Some(project) = self.vscode_project() else { return };
        let panel = &self.vscode_launch;
        if !panel.open || panel.project != Some(project) || panel.revision != revision {
            return;
        }
        let Some(Ok(rows)) = &panel.result else { return };
        let Some(row) = rows.get(index) else { return };
        if let Ok(command) = &row.command {
            self.run_vscode_script(row.name.clone(), command.clone(), row.occurrence, project);
        }
    }
}

#[derive(Debug)]
pub(crate) struct Configuration {
    pub name: String,
    pub occurrence: usize,
    pub command: Result<Command, String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Command {
    pub line: String,
    pub directory: PathBuf,
}

pub(crate) fn read(root: &Path) -> Result<Vec<Configuration>, String> {
    let (text, expansion_root) = if let Some(at) = crate::core::ssh::location(root) {
        let path = format!("{}/.vscode/launch.json", at.path.trim_end_matches('/'));
        let command = format!("cat -- {}", crate::core::ssh::quote(&path));
        let reply = crate::core::ssh::run(&at.target, &command, None).map_err(|error| error.message())?;
        if reply.status != 0 {
            let error = reply.error_text();
            return Err(if error.is_empty() {
                l("No .vscode/launch.json in this repository", "此仓库没有 .vscode/launch.json")
            } else {
                lf!("Could not read launch.json: {error}", "无法读取 launch.json：{error}")
            });
        }
        (reply.output_text(), PathBuf::from(at.path))
    } else {
        let text = std::fs::read_to_string(root.join(".vscode/launch.json")).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                l("No .vscode/launch.json in this repository", "此仓库没有 .vscode/launch.json")
            } else {
                lf!("Could not read launch.json: {error}", "无法读取 launch.json：{error}")
            }
        })?;
        (text, root.to_path_buf())
    };
    parse(&text, root, &expansion_root)
}

fn parse(text: &str, root: &Path, expansion_root: &Path) -> Result<Vec<Configuration>, String> {
    let json = Json::parse_document(text)?;
    let Some(Json::Array(configurations)) = json.get("configurations") else {
        return Err(l("launch.json needs a configurations array", "launch.json 需要 configurations 数组"));
    };
    let mut seen = HashMap::new();
    Ok(configurations
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let name = field(entry, "name");
            let occurrence = name
                .map(|name| {
                    let count = seen.entry(name).or_insert(0);
                    *count += 1;
                    *count
                })
                .unwrap_or(0);
            let number = index + 1;
            Configuration {
                name: name.map(str::to_owned).unwrap_or_else(|| lf!("Configuration {number}", "配置 {number}")),
                occurrence,
                command: command(entry, root, expansion_root),
            }
        })
        .collect())
}


fn field<'a>(entry: &'a Json, key: &str) -> Option<&'a str> {
    entry.get(key).and_then(Json::as_str).map(str::trim).filter(|value| !value.is_empty())
}

fn command(entry: &Json, root: &Path, expansion_root: &Path) -> Result<Command, String> {
    if field(entry, "name").is_none() {
        return Err(l("A configuration needs a name", "配置缺少名称"));
    }
    if field(entry, "type") != Some("node-terminal") || field(entry, "request") != Some("launch") {
        return Err(l("Requires a node-terminal launch configuration", "仅支持 node-terminal 启动配置"));
    }
    for key in [
        "preLaunchTask",
        "postDebugTask",
        "env",
        "envFile",
        "windows",
        "linux",
        "osx",
        "runtimeExecutable",
        "runtimeArgs",
        "program",
        "args",
    ] {
        if entry.get(key).is_some() {
            return Err(lf!("VS Code field {key} is unsupported", "暂不支持 VS Code 字段 {key}"));
        }
    }
    let line = field(entry, "command").ok_or_else(|| l("A configuration needs a command", "配置缺少命令"))?;
    let line = expand(line, expansion_root).map_err(|variable| lf!("Unsupported command variable {variable}", "命令中有不支持的变量 {variable}"))?;
    let directory = match entry.get("cwd") {
        None => root.to_path_buf(),
        Some(_) => {
            let cwd = field(entry, "cwd").ok_or_else(|| l("The working directory must be a path", "工作目录必须是路径"))?;
            let cwd = expand(cwd, expansion_root)
                .map_err(|variable| lf!("Unsupported working directory variable {variable}", "工作目录中有不支持的变量 {variable}"))?;
            if let Some(at) = crate::core::ssh::location(root) {
                let path = if cwd.starts_with('/') {
                    cwd
                } else {
                    format!("{}/{}", at.path.trim_end_matches('/'), cwd)
                };
                at.sibling(&path)
            } else {
                root.join(cwd)
            }
        }
    };
    check_directory(&directory)?;
    Ok(Command { line, directory })
}

pub(super) fn check_directory(directory: &Path) -> Result<(), String> {
    if let Some(at) = crate::core::ssh::location(directory) {
        let command = format!("test -d -- {}", crate::core::ssh::quote(&at.path));
        let reply = crate::core::ssh::run(&at.target, &command, None).map_err(|error| error.message())?;
        if reply.status == 0 {
            return Ok(());
        }
        let path = crate::core::ssh::display(directory);
        return Err(lf!("Working directory is unavailable: {path}", "工作目录不可用：{path}"));
    }
    if directory.is_dir() {
        Ok(())
    } else {
        let path = directory.display();
        Err(lf!("Working directory is unavailable: {path}", "工作目录不可用：{path}"))
    }
}

fn expand(text: &str, root: &Path) -> Result<String, String> {
    let mut expanded = String::new();
    let mut rest = text;
    while let Some((before, variable)) = rest.split_once("${") {
        expanded.push_str(before);
        if let Some(after) = variable.strip_prefix("workspaceFolder}") {
            expanded.push_str(&root.to_string_lossy());
            rest = after;
        } else {
            let end = variable.find('}').map_or(variable.len(), |i| i + 1);
            return Err(format!("${{{}", &variable[..end]));
        }
    }
    expanded.push_str(rest);
    Ok(expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_open_panel_accepts_read_results() {
        let mut panel = Panel {
            open: true,
            revision: 2,
            ..Default::default()
        };
        panel.complete(2, Err("current".into()));
        panel.complete(1, Err("old".into()));
        assert_eq!(panel.result.as_ref().unwrap().as_ref().unwrap_err(), "current");
        panel.open = false;
        panel.result = None;
        panel.complete(2, Err("late".into()));
        assert!(panel.result.is_none());
    }

    #[test]
    fn panel_refreshes_for_the_current_repository_and_runs_only_the_clicked_entry() {
        use crate::app::project::Project;
        use crate::app::settings::Settings;
        use crate::app::Jobs;
        use crate::platform::desk::Desk;
        use std::time::{Duration, Instant};

        let temp = tempfile::tempdir().unwrap();
        let first = temp.path().join("first");
        let second = temp.path().join("second");
        for directory in [&first, &second] {
            std::fs::create_dir_all(directory.join(".vscode")).unwrap();
        }
        std::fs::write(
            first.join(".vscode/launch.json"),
            r#"{"configurations":[{"name":"Old","type":"node-terminal","request":"launch","command":"echo old"}]}"#,
        )
        .unwrap();
        let path = second.join(".vscode/launch.json");
        std::fs::write(
            &path,
            r#"{"configurations":[{"name":"One","type":"node-terminal","request":"launch","command":"echo one"}]}"#,
        )
        .unwrap();
        let mut app = App::new(Settings::default());
        app.projects = vec![Project::new(1, first), Project::new(2, second.clone())];
        app.selected = Some(1);
        app.toggle_vscode_launch();
        let first_read = app.vscode_launch.revision;
        app.selected = Some(2);
        app.update_vscode_launch();
        app.run_vscode_configuration(first_read, 0);
        let settle = |app: &mut App| {
            let deadline = Instant::now() + Duration::from_secs(20);
            while app.jobs.busy() && Instant::now() < deadline {
                Jobs::run(app, |app| &mut app.jobs);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(!app.jobs.busy());
        };
        settle(&mut app);
        assert_eq!(app.vscode_launch.result.as_ref().unwrap().as_ref().unwrap()[0].name, "One");
        assert!(app.terminals.scripts_to_run.is_empty());

        std::fs::write(
            &path,
            r#"{"configurations":[{"name":"Two","type":"node-terminal","request":"launch","command":"echo two"}]}"#,
        )
        .unwrap();
        let second_read = app.vscode_launch.revision;
        app.refresh_vscode_launch();
        settle(&mut app);
        app.run_vscode_configuration(second_read, 0);
        assert!(!app.jobs.busy());
        assert!(app.terminals.scripts_to_run.is_empty());
        app.run_vscode_configuration(app.vscode_launch.revision, 0);
        settle(&mut app);
        app.start_scripts(&mut Desk::default());
        assert_eq!(app.terminals.sessions.len(), 1);
        let terminal = &app.terminals.sessions[0];
        assert_eq!((terminal.display_title(), terminal.directory.as_path()), ("Two", second.as_path()));

        app.settings.groups.push(temp.path().to_path_buf());
        app.selected_group = Some(temp.path().to_path_buf());
        app.update_vscode_launch();
        assert!(app.vscode_launch.project.is_none());
        assert!(app.vscode_launch.result.is_none());
        app.toggle_vscode_launch();
        assert!(!app.vscode_launch.open);
    }

    #[test]
    fn reads_jsonc_in_order_and_keeps_other_entries_when_one_is_invalid() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        assert!(read(root).is_err());
        std::fs::create_dir(root.join(".vscode")).unwrap();
        std::fs::write(root.join(".vscode/launch.json"), "{").unwrap();
        assert!(read(root).is_err());
        let text = r#"{
            // Terminal configurations
            "configurations": [
                {"name":"dev","type":"node-terminal","request":"launch","command":"echo https://example.test"},
                /* Unsupported entries keep their names. */
                {"name":"attach","type":"node","request":"attach"},
                {"name":"dev","type":"node-terminal","request":"launch","command":"echo other",},
                {"name":"with task","type":"node-terminal","request":"launch","command":"echo task","preLaunchTask":"build"},
            ],
        }"#;
        std::fs::write(root.join(".vscode/launch.json"), text).unwrap();
        let rows = read(root).unwrap();
        assert_eq!(
            rows.iter().map(|row| (row.name.as_str(), row.occurrence)).collect::<Vec<_>>(),
            [("dev", 1), ("attach", 1), ("dev", 2), ("with task", 1)]
        );
        assert_eq!(rows[0].command.as_ref().unwrap().line, "echo https://example.test");
        assert!(rows[1].command.is_err() && rows[2].command.is_ok() && rows[3].command.is_err());
        assert!(parse(r#"{"configurations":[]}"#, root, root).unwrap().is_empty());
        assert!(parse(r#"{"configurations":{}}"#, root, root).is_err());
    }

    #[test]
    fn resolves_and_validates_working_directories_and_command_variables() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("开发 project");
        let subdir = root.join("src tauri");
        std::fs::create_dir_all(&subdir).unwrap();
        std::fs::write(root.join("file"), "text").unwrap();
        let load = |cwd: Option<&str>| {
            let mut fields = vec![
                ("name".into(), Json::String("dev".into())),
                ("type".into(), Json::String("node-terminal".into())),
                ("request".into(), Json::String("launch".into())),
                ("command".into(), Json::String(r#"echo "${workspaceFolder}""#.into())),
            ];
            fields.extend(cwd.map(|path| ("cwd".into(), Json::String(path.into()))));
            command(&Json::Object(fields), &root, &root)
        };
        let from_root = load(None).unwrap();
        assert_eq!(from_root.directory, root);
        assert_eq!(from_root.line, format!("echo \"{}\"", root.display()));
        for cwd in ["src tauri", "${workspaceFolder}/src tauri", subdir.to_str().unwrap()] {
            assert_eq!(
                load(Some(cwd)).unwrap().directory.components().collect::<Vec<_>>(),
                subdir.components().collect::<Vec<_>>()
            );
        }
        for cwd in ["", "missing", "file", "${env:HOME}"] {
            assert!(load(Some(cwd)).is_err(), "{cwd}");
        }
        assert_eq!(expand("echo ${input:target}", &root).unwrap_err(), "${input:target}");
    }
}
