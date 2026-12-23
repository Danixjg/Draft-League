//! `cargo setup`: from a clean clone to the running app. See [`setup`].

use champions::Champions;
use grid_adapter::GridSource;
use setup::args::{parse, ArgError, Options, USAGE};
use setup::data::{self, Data, DATA_LICENSE, DATA_REPO};
use setup::models::{self, Model};
use setup::tools::{self, run, NPM};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

fn main() -> ExitCode {
    let options = match parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(ArgError::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(ArgError::Unknown(arg)) => {
            eprintln!("unknown option {arg}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match setup(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("\nStopped: {e}");
            eprintln!("Then run `cargo setup` again. It skips what is already done.");
            ExitCode::FAILURE
        }
    }
}

fn setup(options: Options) -> Result<(), String> {
    let start = Instant::now();
    let root = root();
    let env = |name| std::env::var_os(name).filter(|v| !v.is_empty());

    step(1, "Tools");
    let missing = tools::missing();
    if !missing.is_empty() {
        return Err(missing.join("\n  "));
    }

    step(2, "Match data");
    let data = get_data(env("STL_DATA_DIR").as_deref(), &root)?;

    step(3, "App (the first build takes a few minutes)");
    build_app(&root)?;

    step(4, "Models");
    let cache = env("BL_CACHE_DIR").map_or_else(|| root.join(".cache"), PathBuf::from);
    let wanted = if options.retrain {
        Model::ALL.to_vec()
    } else {
        models::missing(&cache)
    };
    if wanted.is_empty() {
        println!("Already trained.");
    } else {
        train(&wanted, &data, &cache)?;
    }

    println!("\nReady in {}.", minutes(start));
    if !options.launch {
        println!("Start the app with `cargo setup`.");
        return Ok(());
    }
    println!(
        "Starting the app. The first time, it reads every match: teams appear within a minute."
    );
    run(&mut app(&root, "run"))
}

/// This repository, as compiled: also right when setup is run from a subfolder.
fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.ancestors().nth(2).unwrap_or(here).to_path_buf()
}

fn step(n: u8, what: &str) {
    println!("\n[{n}/4] {what}");
}

fn minutes(since: Instant) -> String {
    let s = since.elapsed().as_secs();
    format!("{} min {:02} s", s / 60, s % 60)
}

fn get_data(env: Option<&OsStr>, root: &Path) -> Result<PathBuf, String> {
    let dir = data::location(env, root);
    let mut found = data::look(&dir);
    if env.is_none() && !matches!(found, Data::Ready { .. }) {
        println!("Downloading about 700 MB to {}", dir.display());
        println!("It is © GRID and Riot Games and licensed for the hackathon only:");
        println!("{DATA_LICENSE}");
        data::download(DATA_REPO, &dir)?;
        found = data::look(&dir);
    }
    let problem = match found {
        Data::Ready { matches } => {
            println!("{matches} matches in {}", dir.display());
            return Ok(dir);
        }
        Data::Absent => "there is nothing in it".into(),
        Data::Incomplete(why) => why,
    };
    Err(match env {
        Some(_) => format!(
            "STL_DATA_DIR is {}, but {problem}. Correct it, or unset it to download the data",
            dir.display()
        ),
        None => format!(
            "the match data in {} isn't usable: {problem}. Delete that folder to download it again",
            dir.display()
        ),
    })
}

/// The interface first: the app has it built in.
fn build_app(root: &Path) -> Result<(), String> {
    let ui = root.join("ui");
    if !tools::packages_installed(&ui) {
        let args = ["ci", "--no-audit", "--no-fund", "--loglevel=error"];
        run(Command::new(NPM).args(args).current_dir(&ui))?;
    }
    if !tools::interface_built(&ui) {
        let args = ["run", "--silent", "build", "--", "--logLevel", "warn"];
        run(Command::new(NPM).args(args).current_dir(&ui))?;
        tools::mark_interface_built(&ui)?;
    }
    run(&mut app(root, "build"))
}

/// `cargo build` or `cargo run` of the app as released, with the interface built in.
fn app(root: &Path, verb: &str) -> Command {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .args([verb, "--release", "-p", "app"])
        .args(["--bin", "breaking-league"])
        .args(["--features", "tauri/custom-protocol"])
        .current_dir(root);
    command
}

fn train(wanted: &[Model], data: &Path, cache: &Path) -> Result<(), String> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let names: Vec<&str> = wanted.iter().map(|m| m.name()).collect();
    println!("Reading every match…");
    let start = Instant::now();
    let source = GridSource::new(data).map_err(|e| e.to_string())?;
    let games = source
        .load_all(threads, &|done, of| {
            if done % 100 == 0 || done == of {
                println!("  {done} of {of} ({})", minutes(start));
            }
        })
        .map_err(|e| e.to_string())?;
    println!("Training {}…", names.join(", "));
    let start = Instant::now();
    let champions = Champions::load_bundled().map_err(|e| e.to_string())?;
    models::train(wanted, &games, &champions, cache, threads)?;
    println!(
        "Trained in {}. Settings in the app shows how good they are.",
        minutes(start)
    );
    Ok(())
}
