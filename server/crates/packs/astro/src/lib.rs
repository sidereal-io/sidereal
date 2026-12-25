//! First-party astrophotography domain pack.
//!
//! The astro pack is compiled into the v2.0 binary (ADR-002 Option A) but codes
//! against [`sidereal_plugin_abi`] — the same contract a third-party pack would
//! use — and never against `core` internals. That direction is enforced by
//! `server/scripts/check-arch.sh`.
//!
//! Its FITS Source brings a frame, one FITS image file, into the library. It
//! recognises a frame by its first header card alone and reads nothing
//! else. Its file-size Operator records a frame's size in bytes under the
//! image pack's facet `image.file-size`: one facet per fact (ADR-008), and
//! the pack that adds a format adds its Operators (ADR-019). Its header
//! Operator reads a frame's primary header and records its width and
//! height under the image pack's `image.width` and `image.height`, and its
//! exposure facts under the four decimal facets this pack declares.
//!
//! The plate-solve Operator and the Immich Sink are id-bearing stubs with no
//! behaviour yet; the Operator says so when run.

mod header;

use sidereal_plugin_abi::{
    AssetContext, AssetProposal, FacetSchema, FacetScope, FacetType, FacetValue, Operator,
    OperatorError, Pack, Registry, Sink, Source, SourceError,
};

/// The id of the FITS Source.
pub const FITS_SOURCE: &str = "astro.fits";

/// The media type the FITS Source gives a frame.
const FITS_MEDIA_TYPE: &str = "image/fits";

/// The id of the file-size Operator.
pub const FILE_SIZE: &str = "astro.measure-file-size";

/// The facet the file-size Operator writes. The image pack declares it;
/// this pack cannot import that pack's name, so the server checks that the
/// two names agree.
pub const FILE_SIZE_FACET: &str = "image.file-size";

/// The id of the header Operator.
pub const READ_HEADER: &str = "astro.read-header";

/// The facet the header Operator writes a frame's width to. The image pack
/// declares it; the server checks that the two names agree.
pub const WIDTH_FACET: &str = "image.width";

/// The facet the header Operator writes a frame's height to. The image pack
/// declares it; the server checks that the two names agree.
pub const HEIGHT_FACET: &str = "image.height";

/// The facet that holds a frame's exposure time, in seconds.
pub const EXPOSURE_TIME_FACET: &str = "astro.fits.exposure-time";

/// The facet that holds the sensor temperature a frame's header reports, in
/// degrees Celsius.
pub const SENSOR_TEMPERATURE_FACET: &str = "astro.fits.sensor-temperature";

/// The facet that holds a frame's gain, as its header writes it.
pub const GAIN_FACET: &str = "astro.fits.gain";

/// The facet that holds a frame's offset, as its header writes it.
pub const OFFSET_FACET: &str = "astro.fits.offset";

/// The text facet that holds a frame's filter, as its `FILTER` card writes
/// it.
pub const FILTER_FACET: &str = "astro.fits.filter";

/// The text facet that holds what a frame shows, as its `OBJECT` card
/// writes it.
pub const OBJECT_FACET: &str = "astro.fits.object";

/// The text facet that holds a frame's type, such as `Light Frame`, as its
/// `IMAGETYP` card writes it.
pub const FRAME_TYPE_FACET: &str = "astro.fits.frame-type";

/// The text facet that holds the camera that took a frame, as its
/// `INSTRUME` card writes it.
pub const CAMERA_FACET: &str = "astro.fits.camera";

/// The timestamp facet that holds when a frame's exposure started, from its
/// `DATE-OBS` card, read as UTC.
pub const CAPTURE_TIME_FACET: &str = "astro.fits.capture-time";

/// The exposure facets this pack declares, as name, label and unit.
const EXPOSURE_FACETS: [(&str, &str, &str); 4] = [
    (EXPOSURE_TIME_FACET, "Exposure time", "seconds"),
    (SENSOR_TEMPERATURE_FACET, "Sensor temperature", "°C"),
    (GAIN_FACET, "Gain", ""),
    (OFFSET_FACET, "Offset", ""),
];

/// The text capture facets this pack declares, as name, label and the
/// keyword it reads.
const CAPTURE_TEXT_FACETS: [(&str, &str, &str); 4] = [
    (FILTER_FACET, "Filter", "FILTER"),
    (OBJECT_FACET, "Object", "OBJECT"),
    (FRAME_TYPE_FACET, "Frame type", "IMAGETYP"),
    (CAMERA_FACET, "Camera", "INSTRUME"),
];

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
        registry.register_operator(Box::new(MeasureFileSize));
        let exposure =
            EXPOSURE_FACETS.map(|(name, label, unit)| (name, label, FacetType::Decimal, unit));
        let capture = CAPTURE_TEXT_FACETS
            .map(|(name, label, _)| (name, label, FacetType::Text, ""))
            .into_iter()
            .chain([(CAPTURE_TIME_FACET, "Capture time", FacetType::Timestamp, "")]);
        for (name, label, value_type, unit) in exposure.into_iter().chain(capture) {
            registry.declare_facet(FacetSchema {
                name: name.into(),
                label: label.into(),
                value_type,
                unit: unit.into(),
                version: 1,
                scope: FacetScope::AssetVersion,
            });
        }
        registry.register_operator(Box::new(ReadHeader));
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

/// Records a frame's size in bytes. It reads no bytes: the size is the
/// fact, and the host has checked that the stored object has that size.
struct MeasureFileSize;
impl Operator for MeasureFileSize {
    fn id(&self) -> &str {
        FILE_SIZE
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn writes(&self) -> &[&str] {
        &[FILE_SIZE_FACET]
    }

    fn accepts(&self) -> &[&str] {
        &[FITS_MEDIA_TYPE]
    }

    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        let size = i64::try_from(context.candidate_size())
            .map_err(|_| OperatorError::Failed("the version is too large to count".into()))?;
        context
            .propose_facet(FILE_SIZE_FACET, FacetValue::Integer(size))
            .map_err(|_| OperatorError::Failed("the proposal was refused".into()))
    }
}

/// The keywords [`ReadHeader`] reads: the three axis keywords, the
/// keywords of each exposure fact, then those of each capture fact.
const HEADER_KEYWORDS: [&str; 13] = [
    "NAXIS", "NAXIS1", "NAXIS2", "EXPTIME", "EXPOSURE", "CCD-TEMP", "GAIN", "OFFSET", "FILTER",
    "OBJECT", "IMAGETYP", "INSTRUME", "DATE-OBS",
];

/// Each exposure fact, with its keywords in the order they are tried.
const EXPOSURE_KEYWORDS: [(&str, &[&str]); 4] = [
    (EXPOSURE_TIME_FACET, &["EXPTIME", "EXPOSURE"]),
    (SENSOR_TEMPERATURE_FACET, &["CCD-TEMP"]),
    (GAIN_FACET, &["GAIN"]),
    (OFFSET_FACET, &["OFFSET"]),
];

/// Records a frame's width and height from `NAXIS1` and `NAXIS2` in its
/// primary header, and its exposure and capture facts from the same
/// reading. It reads
/// the header to its `END` card and no further, so it never reads pixel
/// data. Any header it cannot get both axis lengths from fails the run with
/// one reason, and a failed run proposes nothing; a failed read fails it as
/// a storage problem. An exposure or capture fact with no usable value gets
/// no value, and the run still succeeds.
struct ReadHeader;
impl Operator for ReadHeader {
    fn id(&self) -> &str {
        READ_HEADER
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn writes(&self) -> &[&str] {
        &[
            WIDTH_FACET,
            HEIGHT_FACET,
            EXPOSURE_TIME_FACET,
            SENSOR_TEMPERATURE_FACET,
            GAIN_FACET,
            OFFSET_FACET,
            FILTER_FACET,
            OBJECT_FACET,
            FRAME_TYPE_FACET,
            CAMERA_FACET,
            CAPTURE_TIME_FACET,
        ]
    }

    fn accepts(&self) -> &[&str] {
        &[FITS_MEDIA_TYPE]
    }

    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        let unreadable = || OperatorError::Failed("the FITS header could not be read".into());
        let values =
            header::read_values(context, &HEADER_KEYWORDS).map_err(|error| match error {
                header::HeaderError::Storage => {
                    OperatorError::Failed("the stored file could not be read".into())
                }
                header::HeaderError::Unreadable => unreadable(),
            })?;
        let [axes, width, height] = [0, 1, 2].map(|i| {
            values[i]
                .as_ref()
                .and_then(Option::as_deref)
                .and_then(header::whole_number)
        });
        let (Some(axes), Some(width), Some(height)) = (axes, width, height) else {
            return Err(unreadable());
        };
        if axes < 2 || width < 1 || height < 1 {
            return Err(unreadable());
        }
        let mut proposals = vec![
            (WIDTH_FACET, FacetValue::Integer(width)),
            (HEIGHT_FACET, FacetValue::Integer(height)),
        ];
        for (name, keywords) in EXPOSURE_KEYWORDS {
            // The first keyword with a card decides, even when its value
            // cannot be used.
            let Some(card) = keywords.iter().find_map(|&keyword| {
                let i = HEADER_KEYWORDS.iter().position(|&k| k == keyword)?;
                values[i].as_ref()
            }) else {
                continue;
            };
            let value = card.as_deref().and_then(header::decimal);
            let usable = |&x: &f64| name != EXPOSURE_TIME_FACET || x >= 0.0;
            if let Some(value) = value.filter(usable) {
                proposals.push((name, FacetValue::Decimal(value)));
            }
        }
        let raw = |keyword: &str| {
            let i = HEADER_KEYWORDS.iter().position(|&k| k == keyword)?;
            values[i].as_ref()?.as_deref()
        };
        for (name, _, keyword) in CAPTURE_TEXT_FACETS {
            if let Some(text) = raw(keyword).and_then(header::string) {
                proposals.push((name, FacetValue::Text(text)));
            }
        }
        if let Some(time) = raw("DATE-OBS").and_then(header::date_obs) {
            proposals.push((CAPTURE_TIME_FACET, FacetValue::Timestamp(time)));
        }
        for (name, value) in proposals {
            context
                .propose_facet(name, value)
                .map_err(|_| OperatorError::Failed("the proposal was refused".into()))?;
        }
        Ok(())
    }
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
