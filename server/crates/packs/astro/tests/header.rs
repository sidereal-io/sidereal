//! The header Operator, through the public contract only. No facet schema
//! is registered here: plugin-abi does not check what an Operator writes,
//! and the server's tests show core storing the values.

use sidereal_pack_astro::{AstroPack, HEIGHT_FACET, READ_HEADER, WIDTH_FACET};
use sidereal_plugin_abi::{Candidate, ExecutionError, OperatorProposals, Output, Registry};

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register_pack(&AstroPack).unwrap();
    registry
}

/// Run the header Operator over `candidate`, recorded as `media_type`.
fn run(
    candidate: &mut dyn Candidate,
    media_type: &str,
) -> Result<OperatorProposals, ExecutionError> {
    registry().execute_operator(
        READ_HEADER,
        candidate,
        media_type,
        &mut Discard,
        &mut |_| {},
        &|| false,
    )
}

#[test]
fn header_operator_accepts_frames_and_writes_the_image_dimensions() {
    assert_eq!(READ_HEADER, "astro.read-header");
    assert_eq!(WIDTH_FACET, "image.width");
    assert_eq!(HEIGHT_FACET, "image.height");
    let registry = registry();
    let entry = registry.operator(READ_HEADER).unwrap();
    assert_eq!(entry.accepts(), ["image/fits"]);
    assert_eq!(entry.writes(), ["image.width", "image.height"]);
    assert_eq!(entry.version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn header_operator_registers_after_the_file_size_operator() {
    let registry = registry();
    let ids = registry.operator_ids();
    let position = |id| ids.iter().position(|&i| i == id).unwrap();
    assert!(position("astro.measure-file-size") < position("astro.read-header"));
}

#[test]
fn header_the_astro_pack_declares_no_dimension_schema() {
    let registry = registry();
    for name in ["image.width", "image.height", "astro.width", "astro.height"] {
        assert!(registry.facet_schema(name).is_none(), "{name}");
    }
}

#[test]
fn header_operator_does_not_run_over_an_image() {
    for media_type in ["image/png", "image/jpeg", "image/tiff"] {
        assert_eq!(
            run(&mut Bytes(Vec::new()), media_type).map(|run| run.proposals),
            Err(ExecutionError::NotAccepted),
            "{media_type}"
        );
    }
}

/// A stored file held in memory.
struct Bytes(Vec<u8>);
impl Candidate for Bytes {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let rest = self.0.get(offset as usize..).unwrap_or_default();
        let n = rest.len().min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        Ok(n)
    }
}

/// A host destination that drops every preview byte.
struct Discard;

impl Output for Discard {
    fn write(&mut self, _: &[u8]) -> std::io::Result<()> {
        Ok(())
    }
}
