//! The programs setup calls, and whether they are installed.

use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

/// npm is a batch file on Windows, which has to be named in full.
pub const NPM: &str = if cfg!(windows) { "npm.cmd" } else { "npm" };

/// Oldest Node.js the interface builds with.
pub const NODE_MIN: u32 = 20;

/// Run a command to its end, showing its output.
pub fn run(command: &mut Command) -> Result<(), String> {
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("`{}` failed ({status})", line(command))),
        Err(e) => Err(format!("could not run `{}`: {e}", line(command))),
    }
}

/// The command as typed in a terminal.
fn line(command: &Command) -> String {
    std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|a| a.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What `program --version` prints, or `None` when it can't be run.
fn version(program: &str) -> Option<String> {
    let out = Command::new(program).arg("--version").output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What is missing from this machine, one line each, with where to get it. The web
/// version doesn't need what the app's window does.
pub fn missing(web: bool) -> Vec<String> {
    let mut out = Vec::new();
    if version("git").is_none() {
        out.push("Git isn't installed: https://git-scm.com/downloads".into());
    }
    let node = version("node");
    out.extend(node_problem(node.as_deref()));
    if node.is_some() && version(NPM).is_none() {
        out.push("npm isn't installed. It comes with Node.js: https://nodejs.org/".into());
    }
    if cfg!(target_os = "linux") && !web && !has_webkit() {
        out.push(
            "WebKitGTK isn't installed. On Debian or Ubuntu: \
             sudo apt install libwebkit2gtk-4.1-dev librsvg2-dev"
                .into(),
        );
    }
    out
}

/// Whether the installed Rust can build for `target`.
pub fn rust_builds_for(target: &str) -> bool {
    let args = ["--print", "target-libdir", "--target", target];
    let Ok(out) = Command::new("rustc").args(args).output() else {
        return false;
    };
    let folder = String::from_utf8_lossy(&out.stdout);
    out.status.success() && Path::new(folder.trim()).is_dir()
}

/// Linux only: the library the window is drawn with, found the way the build finds it.
fn has_webkit() -> bool {
    Command::new("pkg-config")
        .args(["--exists", "webkit2gtk-4.1"])
        .status()
        .is_ok_and(|s| s.success())
}

/// What is wrong with the installed Node.js, from `node --version` (`None`: not found).
pub fn node_problem(version: Option<&str>) -> Option<String> {
    let Some(version) = version else {
        return Some("Node.js isn't installed: https://nodejs.org/ (the LTS version)".into());
    };
    let version = version.trim().trim_start_matches('v');
    let major = version
        .split('.')
        .next()
        .and_then(|n| n.parse::<u32>().ok());
    if major.is_some_and(|m| m >= NODE_MIN) {
        return None;
    }
    Some(format!(
        "Node.js {NODE_MIN} or newer is needed, this is {version}: https://nodejs.org/"
    ))
}

/// The interface's packages match `package-lock.json`: npm writes its own copy of the
/// lock file when it finishes installing.
pub fn packages_installed(ui: &Path) -> bool {
    let done = modified(&ui.join("node_modules").join(".package-lock.json"));
    let lock = modified(&ui.join("package-lock.json"));
    matches!((done, lock), (Some(done), Some(lock)) if done >= lock)
}

/// Left in `ui/dist` by [`mark_interface_built`]. Any other build of the interface
/// empties that folder, and the mark with it.
const BUILT: &str = ".built-by-setup";

/// The built interface is the release one, from the current sources. Building it again
/// would make cargo build the app again, and the app read every match again.
pub fn interface_built(ui: &Path) -> bool {
    let sources = std::fs::read_dir(ui)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| !["node_modules", "dist"].iter().any(|d| f.file_name() == *d))
        .filter_map(|f| newest(&f.path()))
        .max();
    let built = modified(&ui.join("dist").join(BUILT));
    matches!((built, sources), (Some(built), Some(sources)) if built >= sources)
}

/// Remember that `ui/dist` is up to date.
pub fn mark_interface_built(ui: &Path) -> Result<(), String> {
    let mark = ui.join("dist").join(BUILT);
    std::fs::write(&mark, "").map_err(|e| format!("{}: {e}", mark.display()))
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// When the file, or the newest file in the folder, last changed.
fn newest(path: &Path) -> Option<SystemTime> {
    if !path.is_dir() {
        return modified(path);
    }
    let files = std::fs::read_dir(path).ok()?.flatten();
    files.filter_map(|f| newest(&f.path())).max()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;
    use std::time::Duration;

    #[test]
    fn this_machine_has_every_tool() {
        // Finds git, node and npm the way setup does, on every system CI runs.
        assert_eq!(missing(false), Vec::<String>::new());
        assert_eq!(missing(true), Vec::<String>::new());
    }

    #[test]
    fn rust_builds_for_this_machine_and_not_for_a_made_up_one() {
        let here = concat!(env!("CARGO_MANIFEST_DIR"), "/no-such-target");
        assert!(!rust_builds_for(here));
        let version = Command::new("rustc").arg("-vV").output().unwrap();
        let version = String::from_utf8(version.stdout).unwrap();
        let host = version.lines().find_map(|l| l.strip_prefix("host: "));
        assert!(rust_builds_for(host.unwrap()));
    }

    #[test]
    fn an_old_or_missing_node_says_what_to_install() {
        assert_eq!(node_problem(Some("v20.0.0\n")), None);
        assert_eq!(node_problem(Some("v22.24.0")), None);
        let old = node_problem(Some("v18.19.1")).unwrap();
        assert!(
            old.contains("18.19.1") && old.contains("nodejs.org"),
            "{old}"
        );
        assert!(node_problem(None).unwrap().contains("nodejs.org"));
        assert!(
            node_problem(Some("what")).is_some(),
            "unreadable is not fine"
        );
    }

    #[test]
    fn a_failing_command_is_an_error_that_names_it() {
        assert_eq!(run(Command::new("git").arg("--version")), Ok(()));
        let e = run(Command::new("git").arg("no-such-command")).unwrap_err();
        assert!(e.contains("git no-such-command"), "{e}");
        let e = run(&mut Command::new("no-such-program-here")).unwrap_err();
        assert!(e.contains("no-such-program-here"), "{e}");
    }

    fn touch_later(file: &Path) {
        let later = SystemTime::now() + Duration::from_secs(60);
        let file = std::fs::File::options().write(true).open(file).unwrap();
        file.set_modified(later).unwrap();
    }

    #[test]
    fn the_interface_is_built_again_only_when_its_sources_change() {
        let ui = temp_dir("interface");
        for dir in ["src/lib", "node_modules/x", "dist"] {
            std::fs::create_dir_all(ui.join(dir)).unwrap();
        }
        for file in [
            "index.html",
            "src/lib/a.ts",
            "node_modules/x/x.js",
            "dist/index.html",
        ] {
            std::fs::write(ui.join(file), "x").unwrap();
        }
        assert!(!interface_built(&ui), "built by something else");
        mark_interface_built(&ui).unwrap();
        assert!(interface_built(&ui));

        touch_later(&ui.join("node_modules/x/x.js"));
        touch_later(&ui.join("dist/index.html"));
        assert!(interface_built(&ui), "neither is a source");
        touch_later(&ui.join("src/lib/a.ts"));
        assert!(!interface_built(&ui));
    }

    #[test]
    fn packages_are_installed_again_when_the_lock_file_is_newer() {
        let ui = temp_dir("packages");
        std::fs::write(ui.join("package-lock.json"), "{}").unwrap();
        assert!(!packages_installed(&ui), "never installed");

        let done = ui.join("node_modules").join(".package-lock.json");
        std::fs::create_dir_all(done.parent().unwrap()).unwrap();
        std::fs::write(&done, "{}").unwrap();
        assert!(packages_installed(&ui));

        touch_later(&ui.join("package-lock.json"));
        assert!(!packages_installed(&ui), "a pull changed the packages");
    }
}
