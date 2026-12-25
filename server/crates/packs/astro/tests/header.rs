//! The header Operator, through the public contract only. The image pack is
//! not registered here: plugin-abi does not check what an Operator writes,
//! and the server's tests show core storing the values.

use sidereal_pack_astro::{
    AstroPack, CAMERA_FACET, CAPTURE_TIME_FACET, EXPOSURE_TIME_FACET, FILTER_FACET,
    FRAME_TYPE_FACET, GAIN_FACET, HEIGHT_FACET, OBJECT_FACET, OFFSET_FACET, READ_HEADER,
    SENSOR_TEMPERATURE_FACET, WIDTH_FACET,
};
use sidereal_plugin_abi::{
    Candidate, ExecutionError, FacetScope, FacetType, FacetValue, OperatorProposals, Output,
    Registry, Timestamp,
};

/// What `astro.read-header` writes, in order.
const WRITES: [&str; 11] = [
    "image.width",
    "image.height",
    "astro.fits.exposure-time",
    "astro.fits.sensor-temperature",
    "astro.fits.gain",
    "astro.fits.offset",
    "astro.fits.filter",
    "astro.fits.object",
    "astro.fits.frame-type",
    "astro.fits.camera",
    "astro.fits.capture-time",
];

const SAMPLE_FRAME: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/mono-16-8x8.fits"
);

fn sample_frame() -> Vec<u8> {
    std::fs::read(SAMPLE_FRAME).unwrap()
}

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
fn header_operator_accepts_frames_and_writes_the_dimensions_and_exposure_facts() {
    assert_eq!(READ_HEADER, "astro.read-header");
    assert_eq!(WIDTH_FACET, "image.width");
    assert_eq!(HEIGHT_FACET, "image.height");
    assert_eq!(EXPOSURE_TIME_FACET, "astro.fits.exposure-time");
    assert_eq!(SENSOR_TEMPERATURE_FACET, "astro.fits.sensor-temperature");
    assert_eq!(GAIN_FACET, "astro.fits.gain");
    assert_eq!(OFFSET_FACET, "astro.fits.offset");
    assert_eq!(FILTER_FACET, "astro.fits.filter");
    assert_eq!(OBJECT_FACET, "astro.fits.object");
    assert_eq!(FRAME_TYPE_FACET, "astro.fits.frame-type");
    assert_eq!(CAMERA_FACET, "astro.fits.camera");
    assert_eq!(CAPTURE_TIME_FACET, "astro.fits.capture-time");
    let registry = registry();
    let entry = registry.operator(READ_HEADER).unwrap();
    assert_eq!(entry.accepts(), ["image/fits"]);
    assert_eq!(entry.writes(), WRITES);
    assert_eq!(entry.version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn header_the_astro_pack_declares_the_exposure_schemas() {
    let registry = registry();
    for (name, label, unit) in [
        ("astro.fits.exposure-time", "Exposure time", "seconds"),
        ("astro.fits.sensor-temperature", "Sensor temperature", "°C"),
        ("astro.fits.gain", "Gain", ""),
        ("astro.fits.offset", "Offset", ""),
    ] {
        let declared = registry.facet_schema(name).expect(name);
        assert_eq!(declared.owner, "astro", "{name}");
        let schema = &declared.schema;
        assert_eq!(schema.name, name);
        assert_eq!(schema.label, label, "{name}");
        assert_eq!(schema.value_type, FacetType::Decimal, "{name}");
        assert_eq!(schema.unit, unit, "{name}");
        assert_eq!(schema.version, 1, "{name}");
        assert_eq!(schema.scope, FacetScope::AssetVersion, "{name}");
    }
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

#[test]
fn header_of_the_sample_frame_gives_8_by_8() {
    let run = run(&mut Bytes(sample_frame()), "image/fits").unwrap();
    assert_eq!(dimensions(&run), (8, 8));
    assert_eq!(run.producer_id, "astro.read-header");
    assert_eq!(run.producer_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(run.grants, WRITES);
}

#[test]
fn header_of_a_frame_wider_than_it_is_tall() {
    let frame = frame(&[("NAXIS", "2"), ("NAXIS1", "6000"), ("NAXIS2", "4000")]);
    assert_eq!(dimensions_of(frame), (6000, 4000));
}

#[test]
fn header_of_a_colour_cube_gives_its_first_two_axes() {
    let frame = frame(&[
        ("NAXIS", "3"),
        ("NAXIS1", "4144"),
        ("NAXIS2", "2822"),
        ("NAXIS3", "3"),
    ]);
    assert_eq!(dimensions_of(frame), (4144, 2822));
}

#[test]
fn header_value_in_free_format_with_a_comment() {
    let frame = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        line("NAXIS1  = 6000 / length of data axis 1"),
        card("NAXIS2", "4000"),
    ]);
    assert_eq!(dimensions_of(frame), (6000, 4000));
}

#[test]
fn header_skips_other_cards_between_the_axis_cards() {
    let frame = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        card("NAXIS1", "6000"),
        line("DATE-OBS= '2026-12-19T22:00:00'"),
        line("COMMENT   NAXIS2  =                    1"),
        card("NAXIS2", "4000"),
    ]);
    let run = run(&mut Bytes(frame), "image/fits").unwrap();
    let mut proposals: Vec<_> = run
        .proposals
        .iter()
        .map(|p| (p.name.as_str(), p.value.clone()))
        .collect();
    proposals.sort_by_key(|(name, _)| *name);
    assert_eq!(
        proposals,
        [
            (
                "astro.fits.capture-time",
                FacetValue::Timestamp(Timestamp::from_utc(2026, 12, 19, 22, 0, 0, 0).unwrap()),
            ),
            ("image.height", FacetValue::Integer(4000)),
            ("image.width", FacetValue::Integer(6000)),
        ]
    );
}

#[test]
fn header_of_two_blocks_is_read_to_its_end_card() {
    let frame = two_block_frame();
    assert_eq!(frame.len(), 3 * 2880);
    let run = run(&mut FailFrom(frame, 5760), "image/fits").unwrap();
    assert_eq!(dimensions(&run), (6000, 4000));
}

#[test]
fn header_of_a_stored_file_that_answers_one_byte_per_read() {
    let run = run(&mut OneByte(sample_frame()), "image/fits").unwrap();
    assert_eq!(dimensions(&run), (8, 8));
}

#[test]
fn header_with_one_axis_cannot_be_read() {
    assert_unreadable(frame(&[("NAXIS", "1"), ("NAXIS1", "4096")]));
}

#[test]
fn header_with_no_image_in_the_primary_header_cannot_be_read() {
    assert_unreadable(frame(&[("NAXIS", "0")]));
}

#[test]
fn header_missing_an_axis_length_cannot_be_read() {
    assert_unreadable(frame(&[("NAXIS", "2"), ("NAXIS1", "8")]));
}

#[test]
fn header_with_an_axis_length_of_zero_cannot_be_read() {
    assert_unreadable(frame(&[("NAXIS", "2"), ("NAXIS1", "0"), ("NAXIS2", "8")]));
    assert_unreadable(frame(&[("NAXIS", "2"), ("NAXIS1", "8"), ("NAXIS2", "0")]));
}

#[test]
fn header_with_no_end_card_cannot_be_read() {
    let mut version = sample_frame();
    let end = 5 * 80;
    assert_eq!(&version[end..end + 3], b"END");
    version.truncate(end);
    version.resize(2880, b' ');
    assert_unreadable(version);
}

#[test]
fn header_that_ends_early_cannot_be_read() {
    let version = format!("SIMPLE  = {:19}T", "").into_bytes();
    assert_eq!(version.len(), 30);
    assert_unreadable(version);
}

#[test]
fn header_axis_values_that_are_not_whole_numbers_cannot_be_read() {
    for value in [
        "8.0",
        "'8'",
        "-8",
        "8 8",
        "9007199254740992",
        "99999999999999999999",
        "\t8",
        "8\t",
        "",
        "+",
        "++6000",
        "+ 6000",
    ] {
        assert_eq!(
            run(&mut Bytes(axes_with_width(value)), "image/fits").map(|run| run.proposals),
            Err(ExecutionError::Failed(
                "the FITS header could not be read".into()
            )),
            "{value}"
        );
    }
}

#[test]
fn header_axis_value_may_hold_the_largest_count() {
    assert_eq!(
        dimensions_of(axes_with_width("9007199254740991")),
        (9_007_199_254_740_991, 8)
    );
}

#[test]
fn header_axis_value_with_a_plus_sign() {
    assert_eq!(dimensions_of(axes_with_width("+6000")), (6000, 8));
}

#[test]
fn header_keyword_on_two_cards_takes_the_first() {
    let frame = frame(&[
        ("NAXIS", "2"),
        ("NAXIS1", "6000"),
        ("NAXIS2", "4000"),
        ("NAXIS1", "10"),
    ]);
    assert_eq!(dimensions_of(frame), (6000, 4000));
}

#[test]
fn header_axis_card_without_its_value_indicator_cannot_be_read() {
    let frame = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        line("NAXIS1  =66000"),
        card("NAXIS2", "4000"),
    ]);
    assert_unreadable(frame);
}

#[test]
fn header_keyword_whose_first_card_has_no_value_cannot_be_read() {
    let frame = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        line("NAXIS1    6000"),
        card("NAXIS1", "6000"),
        card("NAXIS2", "4000"),
    ]);
    assert_unreadable(frame);
}

#[test]
fn header_cards_after_the_end_card_do_not_count() {
    let frame = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        card("NAXIS1", "6000"),
        line("END"),
        card("NAXIS2", "4000"),
    ]);
    assert_unreadable(frame);
}

#[test]
fn header_operator_reads_no_pixel_data() {
    let run = run(&mut FailFrom(sample_frame(), 2880), "image/fits").unwrap();
    assert_eq!(dimensions(&run), (8, 8));
}

#[test]
fn header_run_fails_when_the_stored_file_cannot_be_read() {
    assert_eq!(
        run(&mut FailFrom(sample_frame(), 0), "image/fits").map(|run| run.proposals),
        Err(ExecutionError::Failed(
            "the stored file could not be read".into()
        ))
    );
}

#[test]
fn header_run_fails_when_a_read_in_the_second_block_fails() {
    assert_eq!(
        run(&mut FailFrom(two_block_frame(), 2880), "image/fits").map(|run| run.proposals),
        Err(ExecutionError::Failed(
            "the stored file could not be read".into()
        ))
    );
}

#[test]
fn header_run_cancelled_by_its_host_stops_reading() {
    let cancelled = std::rc::Rc::new(std::cell::Cell::new(false));
    let mut candidate = CancelsAfterOneRead {
        bytes: two_block_frame(),
        reads: 0,
        cancelled: cancelled.clone(),
    };
    let outcome = registry().execute_operator(
        READ_HEADER,
        &mut candidate,
        "image/fits",
        &mut Discard,
        &mut |_| {},
        &|| cancelled.get(),
    );
    assert_eq!(
        outcome.map(|run| run.proposals),
        Err(ExecutionError::Cancelled)
    );
    assert_eq!(candidate.reads, 1);
}

#[test]
fn header_of_a_frame_with_all_four_exposure_facts() {
    let run = run(&mut Bytes(light_frame(&[])), "image/fits").unwrap();
    let proposals: Vec<_> = run
        .proposals
        .iter()
        .map(|p| (p.name.as_str(), p.value.clone()))
        .collect();
    assert_eq!(
        proposals,
        [
            ("image.width", FacetValue::Integer(8)),
            ("image.height", FacetValue::Integer(8)),
            ("astro.fits.exposure-time", FacetValue::Decimal(300.0)),
            (
                "astro.fits.sensor-temperature",
                FacetValue::Decimal(-9.899999618530273)
            ),
            ("astro.fits.gain", FacetValue::Decimal(100.0)),
            ("astro.fits.offset", FacetValue::Decimal(50.0)),
        ]
    );
}

#[test]
fn header_of_the_sample_frame_gives_no_exposure_fact() {
    let run = run(&mut Bytes(sample_frame()), "image/fits").unwrap();
    assert_eq!(exposure_facts(&run), []);
}

#[test]
fn header_exposure_time_from_the_second_keyword() {
    let frame = axes_and(&[("EXPOSURE", "60")]);
    assert_eq!(
        exposure_facts_of(frame),
        [("astro.fits.exposure-time", 60.0)]
    );
}

#[test]
fn header_exposure_time_from_the_first_keyword_on_a_later_card() {
    let frame = axes_and(&[("EXPOSURE", "60"), ("EXPTIME", "120")]);
    assert_eq!(
        exposure_facts_of(frame),
        [("astro.fits.exposure-time", 120.0)]
    );
}

#[test]
fn header_first_exposure_keyword_with_an_unusable_value_decides() {
    let frame = axes_and(&[("EXPTIME", "'abc'"), ("EXPOSURE", "60")]);
    assert_eq!(exposure_facts_of(frame), []);
}

#[test]
fn header_first_exposure_keyword_without_its_value_marker_decides() {
    let frame = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        card("NAXIS1", "8"),
        card("NAXIS2", "8"),
        line("EXPTIME  120"),
        card("EXPOSURE", "60"),
    ]);
    assert_eq!(exposure_facts_of(frame), []);
}

#[test]
fn header_cooler_target_is_not_the_sensor_temperature() {
    let frame = axes_and(&[("SET-TEMP", "-10.0")]);
    assert_eq!(exposure_facts_of(frame), []);
}

#[test]
fn header_exposure_keyword_on_two_cards_takes_the_first() {
    let frame = axes_and(&[("GAIN", "100"), ("GAIN", "200")]);
    assert_eq!(exposure_facts_of(frame), [("astro.fits.gain", 100.0)]);
}

#[test]
fn header_that_cannot_be_read_gives_no_exposure_fact() {
    assert_unreadable(frame(&[
        ("NAXIS", "1"),
        ("NAXIS1", "4096"),
        ("EXPTIME", "300.0"),
    ]));
}

#[test]
fn header_exposure_values_in_the_forms_frames_use() {
    for (value, expected) in [
        ("300", 300.0),
        ("300.", 300.0),
        (".5", 0.5),
        ("+0.5", 0.5),
        ("1.5E+01", 15.0),
        ("1.5D+01", 15.0),
        ("1.5e1", 15.0),
        ("1.5d1", 15.0),
        ("0", 0.0),
    ] {
        assert_eq!(
            exposure_facts_of(axes_and(&[("EXPTIME", value)])),
            [("astro.fits.exposure-time", expected)],
            "{value}"
        );
    }
}

#[test]
fn header_exposure_value_with_a_comment() {
    let frame = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        card("NAXIS1", "8"),
        card("NAXIS2", "8"),
        line("CCD-TEMP= -10.0 / sensor temperature in C"),
    ]);
    assert_eq!(
        exposure_facts_of(frame),
        [("astro.fits.sensor-temperature", -10.0)]
    );
}

#[test]
fn header_exposure_values_that_are_not_numbers_give_no_value() {
    for value in [
        "'100'", "abc", "T", "1.2.3", "1E", "- 5", "1 0", "1E999", "inf", "NaN", "infinity", "",
        ".", "+", "E5", "1.5E+", "\t5",
    ] {
        assert_eq!(
            exposure_facts_of(axes_and(&[("GAIN", value)])),
            [],
            "{value}"
        );
    }
}

#[test]
fn header_exposure_card_without_its_value_marker_gives_no_value() {
    let frame = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        card("NAXIS1", "8"),
        card("NAXIS2", "8"),
        line("OFFSET  50"),
    ]);
    assert_eq!(exposure_facts_of(frame), []);
}

#[test]
fn header_negative_exposure_time_gives_no_value() {
    let frame = axes_and(&[("EXPTIME", "-1.0"), ("CCD-TEMP", "-1.0")]);
    assert_eq!(
        exposure_facts_of(frame),
        [("astro.fits.sensor-temperature", -1.0)]
    );
}

#[test]
fn header_negative_zero_is_proposed_as_zero() {
    let facts = exposure_facts_of(axes_and(&[("EXPTIME", "-0.0"), ("CCD-TEMP", "-0")]));
    assert_eq!(
        facts
            .iter()
            .map(|&(name, value)| (name, value.to_bits()))
            .collect::<Vec<_>>(),
        [
            ("astro.fits.exposure-time", 0.0_f64.to_bits()),
            ("astro.fits.sensor-temperature", 0.0_f64.to_bits()),
        ]
    );
}

#[test]
fn header_the_astro_pack_declares_the_capture_schemas() {
    let registry = registry();
    for (name, label, value_type) in [
        ("astro.fits.filter", "Filter", FacetType::Text),
        ("astro.fits.object", "Object", FacetType::Text),
        ("astro.fits.frame-type", "Frame type", FacetType::Text),
        ("astro.fits.camera", "Camera", FacetType::Text),
        (
            "astro.fits.capture-time",
            "Capture time",
            FacetType::Timestamp,
        ),
    ] {
        let declared = registry.facet_schema(name).expect(name);
        assert_eq!(declared.owner, "astro", "{name}");
        let schema = &declared.schema;
        assert_eq!(schema.name, name);
        assert_eq!(schema.label, label, "{name}");
        assert_eq!(schema.value_type, value_type, "{name}");
        assert_eq!(schema.unit, "", "{name}");
        assert_eq!(schema.version, 1, "{name}");
        assert_eq!(schema.scope, FacetScope::AssetVersion, "{name}");
    }
}

/// An 8 by 8 frame whose header holds these 80-byte cards after its axes.
fn axes_and_lines(lines: Vec<String>) -> Vec<u8> {
    let mut cards = vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        card("NAXIS1", "8"),
        card("NAXIS2", "8"),
    ];
    cards.extend(lines);
    frame_of_cards(cards)
}

/// One card with `= ` in bytes 9 and 10 and `value` from byte 11, padded
/// with spaces to 80 bytes.
fn value_card(keyword: &str, value: &str) -> String {
    line(&format!("{keyword:<8}= {value}"))
}

/// An 8 by 8 frame whose header holds these `keyword = value` cards after
/// its axes.
fn axes_and_values(cards: &[(&str, &str)]) -> Vec<u8> {
    axes_and_lines(cards.iter().map(|&(k, v)| value_card(k, v)).collect())
}

/// The capture facts proposed by running `astro.read-header` over `frame`,
/// sorted by facet name, after checking that width and height are both 8.
fn capture_facts_of(frame: Vec<u8>) -> Vec<(String, FacetValue)> {
    let run = run(&mut Bytes(frame), "image/fits").unwrap();
    let mut dims = Vec::new();
    let mut rest = Vec::new();
    for p in &run.proposals {
        if p.name == "image.width" || p.name == "image.height" {
            dims.push((p.name.as_str(), p.value.clone()));
        } else {
            rest.push((p.name.clone(), p.value.clone()));
        }
    }
    dims.sort_by_key(|(name, _)| *name);
    assert_eq!(
        dims,
        [
            ("image.height", FacetValue::Integer(8)),
            ("image.width", FacetValue::Integer(8)),
        ]
    );
    rest.sort_by(|a, b| a.0.cmp(&b.0));
    rest
}

#[test]
fn header_of_a_frame_with_all_five_capture_facts() {
    let frame = axes_and_values(&[
        ("FILTER", "'Ha      '"),
        ("OBJECT", "'M 31'"),
        ("IMAGETYP", "'Light Frame'"),
        ("INSTRUME", "'ZWO ASI2600MM Pro'"),
        ("DATE-OBS", "'2026-12-19T21:04:33.12'"),
    ]);
    let run = run(&mut Bytes(frame), "image/fits").unwrap();
    assert_eq!(run.producer_id, "astro.read-header");
    assert_eq!(run.producer_version, env!("CARGO_PKG_VERSION"));
    let mut proposals: Vec<_> = run
        .proposals
        .iter()
        .map(|p| (p.name.as_str(), p.value.clone()))
        .collect();
    proposals.sort_by_key(|(name, _)| *name);
    assert_eq!(
        proposals,
        [
            (
                "astro.fits.camera",
                FacetValue::Text("ZWO ASI2600MM Pro".into()),
            ),
            (
                "astro.fits.capture-time",
                FacetValue::Timestamp(Timestamp::from_utc(2026, 12, 19, 21, 4, 33, 120).unwrap()),
            ),
            ("astro.fits.filter", FacetValue::Text("Ha".into())),
            (
                "astro.fits.frame-type",
                FacetValue::Text("Light Frame".into()),
            ),
            ("astro.fits.object", FacetValue::Text("M 31".into())),
            ("image.height", FacetValue::Integer(8)),
            ("image.width", FacetValue::Integer(8)),
        ]
    );
}

#[test]
fn header_that_cannot_be_read_gives_no_capture_fact() {
    assert_eq!(
        capture_facts_of(axes_and_values(&[("FILTER", "'Ha'")])),
        [("astro.fits.filter".into(), FacetValue::Text("Ha".into()))]
    );
    let unreadable = frame_of_cards(vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "1"),
        card("NAXIS1", "4096"),
        value_card("FILTER", "'Ha'"),
    ]);
    assert_unreadable(unreadable);
}

#[test]
fn header_capture_spellings_are_kept() {
    for (raw, expected) in [
        ("'LIGHT'", "LIGHT"),
        ("'Light Frame'", "Light Frame"),
        ("'light'", "light"),
    ] {
        assert_eq!(
            capture_facts_of(axes_and_values(&[("IMAGETYP", raw)])),
            [(
                "astro.fits.frame-type".into(),
                FacetValue::Text(expected.into()),
            )],
            "{raw}"
        );
    }
}

#[test]
fn header_capture_keyword_on_two_cards_takes_the_first() {
    let two_valid = axes_and_values(&[("FILTER", "'Ha'"), ("FILTER", "'OIII'")]);
    assert_eq!(
        capture_facts_of(two_valid),
        [("astro.fits.filter".into(), FacetValue::Text("Ha".into()))]
    );

    let first_unusable =
        axes_and_values(&[("FILTER", "42"), ("FILTER", "'OIII'"), ("OBJECT", "'M 31'")]);
    assert_eq!(
        capture_facts_of(first_unusable),
        [("astro.fits.object".into(), FacetValue::Text("M 31".into()))]
    );
}

#[test]
fn header_text_values_in_the_forms_frames_use() {
    for (raw, expected) in [
        ("'Ha'", "Ha"),
        ("'Ha      '", "Ha"),
        ("' Ha'", "Ha"),
        ("   'Ha'", "Ha"),
        ("'L/R'", "L/R"),
        ("'O''Brien'", "O'Brien"),
        ("'Ha' / filter used", "Ha"),
    ] {
        assert_eq!(
            capture_facts_of(axes_and_values(&[("FILTER", raw)])),
            [(
                "astro.fits.filter".into(),
                FacetValue::Text(expected.into()),
            )],
            "{raw}"
        );
    }
}

#[test]
fn header_text_value_keeps_spaces_inside() {
    assert_eq!(
        capture_facts_of(axes_and_values(&[("OBJECT", "'  NGC  7000  '")])),
        [(
            "astro.fits.object".into(),
            FacetValue::Text("NGC  7000".into()),
        )]
    );
}

#[test]
fn header_text_values_that_are_not_usable_strings_give_no_value() {
    for raw in ["Ha", "''", "'    '", "'Ha", "'Ha' x", "T", "42", ""] {
        let frame = axes_and_values(&[("FILTER", raw), ("OBJECT", "'M 31'")]);
        assert_eq!(
            capture_facts_of(frame),
            [("astro.fits.object".into(), FacetValue::Text("M 31".into()))],
            "{raw}"
        );
    }
}

#[test]
fn header_text_with_a_byte_outside_printable_ascii_gives_no_value() {
    for bad_byte in [0xE9_u8, 0x09, 0x7F] {
        let mut header = [
            card("SIMPLE", "T"),
            card("BITPIX", "16"),
            card("NAXIS", "2"),
            card("NAXIS1", "8"),
            card("NAXIS2", "8"),
            value_card("FILTER", "'Ha'"),
        ]
        .concat()
        .into_bytes();
        let mut object_card = b"OBJECT  = 'M".to_vec();
        object_card.push(bad_byte);
        object_card.extend_from_slice(b"31'");
        object_card.resize(80, b' ');
        header.extend_from_slice(&object_card);
        header.extend_from_slice(line("END").as_bytes());
        header.resize(2880, b' ');
        header.resize(5760, 0);
        assert_eq!(
            capture_facts_of(header),
            [("astro.fits.filter".into(), FacetValue::Text("Ha".into()))],
            "0x{bad_byte:02X}"
        );
    }
}

#[test]
fn header_text_card_without_its_value_marker_gives_no_value() {
    let frame = axes_and_lines(vec![line("INSTRUME 'ZWO'"), value_card("FILTER", "'Ha'")]);
    assert_eq!(
        capture_facts_of(frame),
        [("astro.fits.filter".into(), FacetValue::Text("Ha".into()))]
    );
}

#[test]
fn header_capture_times_in_the_forms_frames_use() {
    for (raw, ms) in [
        ("'2026-12-19T21:04:33'", 0),
        ("'2026-12-19T21:04:33.12'", 120),
        ("'2026-12-19T21:04:33.123999'", 123),
        ("'2026-12-19T21:04:33Z'", 0),
        ("'2026-12-19T21:04:33.5Z'", 500),
    ] {
        let expected = Timestamp::from_utc(2026, 12, 19, 21, 4, 33, ms).unwrap();
        assert_eq!(
            capture_facts_of(axes_and_values(&[("DATE-OBS", raw)])),
            [(
                "astro.fits.capture-time".into(),
                FacetValue::Timestamp(expected),
            )],
            "{raw}"
        );
    }
}

#[test]
fn header_capture_time_ignores_timesys() {
    let expected = Timestamp::from_utc(2026, 12, 19, 21, 4, 33, 0).unwrap();
    let frame = axes_and_values(&[("DATE-OBS", "'2026-12-19T21:04:33'"), ("TIMESYS", "'TAI'")]);
    assert_eq!(
        capture_facts_of(frame),
        [(
            "astro.fits.capture-time".into(),
            FacetValue::Timestamp(expected),
        )]
    );
}

#[test]
fn header_capture_time_accepts_a_leap_day() {
    let expected = Timestamp::from_utc(2024, 2, 29, 0, 0, 0, 0).unwrap();
    let frame = axes_and_values(&[("DATE-OBS", "'2024-02-29T00:00:00'")]);
    assert_eq!(
        capture_facts_of(frame),
        [(
            "astro.fits.capture-time".into(),
            FacetValue::Timestamp(expected),
        )]
    );
}

#[test]
fn header_capture_times_that_cannot_be_used_give_no_value() {
    for raw in [
        "'2026-12-19'",
        "'19/12/26'",
        "'2026-02-30T21:04:33'",
        "'2026-12-19T25:00:00'",
        "'2026-12-19T23:59:60'",
        "'0000-01-01T00:00:00'",
        "'2026-12-19 21:04:33'",
        "'2026-12-19T21:04:33.'",
        "'2026-12-19T21:04:33+01:00'",
        "'2026-12-19T21:04:33z'",
        "2026-12-19T21:04:33",
    ] {
        let frame = axes_and_values(&[("DATE-OBS", raw), ("OBJECT", "'M 31'")]);
        assert_eq!(
            capture_facts_of(frame),
            [("astro.fits.object".into(), FacetValue::Text("M 31".into()))],
            "{raw}"
        );
    }
}

/// A light frame of 8 by 8 pixels whose header gives `EXPTIME` `300.0`,
/// `CCD-TEMP` `-9.899999618530273`, `GAIN` `100` and `OFFSET` `50`, then
/// `extra`.
fn light_frame(extra: &[(&str, &str)]) -> Vec<u8> {
    let mut cards = vec![
        ("EXPTIME", "300.0"),
        ("CCD-TEMP", "-9.899999618530273"),
        ("GAIN", "100"),
        ("OFFSET", "50"),
    ];
    cards.extend_from_slice(extra);
    axes_and(&cards)
}

/// An 8 by 8 frame whose header gives these cards after its axes.
fn axes_and(cards: &[(&str, &str)]) -> Vec<u8> {
    let mut all = vec![("NAXIS", "2"), ("NAXIS1", "8"), ("NAXIS2", "8")];
    all.extend_from_slice(cards);
    frame(&all)
}

/// The exposure facts a run over `frame` proposed, in order, after checking
/// that it also proposed a width and height of 8.
fn exposure_facts_of(frame: Vec<u8>) -> Vec<(&'static str, f64)> {
    let run = run(&mut Bytes(frame), "image/fits").unwrap();
    exposure_facts(&run)
}

/// The exposure facts `run` proposed, in order, after checking that it
/// also proposed a width and height of 8. Each must be a decimal.
fn exposure_facts(run: &OperatorProposals) -> Vec<(&'static str, f64)> {
    let (dimensions, facts) = run.proposals.split_at(2);
    assert_eq!(
        dimensions
            .iter()
            .map(|p| (p.name.as_str(), p.value.clone()))
            .collect::<Vec<_>>(),
        [
            ("image.width", FacetValue::Integer(8)),
            ("image.height", FacetValue::Integer(8)),
        ]
    );
    facts
        .iter()
        .map(|p| {
            let name = WRITES[2..]
                .iter()
                .find(|&&n| n == p.name)
                .unwrap_or_else(|| panic!("{} is not an exposure fact", p.name));
            let FacetValue::Decimal(value) = p.value else {
                panic!("{name} is not a decimal: {:?}", p.value)
            };
            (*name, value)
        })
        .collect()
}

/// A two-axis frame whose `NAXIS1` value is `width` and whose `NAXIS2` is 8.
fn axes_with_width(width: &str) -> Vec<u8> {
    frame(&[("NAXIS", "2"), ("NAXIS1", width), ("NAXIS2", "8")])
}

/// The run over `version`, as a FITS version, fails as an unreadable
/// header, so core gets no proposal.
fn assert_unreadable(version: Vec<u8>) {
    assert_eq!(
        run(&mut Bytes(version), "image/fits").map(|run| run.proposals),
        Err(ExecutionError::Failed(
            "the FITS header could not be read".into()
        ))
    );
}

/// One header card in the standard fixed format: the keyword in bytes 1 to
/// 8, `= ` in bytes 9 and 10, and the value right-aligned to byte 30, padded
/// with spaces to 80 bytes. A value longer than 20 bytes runs on past byte
/// 30 and still makes an 80-byte card.
fn card(keyword: &str, value: &str) -> String {
    line(&format!("{keyword:<8}= {value:>20}"))
}

/// One card of exactly `text`, padded with spaces to 80 bytes.
fn line(text: &str) -> String {
    format!("{text:<80}")
}

/// A frame whose header holds `SIMPLE`, `BITPIX` and then one fixed-format
/// card for each pair, followed by `END`.
fn frame(cards: &[(&str, &str)]) -> Vec<u8> {
    let mut all = vec![card("SIMPLE", "T"), card("BITPIX", "16")];
    all.extend(cards.iter().map(|(keyword, value)| card(keyword, value)));
    frame_of_cards(all)
}

/// A frame of these cards and an `END` card, padded with spaces to whole
/// 2,880-byte blocks, then one block of zero pixel data.
fn frame_of_cards(cards: Vec<String>) -> Vec<u8> {
    assert!(cards.iter().all(|card| card.len() == 80), "{cards:?}");
    let mut header = cards.concat().into_bytes();
    header.extend(line("END").into_bytes());
    header.resize(header.len().div_ceil(2880) * 2880, b' ');
    header.resize(header.len() + 2880, 0);
    header
}

/// A 6000 by 4000 frame whose header holds 40 cards, so its `END` card is
/// in its second block.
fn two_block_frame() -> Vec<u8> {
    let mut cards = vec![
        card("SIMPLE", "T"),
        card("BITPIX", "16"),
        card("NAXIS", "2"),
        card("NAXIS1", "6000"),
        card("NAXIS2", "4000"),
    ];
    cards.extend((0..34).map(|i| line(&format!("HISTORY step {i}"))));
    assert_eq!(cards.len() + 1, 40);
    frame_of_cards(cards)
}

/// Run the header Operator over `frame` as a FITS version, and return the
/// width and height it proposed.
fn dimensions_of(frame: Vec<u8>) -> (i64, i64) {
    dimensions(&run(&mut Bytes(frame), "image/fits").unwrap())
}

/// The width and height a run proposed, when it proposed exactly those two.
fn dimensions(run: &OperatorProposals) -> (i64, i64) {
    assert_eq!(run.proposals.len(), 2, "{:?}", run.proposals);
    let value = |name: &str| {
        let proposal = run.proposals.iter().find(|p| p.name == name).unwrap();
        let FacetValue::Integer(value) = proposal.value else {
            panic!("{name} is not a whole number: {:?}", proposal.value)
        };
        value
    };
    (value("image.width"), value("image.height"))
}

/// A stored file held in memory.
struct Bytes(Vec<u8>);
impl Candidate for Bytes {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        Ok(copy_at(&self.0, offset, buf))
    }
}

/// Copy the bytes from `offset` into `buf`, and return how many it copied.
fn copy_at(bytes: &[u8], offset: u64, buf: &mut [u8]) -> usize {
    let rest = bytes.get(offset as usize..).unwrap_or_default();
    let n = rest.len().min(buf.len());
    buf[..n].copy_from_slice(&rest[..n]);
    n
}

/// A stored file held in memory that returns one byte per read.
struct OneByte(Vec<u8>);
impl Candidate for OneByte {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let one = buf.len().min(1);
        Ok(copy_at(&self.0, offset, &mut buf[..one]))
    }
}

/// A stored file held in memory whose reads fail when they reach any byte
/// at or after the given offset.
struct FailFrom(Vec<u8>, u64);
impl Candidate for FailFrom {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        if offset + buf.len() as u64 > self.1 {
            return Err(std::io::Error::other("the store failed"));
        }
        Ok(copy_at(&self.0, offset, buf))
    }
}

/// A stored file held in memory that counts its reads, and whose host
/// cancels the run as soon as the first read starts.
struct CancelsAfterOneRead {
    bytes: Vec<u8>,
    reads: usize,
    cancelled: std::rc::Rc<std::cell::Cell<bool>>,
}
impl Candidate for CancelsAfterOneRead {
    fn size(&self) -> u64 {
        self.bytes.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        self.cancelled.set(true);
        self.reads += 1;
        Ok(copy_at(&self.bytes, offset, buf))
    }
}

/// A host destination that drops every preview byte.
struct Discard;

impl Output for Discard {
    fn write(&mut self, _: &[u8]) -> std::io::Result<()> {
        Ok(())
    }
}
