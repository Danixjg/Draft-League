//! Tests for the champion base (bundled Data Dragon 16.23.1 snapshot).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use champions::{Champions, SpriteRef};
use core_model::ChampionId;
use std::path::Path;

fn base() -> Champions {
    Champions::load_bundled().expect("bundled snapshot parses")
}

#[test]
fn bundled_snapshot_loads() {
    let c = base();
    assert_eq!(c.version(), "16.23.1");
    assert_eq!(c.all().count(), 173);
}

#[test]
fn lookup_by_id() {
    let c = base();
    let wukong = c.by_id(&ChampionId("MonkeyKing".into())).expect("Wukong");
    assert_eq!(wukong.name, "Wukong");
    assert!(c.by_id(&ChampionId("Wukong".into())).is_none());
}

#[test]
fn resolve_name_handles_grid_spellings() {
    let c = base();
    let cases = [
        ("Wukong", "MonkeyKing"),
        ("wukong", "MonkeyKing"),
        ("MonkeyKing", "MonkeyKing"),
        ("K'Sante", "KSante"),
        ("ksante", "KSante"),
        ("Kai'Sa", "Kaisa"),
        ("Nunu & Willump", "Nunu"),
        ("Nunu", "Nunu"),
        ("Renata Glasc", "Renata"),
        ("Renata", "Renata"),
        ("Dr. Mundo", "DrMundo"),
        ("Xin Zhao", "XinZhao"),
        ("Bel'Veth", "Belveth"),
        ("LeBlanc", "Leblanc"),
        ("  Lee Sin ", "LeeSin"),
    ];
    for (name, id) in cases {
        let found = c.resolve_name(name).map(|x| x.id.0.clone());
        assert_eq!(found.as_deref(), Some(id), "{name:?}");
    }
    assert!(c.resolve_name("Not A Champion").is_none());
    assert!(c.resolve_name("").is_none());
}

#[test]
fn champion_icons_point_into_sprite_sheets() {
    let c = base();
    for champ in c.all() {
        let SpriteRef { sheet, x, y, w, h } = &champ.icon;
        assert!(
            sheet.starts_with("champion") && sheet.ends_with(".png"),
            "{sheet}"
        );
        assert_eq!((*w, *h), (48, 48), "{}", champ.name);
        assert!(x + w <= 480 && y + h <= 480, "{} at {x},{y}", champ.name);
    }
}

#[test]
fn sprite_sheets_are_listed_per_patch() {
    let c = base();
    let sheets = c.sprite_sheets(Path::new("cache"));
    let names: Vec<_> = sheets.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.first(), Some(&"champion0.png"), "{names:?}");
    assert!(names.iter().all(|n| n.starts_with("champion")), "{names:?}");
    for (name, path) in &sheets {
        assert_eq!(
            path,
            &Path::new("cache")
                .join("ddragon")
                .join("16.23.1")
                .join("sprite")
                .join(name)
        );
    }
    assert_eq!(
        c.sprite_url("champion3.png"),
        "https://ddragon.leagueoflegends.com/cdn/16.23.1/img/sprite/champion3.png"
    );
}

#[test]
fn data_dir_defaults_to_the_sibling_clone_and_resolves_against_the_workspace() {
    use champions::stl_data_dir;
    let root = Path::new("ws").join("Breaking-League");
    assert_eq!(
        stl_data_dir(None, &root),
        root.join("..").join("stl-hackathon-2026-grid-starter")
    );
    assert_eq!(
        stl_data_dir(Some("../grid".as_ref()), &root),
        root.join("../grid")
    );
    assert_eq!(
        stl_data_dir(Some("".as_ref()), &root),
        stl_data_dir(None, &root)
    );
    let abs = std::env::temp_dir().join("grid");
    assert_eq!(stl_data_dir(Some(abs.as_os_str()), &root), abs);
}

/// Every LoL champion GRID has seen resolves. `STL_DATA_DIR=... cargo test -- --ignored`
#[test]
#[ignore = "needs STL_DATA_DIR"]
fn every_grid_champion_resolves() {
    let dir = champions::stl_data_dir(
        std::env::var_os("STL_DATA_DIR").as_deref(),
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    );
    let mut reader = csv::Reader::from_path(dir.join("meta").join("characters.csv"))
        .expect("characters.csv (clone the data repo or set STL_DATA_DIR)");
    let c = base();
    let mut seen = 0;
    let mut missing = Vec::new();
    for row in reader.deserialize::<std::collections::HashMap<String, String>>() {
        let row = row.expect("row");
        if row["title"] != "lol" {
            continue;
        }
        seen += 1;
        if c.resolve_name(&row["name"]).is_none() {
            missing.push(row["name"].clone());
        }
    }
    assert_eq!(seen, 155);
    assert!(missing.is_empty(), "unresolved: {missing:?}");
}

#[test]
fn png_size_reads_the_header() {
    let mut png = vec![
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
    ];
    png.extend_from_slice(&480u32.to_be_bytes());
    png.extend_from_slice(&144u32.to_be_bytes());
    assert_eq!(champions::png_size(&png), Some((480, 144)));
    assert_eq!(champions::png_size(b"not a png"), None);
}
