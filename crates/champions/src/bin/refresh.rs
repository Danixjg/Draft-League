//! Update the bundled champion list to the latest patch, then rebuild the app.
//!
//! ```text
//! cargo run -p champions --features refresh --bin refresh
//! ```

use champions::Champions;
use std::error::Error;
use std::path::Path;

const DDRAGON: &str = "https://ddragon.leagueoflegends.com";

fn get(url: &str) -> Result<String, ureq::Error> {
    ureq::get(url).call()?.body_mut().read_to_string()
}

fn main() -> Result<(), Box<dyn Error>> {
    let versions: Vec<String> =
        serde_json::from_str(&get(&format!("{DDRAGON}/api/versions.json"))?)?;
    let latest = versions.first().ok_or("versions.json is empty")?;
    let json = get(&format!("{DDRAGON}/cdn/{latest}/data/en_US/champion.json"))?;
    let champions = Champions::from_json(&json)?;
    std::fs::write(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("data/champion.json"),
        json,
    )?;
    println!(
        "{} champions of {latest}: rebuild the app to bundle them",
        champions.all().count()
    );
    Ok(())
}
