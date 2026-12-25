//! The file-size Operator, through the public contract only. The image
//! pack is not registered here: plugin-abi does not check what an Operator
//! writes, and the server's tests show core storing the value.

use sidereal_pack_astro::{AstroPack, FILE_SIZE, FILE_SIZE_FACET};
use sidereal_plugin_abi::{Candidate, ExecutionError, FacetProposal, FacetValue, Output, Registry};

/// A candidate of `size` bytes that refuses every read: the size is the fact.
struct Unread(u64);
impl Candidate for Unread {
    fn size(&self) -> u64 {
        self.0
    }
    fn read_at(&mut self, _: u64, _: &mut [u8]) -> std::io::Result<usize> {
        panic!("the file-size operator read the bytes")
    }
}

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register_pack(&AstroPack).unwrap();
    registry
}

fn run(media_type: &str) -> Result<Vec<FacetProposal>, ExecutionError> {
    registry()
        .execute_operator(
            FILE_SIZE,
            &mut Unread(5760),
            media_type,
            &mut Discard,
            &mut |_| {},
            &|| false,
        )
        .map(|run| run.proposals)
}

#[test]
fn file_size_operator_accepts_frames_and_writes_the_image_file_size() {
    assert_eq!(FILE_SIZE, "astro.measure-file-size");
    assert_eq!(FILE_SIZE_FACET, "image.file-size");
    let registry = registry();
    let entry = registry.operator(FILE_SIZE).unwrap();
    assert_eq!(entry.accepts(), ["image/fits"]);
    assert_eq!(entry.writes(), ["image.file-size"]);
    assert_eq!(entry.version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn file_size_the_astro_pack_declares_no_file_size_schema() {
    let registry = registry();
    assert!(registry.facet_schema("image.file-size").is_none());
    assert!(registry.facet_schema("astro.file-size").is_none());
}

#[test]
fn file_size_the_astro_pack_declares_the_nine_fits_schemas() {
    let registry = registry();
    for name in [
        "astro.fits.exposure-time",
        "astro.fits.sensor-temperature",
        "astro.fits.gain",
        "astro.fits.offset",
        "astro.fits.filter",
        "astro.fits.object",
        "astro.fits.frame-type",
        "astro.fits.camera",
        "astro.fits.capture-time",
    ] {
        let declared = registry.facet_schema(name).expect(name);
        assert_eq!(declared.owner, "astro", "{name}");
    }
    assert!(registry.facet_schema("image.file-size").is_none());
    assert!(registry.facet_schema("astro.file-size").is_none());
}

#[test]
fn file_size_of_the_sample_frame_is_its_byte_count() {
    let registry = registry();
    let run = registry
        .execute_operator(
            FILE_SIZE,
            &mut Unread(5760),
            "image/fits",
            &mut Discard,
            &mut |_| {},
            &|| false,
        )
        .unwrap();
    assert_eq!(
        run.proposals,
        [FacetProposal {
            name: "image.file-size".into(),
            value: FacetValue::Integer(5760)
        }]
    );
    assert_eq!(run.producer_id, "astro.measure-file-size");
    assert_eq!(run.producer_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(run.grants, ["image.file-size"]);
}

#[test]
fn file_size_does_not_run_over_an_image() {
    for media_type in ["image/png", "image/jpeg", "image/tiff"] {
        assert_eq!(run(media_type), Err(ExecutionError::NotAccepted));
    }
}

/// A host destination that drops every preview byte.
struct Discard;

impl Output for Discard {
    fn write(&mut self, _: &[u8]) -> std::io::Result<()> {
        Ok(())
    }
}
