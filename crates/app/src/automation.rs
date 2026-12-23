//! Lets the end-to-end tests drive the window on Windows. Debug builds only: a
//! released app never opens a debugging port because its environment says so.
//!
//! msedgedriver starts the app and names a debugging port and a data folder in
//! environment variables meant for WebView2. WebView2 no longer reads them in an app
//! run as administrator, as on GitHub's machines, or not over arguments the app sets,
//! as Tauri does. The driver then waits for a port that never opens. So the window
//! gets both from here.

use std::ffi::OsString;
use std::path::PathBuf;

/// The arguments wry sets when an app sets none.
const WRY_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
                        --autoplay-policy=no-user-gesture-required";

/// What a driver asked of the window it wants to steer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Driver {
    pub browser_args: String,
    pub data_dir: Option<PathBuf>,
}

/// The driver that started this app, from its environment; `None` in normal use.
pub fn driver(env: impl Fn(&str) -> Option<OsString>) -> Option<Driver> {
    if env("TAURI_WEBVIEW_AUTOMATION")? != "true" {
        return None;
    }
    let asked = env("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")?;
    Some(Driver {
        browser_args: format!("{WRY_ARGS} {}", asked.to_string_lossy()),
        data_dir: env("WEBVIEW2_USER_DATA_FOLDER").map(PathBuf::from),
    })
}

/// [`driver`] for this process, where it applies.
pub fn current() -> Option<Driver> {
    if cfg!(all(windows, debug_assertions)) {
        driver(|name| std::env::var_os(name))
    } else {
        None
    }
}

impl Driver {
    /// Keep Tauri from opening the configured windows by itself.
    pub fn hold_windows(config: &mut tauri::Config) {
        for window in &mut config.app.windows {
            window.create = false;
        }
    }

    /// Open them with the driver's settings.
    pub fn open_windows(&self, app: &tauri::App) -> tauri::Result<()> {
        for window in &app.config().app.windows {
            let mut builder = tauri::WebviewWindowBuilder::from_config(app, window)?
                .additional_browser_args(&self.browser_args);
            if let Some(dir) = &self.data_dir {
                builder = builder.data_directory(dir.clone());
            }
            builder.build()?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// An environment with these variables.
    fn env<'a>(vars: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        |name| {
            let (_, value) = vars.iter().find(|(n, _)| *n == name)?;
            Some(OsString::from(value))
        }
    }

    const PORT: (&str, &str) = (
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        "--remote-debugging-port=0",
    );

    #[test]
    fn a_driver_gets_its_port_and_folder_next_to_tauris_own_arguments() {
        let vars = [
            ("TAURI_WEBVIEW_AUTOMATION", "true"),
            PORT,
            ("WEBVIEW2_USER_DATA_FOLDER", "C:\\Temp\\scoped"),
        ];
        let d = driver(env(&vars)).unwrap();
        // Setting any argument replaces the ones wry sets by itself.
        assert!(d.browser_args.contains("msWebOOUI"), "{d:?}");
        assert!(d.browser_args.contains("--autoplay-policy="), "{d:?}");
        assert!(d.browser_args.ends_with(" --remote-debugging-port=0"));
        assert_eq!(d.data_dir, Some(PathBuf::from("C:\\Temp\\scoped")));
    }

    #[test]
    fn without_a_driver_the_variables_change_nothing() {
        assert_eq!(driver(env(&[])), None);
        assert_eq!(driver(env(&[PORT])), None, "not started by tauri-driver");
        let off = [("TAURI_WEBVIEW_AUTOMATION", "false"), PORT];
        assert_eq!(driver(env(&off)), None);
        let no_port = [("TAURI_WEBVIEW_AUTOMATION", "true")];
        assert_eq!(driver(env(&no_port)), None);
    }
}
