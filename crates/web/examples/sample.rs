//! Writes a data file with two invented games, to try the compiled program without the
//! licensed matches: `cargo run -p web --example sample -- target/web-sample.data`, then
//! `npm --prefix ui run test:web`.

use champions::Champions;
use core_model::Side;
use draft_engine::DraftModel;
use views::testing::game;
use web::SiteData;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("where to?")?;
    let games = vec![
        game(
            1,
            "Invented",
            "2026-01-10",
            "Cloud9",
            "Blue Team",
            Side::Blue,
        ),
        game(2, "Invented", "2026-01-11", "Red Team", "Cloud9", Side::Red),
    ];
    let records: Vec<_> = games.iter().map(|g| g.record.clone()).collect();
    let site = SiteData {
        model: DraftModel::train(&records, &Champions::load_bundled()?).to_bytes()?,
        metrics: Vec::new(),
        games,
    };
    std::fs::write(path, site.to_bytes()?)?;
    Ok(())
}
