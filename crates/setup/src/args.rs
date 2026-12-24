//! Command-line options.

pub const USAGE: &str = "\
Get everything ready and start the app. Steps that are already done are skipped.
With --web, make the web version instead and open it in the browser.

USAGE: cargo setup [OPTIONS]

OPTIONS:
  --web         Make the web version in target/web
  --no-launch   Get everything ready, but don't start or open anything
  --retrain     Train the draft model again, even if it is there
  -h, --help    Show this help

STL_DATA_DIR   Use the match data in this folder instead of downloading it
BL_CACHE_DIR   Keep the model in this folder instead of .cache";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub launch: bool,
    pub retrain: bool,
    pub web: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgError {
    Help,
    Unknown(String),
}

/// The options after the program name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Options, ArgError> {
    let mut options = Options {
        launch: true,
        retrain: false,
        web: false,
    };
    for arg in args {
        match arg.as_str() {
            "--no-launch" => options.launch = false,
            "--retrain" => options.retrain = true,
            "--web" => options.web = true,
            "-h" | "--help" => return Err(ArgError::Help),
            _ => return Err(ArgError::Unknown(arg)),
        }
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Options, ArgError> {
        parse(args.iter().map(ToString::to_string))
    }

    #[test]
    fn by_default_it_trains_what_is_missing_and_starts_the_app() {
        let want = Options {
            launch: true,
            retrain: false,
            web: false,
        };
        assert_eq!(parsed(&[]), Ok(want));
    }

    #[test]
    fn options_can_be_given_in_any_order() {
        let want = Options {
            launch: false,
            retrain: true,
            web: true,
        };
        assert_eq!(parsed(&["--retrain", "--web", "--no-launch"]), Ok(want));
        assert_eq!(parsed(&["--no-launch", "--retrain", "--web"]), Ok(want));
    }

    #[test]
    fn help_and_typos_stop_before_anything_is_downloaded() {
        assert_eq!(parsed(&["--no-launch", "--help"]), Err(ArgError::Help));
        assert_eq!(parsed(&["-h"]), Err(ArgError::Help));
        let typo = Err(ArgError::Unknown("--retrian".into()));
        assert_eq!(parsed(&["--retrian"]), typo);
    }
}
