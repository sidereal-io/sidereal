//! The sample frames match the recipes in `tests/fixtures/README.md`, and
//! the README names every file beside it.

use std::path::Path;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// One header card in the standard fixed format: the keyword in bytes 1 to
/// 8, `= ` in bytes 9 and 10, and the value right-aligned to byte 30.
fn card(keyword: &str, value: &str) -> String {
    format!("{keyword:<8}= {value:>20}{:50}", "")
}

/// `mono-16-8x8.fits`, built from its recipe.
fn mono_16_8x8() -> Vec<u8> {
    let mut header = [
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        card("NAXIS1", "8"),
        card("NAXIS2", "8"),
        format!("{:<80}", "END"),
    ]
    .concat()
    .into_bytes();
    header.resize(2880, b' ');
    let mut data: Vec<u8> = (0..8i16)
        .flat_map(|y| (0..8i16).map(move |x| 256 * (8 * y + x)))
        .flat_map(i16::to_be_bytes)
        .collect();
    data.resize(2880, 0);
    [header, data].concat()
}

/// The value of the header card `keyword`, trimmed.
fn header_value(frame: &[u8], keyword: &str) -> Option<String> {
    frame[..2880].chunks(80).find_map(|card| {
        let card = std::str::from_utf8(card).ok()?;
        (card[..8].trim_end() == keyword && &card[8..10] == "= ")
            .then(|| card[10..30].trim().to_owned())
    })
}

#[test]
fn the_sample_frame_matches_its_recipe() {
    let committed = std::fs::read(Path::new(FIXTURES).join("mono-16-8x8.fits")).unwrap();
    assert_eq!(committed.len(), 5760);
    assert!(
        committed == mono_16_8x8(),
        "the file differs from its recipe"
    );
    assert!(committed.starts_with(b"SIMPLE  = "));
    assert_eq!(committed[29], b'T');
    for (keyword, value) in [
        ("SIMPLE", "T"),
        ("BITPIX", "16"),
        ("NAXIS", "2"),
        ("NAXIS1", "8"),
        ("NAXIS2", "8"),
    ] {
        assert_eq!(
            header_value(&committed, keyword).as_deref(),
            Some(value),
            "{keyword}"
        );
    }
}

#[test]
fn the_readme_names_every_fixture() {
    let readme = std::fs::read_to_string(Path::new(FIXTURES).join("README.md")).unwrap();
    for entry in std::fs::read_dir(FIXTURES).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if name != "README.md" {
            assert!(
                readme.contains(&format!("`{name}`")),
                "README.md does not name {name}"
            );
        }
    }
}
