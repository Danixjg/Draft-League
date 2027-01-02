//! Makes the data file of the web version when its container starts (see
//! [`setup::container`]): `site-data <folder>`.

use setup::container::prepare;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let folder = |name| std::env::var_os(name).map(PathBuf::from);
    let (Some(data), Some(cache), Some(site)) = (
        folder("STL_DATA_DIR"),
        folder("BL_CACHE_DIR"),
        std::env::args_os().nth(1).map(PathBuf::from),
    ) else {
        eprintln!("USAGE: site-data <folder>, with STL_DATA_DIR and BL_CACHE_DIR set");
        return ExitCode::from(2);
    };
    let made = std::fs::create_dir_all(&site)
        .map_err(|e| format!("{}: {e}", site.display()))
        .and_then(|()| prepare(&data, &cache, &site));
    match made {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("\nStopped: {e}.");
            ExitCode::FAILURE
        }
    }
}
