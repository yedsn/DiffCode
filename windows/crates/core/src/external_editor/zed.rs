//! An elevated Zed launcher cannot reliably hand a request to an ordinary desktop instance.
//! Ask Explorer to start it as the desktop user, including when DiffCode was started as admin.

use std::path::{Path, PathBuf};
use windows::core::{Interface, Result as WinResult, BSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch, IServiceProvider, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellWindows, IsUserAnAdmin, ShellWindows, SID_STopLevelBrowser,
    SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH,
};

fn is_zed(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("zed.exe"))
}

pub(super) fn is_cli(path: &Path) -> bool {
    is_zed(path) && path.parent().and_then(Path::file_name).is_some_and(|name| name.eq_ignore_ascii_case("bin"))
}

/// Zed's CLI matches an open worktree by its root in classic mode and opens unmatched
/// directories in their own windows. The GUI executable forwards only the default behavior.
pub(super) fn project_command(mut words: Vec<String>) -> Result<Vec<String>, String> {
    let Some(program) = words.first() else { return Ok(words) };
    if !is_zed(Path::new(program)) && !program.eq_ignore_ascii_case("zed") {
        return Ok(words);
    }
    let Some(path) = super::locate(program).filter(|path| is_zed(path)) else { return Ok(words) };
    if !is_cli(&path) {
        let cli = path.with_file_name("bin").join("zed.exe");
        if !cli.is_file() {
            return Err(super::l(
                &format!("Opening a project in its own window requires the Zed CLI at {}.", cli.display()),
                &format!("按项目打开窗口需要 Zed 命令行程序，找不到 {}。", cli.display()),
            ));
        }
        words[0] = cli.to_string_lossy().into_owned();
    }
    let mut options = true;
    words.retain(|word| {
        options &= word != "--";
        !options || !matches!(word.as_str(), "-n" | "--new" | "-a" | "--add" | "-e" | "--existing" | "-r" | "--reuse" | "--classic")
    });
    words.insert(1, "--classic".into());
    Ok(words)
}

pub(super) fn needs_desktop_launch(path: &Path) -> bool {
    is_zed(path) && unsafe { IsUserAnAdmin().as_bool() }
}

pub(super) fn launch(program: PathBuf, args: Vec<String>, dir: PathBuf, failed: impl FnOnce(String) + Send + 'static) -> Result<(), String> {
    std::thread::Builder::new()
        .name("diffcode-editor".into())
        .spawn(move || {
            // The worker owns its COM apartment. Release all Explorer interfaces before closing it.
            let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok().and_then(|()| {
                let result = open_from_desktop(&program, &args, &dir);
                unsafe { CoUninitialize() };
                result
            });
            if let Err(error) = result {
                failed(format!("{}: {error}", program.display()));
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn open_from_desktop(program: &Path, args: &[String], dir: &Path) -> WinResult<()> {
    let parameters = args.iter().map(|arg| quoted(arg)).collect::<Vec<_>>().join(" ");
    unsafe {
        // Use the actual desktop's dispatch object. Creating Shell.Application here would inherit our elevation.
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let empty = VARIANT::default();
        let mut hwnd = 0;
        let desktop = windows.FindWindowSW(&empty, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = desktop.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let background: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
        let shell: IShellDispatch2 = background.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
        shell.ShellExecute(
            &BSTR::from(program.to_string_lossy().as_ref()),
            &VARIANT::from(parameters.as_str()),
            &VARIANT::from(dir.to_string_lossy().as_ref()),
            &VARIANT::from("open"),
            &VARIANT::from(if is_cli(program) { 0i32 } else { 1i32 }),
        )
    }
}

// The template parser removed double quotes and Windows paths cannot contain them. Backslashes
// immediately before the closing quote must be doubled, including for a drive root like D:\.
fn quoted(arg: &str) -> String {
    let trailing = &arg[arg.trim_end_matches('\\').len()..];
    format!(r#""{arg}{trailing}""#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_use_zeds_classic_window_matching() {
        let dir = tempfile::tempdir().unwrap();
        let gui = dir.path().join("Zed.exe");
        let cli = dir.path().join("bin/zed.exe");
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        std::fs::write(&gui, "").unwrap();
        std::fs::write(&cli, "").unwrap();
        let folder = r"D:\My Project";
        for (program, args) in [(&gui, ""), (&cli, "-n"), (&cli, "--existing"), (&gui, "--add"), (&cli, "--reuse"), (&gui, "--classic")] {
            let template = format!(r#""{}" {args} --wait "{{file}}:{{line}}:{{column}}""#, program.display());
            let words = super::super::folder_arguments(&template, folder).unwrap();
            let command = project_command(words).unwrap();
            assert_eq!(Path::new(&command[0]), cli);
            assert_eq!(&command[1..], ["--classic", "--wait", folder]);
        }
        let other = vec!["code.cmd".to_string(), folder.to_string()];
        assert_eq!(project_command(other.clone()).unwrap(), other);
        assert_eq!(quoted(r"D:\My Project\"), r#""D:\My Project\\""#);
    }
}
