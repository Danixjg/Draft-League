//! Writes a data file with two invented games, to try the compiled program without the
//! licensed matches: `cargo run -p web --example sample -- target/web-sample.data`, then
//! `npm --prefix ui run test:web`.

use champions::Champions;
use core_model::Side;
use draft_engine::DraftModel;
use views::match_data::MatchData;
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
    let site = SiteData {
        model: DraftModel::train(&games, &Champions::load_bundled()?).to_bytes()?,
        metrics: Vec::new(),
        matches: MatchData {
            games,
            ..MatchData::default()
        },
    };
    std::fs::write(path, site.to_bytes()?)?;
    Ok(())
}
