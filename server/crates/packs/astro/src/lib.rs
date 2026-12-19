//! First-party astrophotography domain pack.
//!
//! The astro pack is compiled into the v2.0 binary (ADR-002 Option A) but codes
//! against [`sidereal_plugin_abi`] — the same contract a third-party pack would
//! use — and never against `core` internals. That direction is enforced by
//! `server/scripts/check-arch.sh`.
//!
//! Its FITS Source brings a frame, one FITS image file, into the library. It
//! recognises a frame by its first header card alone and reads nothing
//! else. The plate-solve Operator and the Immich Sink are id-bearing stubs
//! with no behaviour yet; the Operator says so when run.

use sidereal_plugin_abi::{
    AssetContext, AssetProposal, Operator, OperatorError, Pack, Registry, Sink, Source, SourceError,
};

/// The id of the FITS Source.
pub const FITS_SOURCE: &str = "astro.fits";

/// The media type the FITS Source gives a frame.
const FITS_MEDIA_TYPE: &str = "image/fits";

/// The refusal the FITS Source gives for anything that is not a frame.
const NOT_FITS: &str = "only FITS files are supported";

/// How many leading bytes decide: the first card's keyword, `= ` and a
/// fixed-format logical value, which ends at byte 30.
const FIRST_CARD_VALUE_END: usize = 30;

/// The astrophotography domain pack.
pub struct AstroPack;

impl Pack for AstroPack {
    fn id(&self) -> &str {
        "astro"
    }

    fn register(&self, registry: &mut Registry) {
        registry.register_source(Box::new(FitsSource));
        registry.register_operator(Box::new(PlateSolveOperator));
        registry.register_sink(Box::new(ImmichSink));
    }
}

/// Brings a frame into the library. It accepts a candidate whose first
/// header card is `SIMPLE  = ` with the logical value `T`, and reads only
/// the first 30 bytes to decide.
struct FitsSource;
impl Source for FitsSource {
    fn id(&self) -> &str {
        FITS_SOURCE
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn formats(&self) -> &[&str] {
        &["FITS"]
    }

    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), SourceError> {
        let mut head = [0; FIRST_CARD_VALUE_END];
        let mut filled = 0;
        while filled < head.len() {
            let read = context
                .read_candidate(filled as u64, &mut head[filled..])
                .map_err(|_| SourceError::Failed("could not read the candidate".into()))?;
            if read == 0 {
                break;
            }
            filled += read;
        }
        if filled < head.len() || !says_simple_is_true(&head) {
            return Err(SourceError::Refused(NOT_FITS.into()));
        }
        context
            .propose_asset(AssetProposal::new("image", FITS_MEDIA_TYPE))
            .map_err(|_| SourceError::Failed("the proposal was refused".into()))
    }
}

/// Whether `head` is `SIMPLE  = ` followed by one `T` among 19 spaces. It
/// compares bytes and trims nothing, so a tab or a line break refuses.
fn says_simple_is_true(head: &[u8; FIRST_CARD_VALUE_END]) -> bool {
    let Some(value) = head.strip_prefix(b"SIMPLE  = ") else {
        return false;
    };
    value.iter().filter(|&&b| b == b'T').count() == 1
        && value.iter().all(|&b| b == b'T' || b == b' ')
}

/// Plate-solves frames against a catalog (M0 stub).
struct PlateSolveOperator;
impl Operator for PlateSolveOperator {
    fn id(&self) -> &str {
        "astro.plate-solve"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn writes(&self) -> &[&str] {
        &[]
    }

    fn accepts(&self) -> &[&str] {
        &[FITS_MEDIA_TYPE]
    }

    fn run(&self, _context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        Err(OperatorError::Unsupported)
    }
}

/// Exports processed frames to Immich (M0 stub).
struct ImmichSink;
impl Sink for ImmichSink {
    fn id(&self) -> &str {
        "astro.immich"
    }
}

/// The plugin-ABI version this pack was built against.
pub fn abi_version() -> u32 {
    sidereal_plugin_abi::ABI_VERSION
}
