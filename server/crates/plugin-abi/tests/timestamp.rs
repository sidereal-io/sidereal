//! `Timestamp` is one UTC instant to the millisecond from 0001-01-01 to
//! 9999-12-31, with no leap second. Every public constructor refuses a date
//! or time outside the Gregorian calendar or that range.

use sidereal_plugin_abi::{Timestamp, TimestampParseError};

#[test]
fn timestamp_accepts_first_and_last_instants_and_leap_days() {
    let first = Timestamp::from_utc(1, 1, 1, 0, 0, 0, 0).expect("0001-01-01");
    assert_eq!(first.to_string(), "0001-01-01T00:00:00.000Z");
    assert_eq!(first.unix_millis(), -62_135_596_800_000);
    assert_eq!(
        Timestamp::from_unix_millis(-62_135_596_800_000),
        Some(first)
    );
    assert_eq!("0001-01-01T00:00:00.000Z".parse::<Timestamp>(), Ok(first));

    let epoch = Timestamp::from_utc(1970, 1, 1, 0, 0, 0, 0).expect("epoch");
    assert_eq!(epoch.unix_millis(), 0);
    assert_eq!(epoch.to_string(), "1970-01-01T00:00:00.000Z");

    let quad_leap = Timestamp::from_utc(2000, 2, 29, 0, 0, 0, 0).expect("2000-02-29");
    assert_eq!(quad_leap.to_string(), "2000-02-29T00:00:00.000Z");

    let leap = Timestamp::from_utc(2024, 2, 29, 0, 0, 0, 0).expect("2024-02-29");
    assert_eq!(leap.to_string(), "2024-02-29T00:00:00.000Z");

    let sample = Timestamp::from_utc(2026, 12, 19, 21, 4, 33, 120).expect("sample");
    assert_eq!(sample.to_string(), "2026-12-19T21:04:33.120Z");

    let last = Timestamp::from_utc(9999, 12, 31, 23, 59, 59, 999).expect("9999-12-31");
    assert_eq!(last.to_string(), "9999-12-31T23:59:59.999Z");
    assert_eq!(last.unix_millis(), 253_402_300_799_999);
    assert_eq!(Timestamp::from_unix_millis(253_402_300_799_999), Some(last));
    assert_eq!("9999-12-31T23:59:59.999Z".parse::<Timestamp>(), Ok(last));

    let ordered = [first, epoch, quad_leap, leap, sample, last];
    for pair in ordered.windows(2) {
        assert!(pair[0] < pair[1], "{pair:?}");
        assert!(pair[0].to_string() < pair[1].to_string(), "{pair:?}");
    }
}

#[test]
fn timestamp_refuses_dates_and_times_that_do_not_exist() {
    for (year, month, day, hour, minute, second, millisecond) in [
        (2026, 2, 30, 21, 4, 33, 0),
        (2100, 2, 29, 0, 0, 0, 0),
        (2026, 13, 1, 0, 0, 0, 0),
        (2026, 12, 19, 24, 0, 0, 0),
        (2026, 12, 19, 21, 60, 0, 0),
        (2026, 12, 19, 23, 59, 60, 0),
        (0, 12, 31, 23, 59, 59, 0),
        (10000, 1, 1, 0, 0, 0, 0),
        (2026, 12, 19, 21, 4, 33, 1000),
        (2026, 0, 1, 0, 0, 0, 0),
        (2026, 1, 0, 0, 0, 0, 0),
        (-1, 1, 1, 0, 0, 0, 0),
    ] {
        assert_eq!(
            Timestamp::from_utc(year, month, day, hour, minute, second, millisecond),
            None,
            "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millisecond:03}Z"
        );
    }

    assert_eq!(Timestamp::from_unix_millis(-62_135_596_800_001), None);
    assert_eq!(Timestamp::from_unix_millis(253_402_300_800_000), None);

    for invalid in [
        "2026-12-19T21:04:33Z",
        "2026-12-19T21:04:33.12Z",
        "2026-12-19T21:04:33.1200Z",
        "2026-12-19 21:04:33.120Z",
        "2026-12-19T21:04:33.120+00:00",
        "2026-12-19T21:04:33.120z",
        "2026-02-30T21:04:33.000Z",
        "2100-02-29T00:00:00.000Z",
        "2026-12-19T23:59:60.000Z",
        "0000-01-01T00:00:00.000Z",
    ] {
        assert_eq!(
            invalid.parse::<Timestamp>(),
            Err(TimestampParseError),
            "{invalid}"
        );
    }
}

#[test]
fn timestamp_round_trips_between_text_and_unix_millis() {
    let instants = [
        (1, 1, 1, 0, 0, 0, 0, "0001-01-01T00:00:00.000Z"),
        (1900, 2, 28, 23, 59, 59, 999, "1900-02-28T23:59:59.999Z"),
        (1900, 3, 1, 0, 0, 0, 0, "1900-03-01T00:00:00.000Z"),
        (1969, 12, 31, 23, 59, 59, 999, "1969-12-31T23:59:59.999Z"),
        (1970, 1, 1, 0, 0, 0, 0, "1970-01-01T00:00:00.000Z"),
        (2000, 2, 29, 12, 34, 56, 789, "2000-02-29T12:34:56.789Z"),
        (2024, 2, 29, 0, 0, 0, 0, "2024-02-29T00:00:00.000Z"),
        (2026, 12, 19, 21, 4, 33, 120, "2026-12-19T21:04:33.120Z"),
        (2100, 2, 28, 23, 59, 59, 999, "2100-02-28T23:59:59.999Z"),
        (2100, 3, 1, 0, 0, 0, 0, "2100-03-01T00:00:00.000Z"),
        (9999, 12, 31, 23, 59, 59, 999, "9999-12-31T23:59:59.999Z"),
    ];
    let mut previous: Option<Timestamp> = None;
    for (year, month, day, hour, minute, second, millisecond, expected_text) in instants {
        let ts = Timestamp::from_utc(year, month, day, hour, minute, second, millisecond)
            .expect(expected_text);
        let text = ts.to_string();
        assert_eq!(text, expected_text);
        assert_eq!(text.parse::<Timestamp>(), Ok(ts), "{expected_text}");
        assert_eq!(
            Timestamp::from_unix_millis(ts.unix_millis()),
            Some(ts),
            "{expected_text}"
        );
        if let Some(prev) = previous {
            assert!(prev < ts, "{prev} < {ts}");
            assert!(prev.unix_millis() < ts.unix_millis(), "{prev} < {ts}");
        }
        previous = Some(ts);
    }
}
