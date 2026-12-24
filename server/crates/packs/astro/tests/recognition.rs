//! The FITS Source recognises a frame by its first header card alone,
//! through the public contract. It never sees a file name or a client type.

use sidereal_pack_astro::{AstroPack, FITS_SOURCE};
use sidereal_plugin_abi::{
    Accepted, AssetProposal, Candidate, ExecutionError, Provenance, Registry,
};

const SAMPLE_FRAME: &[u8] = include_bytes!("fixtures/mono-16-8x8.fits");

/// Candidate bytes held in memory. It remembers the furthest byte any read
/// asked for.
struct Bytes {
    bytes: Vec<u8>,
    furthest: u64,
}
impl Candidate for Bytes {
    fn size(&self) -> u64 {
        self.bytes.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        self.furthest = self.furthest.max(offset + buf.len() as u64);
        let start = (offset as usize).min(self.bytes.len());
        let n = buf.len().min(self.bytes.len() - start);
        buf[..n].copy_from_slice(&self.bytes[start..start + n]);
        Ok(n)
    }
}

/// A candidate that hands back at most one byte per read.
struct Trickle(Vec<u8>);
impl Candidate for Trickle {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        match (self.0.get(offset as usize), buf.first_mut()) {
            (Some(&byte), Some(slot)) => {
                *slot = byte;
                Ok(1)
            }
            _ => Ok(0),
        }
    }
}

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register_pack(&AstroPack).unwrap();
    registry
}

fn run(candidate: &mut dyn Candidate) -> Result<Accepted, ExecutionError> {
    registry().execute_source(FITS_SOURCE, candidate, &mut |_| {}, &|| false)
}

fn recognise(bytes: &[u8]) -> Result<AssetProposal, ExecutionError> {
    run(&mut Bytes {
        bytes: bytes.to_vec(),
        furthest: 0,
    })
    .map(|accepted| accepted.proposal)
}

fn frame() -> AssetProposal {
    AssetProposal::new("image", "image/fits")
}

fn refused() -> ExecutionError {
    ExecutionError::Refused("only FITS files are supported".into())
}

/// An 80-byte card that starts with `start` and is padded with spaces.
fn card(start: &[u8]) -> Vec<u8> {
    let mut card = start.to_vec();
    card.resize(80, b' ');
    card
}

#[test]
fn the_sample_frame_is_a_frame_from_astro_fits() {
    let accepted = run(&mut Bytes {
        bytes: SAMPLE_FRAME.to_vec(),
        furthest: 0,
    })
    .unwrap();
    assert_eq!(accepted.proposal, frame());
    assert_eq!(accepted.provenance.source_id, "astro.fits");
    assert_eq!(
        accepted.provenance,
        Provenance {
            source_id: "astro.fits".into(),
            source_version: env!("CARGO_PKG_VERSION").into(),
        }
    );
}

#[test]
fn a_value_padded_differently_is_a_frame() {
    assert_eq!(recognise(&card(b"SIMPLE  = T")), Ok(frame()));
}

#[test]
fn a_file_that_says_it_does_not_conform_is_refused() {
    let mut bytes = SAMPLE_FRAME.to_vec();
    bytes[29] = b'F';
    assert_eq!(recognise(&bytes), Err(refused()));
}

#[test]
fn a_file_too_short_to_hold_the_value_is_refused() {
    assert_eq!(recognise(b"SIMPLE  = T"), Err(refused()));
    let mut short = b"SIMPLE  = ".to_vec();
    short.extend_from_slice(&[b' '; 18]);
    short.push(b'T');
    assert_eq!(short.len(), 29);
    assert_eq!(recognise(&short), Err(refused()));
}

#[test]
fn a_character_other_than_a_space_beside_the_value_is_refused() {
    for other in *b"\t\n" {
        let mut bytes = card(b"SIMPLE  = ");
        bytes[10] = other;
        bytes[29] = b'T';
        assert_eq!(bytes.len(), 80);
        assert_eq!(recognise(&bytes), Err(refused()), "{other:?}");
    }
}

#[test]
fn other_bytes_are_refused() {
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0";
    let blank = b"SIMPLE  =           ";
    assert_eq!(blank.len(), 20);
    for bytes in [&png[..], b"", blank, b"SIMPLE = T"] {
        assert_eq!(recognise(bytes), Err(refused()), "{bytes:?}");
    }
}

#[test]
fn only_the_first_card_decides() {
    let mut bytes = vec![0; 5760];
    bytes[..30].copy_from_slice(&SAMPLE_FRAME[..30]);
    assert_eq!(recognise(&bytes), Ok(frame()));
}

#[test]
fn the_source_reads_no_further_than_byte_30() {
    for bytes in [SAMPLE_FRAME.to_vec(), b"GIF89a".repeat(100)] {
        let mut candidate = Bytes { bytes, furthest: 0 };
        let _ = run(&mut candidate);
        assert!(candidate.furthest <= 30, "read to {}", candidate.furthest);
    }
}

#[test]
fn the_source_keeps_reading_until_it_has_30_bytes() {
    let accepted = run(&mut Trickle(SAMPLE_FRAME.to_vec())).unwrap();
    assert_eq!(accepted.proposal, frame());
}

#[test]
fn a_value_without_exactly_one_t_is_refused() {
    for start in [&b"SIMPLE  = "[..], b"SIMPLE  = TT", b"SIMPLE  = T T"] {
        let bytes = card(start);
        assert_eq!(recognise(&bytes), Err(refused()), "{start:?}");
    }
}

/// A candidate whose every read fails.
struct Unreadable;
impl Candidate for Unreadable {
    fn size(&self) -> u64 {
        80
    }
    fn read_at(&mut self, _offset: u64, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("disk error"))
    }
}

#[test]
fn a_candidate_that_cannot_be_read_fails_rather_than_being_refused() {
    assert!(matches!(
        run(&mut Unreadable),
        Err(ExecutionError::Failed(_))
    ));
}
