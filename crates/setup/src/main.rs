//! `cargo setup`: from a clean clone to the running app. See [`setup`].

use setup::args::{parse, ArgError, Options, USAGE};
use setup::data::{self, Data, DATA_LICENSE, DATA_REPO};
use setup::models;
use setup::tools::{self, run, NPM};
use setup::website;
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
            eprintln!("Then run the same command again. It skips what is already done.");
            ExitCode::FAILURE
        }
    }
}

fn setup(options: Options) -> Result<(), String> {
    let start = Instant::now();
    let root = root();
    let env = |name| std::env::var_os(name).filter(|v| !v.is_empty());

    step(1, "Tools");
    let missing = tools::missing(options.web);
    if !missing.is_empty() {
        return Err(missing.join("\n  "));
    }

    step(2, "Match data");
    let data = get_data(env("STL_DATA_DIR").as_deref(), &root)?;

    step(3, "Draft model");
    let cache = env("BL_CACHE_DIR").map_or_else(|| root.join(".cache"), PathBuf::from);
    if models::trained(&cache) && !options.retrain {
        println!("Already trained.");
    } else {
        train(&data, &cache)?;
    }

    if options.web {
        step(4, "Web version");
        let site = root.join(website::FOLDER);
        build_website(&root, &data, &cache, &site)?;
        println!("\nReady in {}: {}", minutes(start), site.display());
        println!("{}", website::BEFORE_PUBLISHING);
        return if options.launch {
            println!("\nOpening it from this computer. Stop with Ctrl+C.");
            run(npm(&root).args(["run", "--silent", "preview:web"]))
        } else {
            Ok(())
        };
    }

    step(4, "App (the first build takes a few minutes)");
    build_app(&root)?;

    println!("\nReady in {}.", minutes(start));
    if !options.launch {
        println!("Start the app with `cargo setup`.");
        return Ok(());
    }
    println!(
        "Starting the app. The first time, it reads every match: teams appear within half a minute."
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

/// npm, for the interface.
fn npm(root: &Path) -> Command {
    let mut command = Command::new(NPM);
    command.current_dir(root.join("ui"));
    command
}

fn install_packages(root: &Path) -> Result<(), String> {
    if tools::packages_installed(&root.join("ui")) {
        return Ok(());
    }
    run(npm(root).args(["ci", "--no-audit", "--no-fund", "--loglevel=error"]))
}

fn cargo(root: &Path) -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(root);
    command
}

/// The page, the program it runs, and the data that shows, in the folder `site`.
fn build_website(root: &Path, data: &Path, cache: &Path, site: &Path) -> Result<(), String> {
    const TARGET: &str = "wasm32-unknown-unknown";
    if !tools::rust_builds_for(TARGET) {
        run(Command::new("rustup").args(["target", "add", TARGET]))?;
    }
    install_packages(root)?;
    run(npm(root).args(["run", "--silent", "build:web"]))?;
    run(cargo(root).args(["build", "--release", "-p", "web", "--target", TARGET]))?;
    let target = root.join("target").join(TARGET);
    let program = target.join("release").join("web.wasm");
    println!("Reading every match…");
    website::add_program_and_data(site, &program, data, cache)
}

/// The interface first: the app has it built in.
fn build_app(root: &Path) -> Result<(), String> {
    let ui = root.join("ui");
    install_packages(root)?;
    if !tools::interface_built(&ui) {
        let args = ["run", "--silent", "build", "--", "--logLevel", "warn"];
        run(npm(root).args(args))?;
        tools::mark_interface_built(&ui)?;
    }
    run(&mut app(root, "build"))
}

/// `cargo build` or `cargo run` of the app as released, with the interface built in.
fn app(root: &Path, verb: &str) -> Command {
    let mut command = cargo(root);
    command
        .args([verb, "--release", "-p", "app"])
        .args(["--bin", "breaking-league"])
        .args(["--features", "tauri/custom-protocol"]);
    command
}

fn train(data: &Path, cache: &Path) -> Result<(), String> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    println!("Reading every match, then training on them…");
    let start = Instant::now();
    models::train(data, cache, threads, &|done, of| {
        if done % 100 == 0 || done == of {
            println!("  {done} of {of} ({})", minutes(start));
        }
    })?;
    println!(
        "Trained in {}. Settings in the app shows how good it is.",
        minutes(start)
    );
    Ok(())
}
