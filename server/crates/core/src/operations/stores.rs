//! A run whose proposals all pass stores each value with its provenance.
use super::fixture::*;
use super::*;
use sidereal_plugin_abi::{
    FacetSchema, FacetScope, FacetValue, OperatorError, Timestamp, MAX_COUNT,
};

#[tokio::test]
async fn a_test_operator_stores_the_first_byte_it_read() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.first-byte"));
        r.register_operator(op(&["test.first-byte"], |context| {
            let mut first = [0; 1];
            context
                .read_candidate(0, &mut first)
                .map_err(|_| OperatorError::Failed("read".into()))?;
            context
                .propose_facet("test.first-byte", FacetValue::Integer(first[0].into()))
                .map_err(|_| OperatorError::Failed("proposal".into()))
        }));
    })
    .await;
    let version = fixture.version(b"*bytes").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    let runs = fixture.runs().await;
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    assert_eq!(run.operator_id, "test.op");
    assert_eq!(run.operator_version, "1.2.3");
    assert_eq!(run.asset_version_id, version.version.id);
    assert_eq!(run.actor, Some(fixture.nova));
    assert_eq!(run.goal_id, None);
    assert_eq!(run.status, "succeeded");
    assert_eq!(run.reason, None);
    assert_eq!(run.ended_after_start, Some(true));
    let values = fixture.values().await;
    assert_eq!(values.len(), 1);
    let value = &values[0];
    assert_eq!(value.facet, "test.first-byte");
    assert_eq!(value.value, serde_json::json!(42));
    assert_eq!(value.schema_version, 1);
    assert_eq!(value.asset_version_id, Some(version.version.id));
    assert_eq!(value.asset_id, None);
    assert_eq!(
        (value.producer_id.as_str(), value.producer_version.as_str()),
        ("test.op", "1.2.3")
    );
    assert_eq!(value.run_id, run.id);
    assert!(value.written);
    assert_eq!(
        (value.label.as_str(), value.unit.as_str()),
        ("Size", "bytes")
    );
}

#[tokio::test]
async fn the_schema_version_row_is_kept_with_its_owner() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(FacetSchema {
            version: 3,
            ..count("test.size")
        });
        r.register_operator(op(&["test.size"], |context| {
            context
                .propose_facet("test.size", FacetValue::Integer(1))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    let row: (String, i32, String, String, String, String, String) = sqlx::query_as(
        "SELECT name, version, owner_pack, label, value_type, unit, scope FROM public.facet_schemas",
    )
    .fetch_one(&mut fixture.conn().await)
    .await
    .unwrap();
    assert_eq!(
        row,
        (
            "test.size".into(),
            3,
            "test".into(),
            "Size".into(),
            "count".into(),
            "bytes".into(),
            "asset_version".into()
        )
    );
    assert_eq!(fixture.values().await[0].schema_version, 3);
}

#[tokio::test]
async fn an_asset_value_belongs_to_the_asset_that_owns_the_version() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(FacetSchema {
            scope: FacetScope::Asset,
            ..count("test.whole")
        });
        r.register_operator(op(&["test.whole"], |context| {
            context
                .propose_facet("test.whole", FacetValue::Integer(7))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    let values = fixture.values().await;
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].asset_id, Some(version.id));
    assert_eq!(values[0].asset_version_id, None);
}

#[tokio::test]
async fn the_largest_count_is_stored() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], |context| {
            context
                .propose_facet("test.size", FacetValue::Integer(MAX_COUNT))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    assert_eq!(
        fixture.values().await[0].value,
        serde_json::json!(9_007_199_254_740_991_i64)
    );
}

#[tokio::test]
async fn a_run_with_no_proposals_succeeds_and_stores_nothing() {
    let fixture = Fixture::new(|r| r.register_operator(op(&[], |_| Ok(())))).await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    assert_eq!(fixture.runs().await[0].status, "succeeded");
    assert!(fixture.values().await.is_empty());
}

/// A run keeps its schema versions in name order, whatever order it proposed
/// them in, so two runs that first write the same schemas cannot deadlock.
#[tokio::test]
async fn a_run_keeps_its_schema_versions_in_name_order() {
    use sqlx::Connection;
    use std::time::Duration;
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.a"));
        r.declare_facet(count("test.b"));
        r.register_operator(op(&["test.a", "test.b"], |context| {
            for name in ["test.b", "test.a"] {
                context
                    .propose_facet(name, FacetValue::Integer(1))
                    .map_err(|_| OperatorError::Failed("p".into()))?;
            }
            Ok(())
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    // Another run's transaction holds an uncommitted `test.b` row.
    let mut other = fixture.conn().await;
    let mut held = other.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO public.facet_schemas VALUES \
         ('test.b', 1, 'test', 'Size', 'count', 'bytes', 'asset_version')",
    )
    .execute(&mut *held)
    .await
    .unwrap();
    let (outcome, took_a_first) = tokio::join!(fixture.run(&version), async {
        // A run that ends before it waits on a lock fails the test here.
        tokio::time::timeout(Duration::from_secs(10), async {
            let mut watcher = fixture.conn().await;
            loop {
                let waiting: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM pg_stat_activity \
                     WHERE wait_event_type = 'Lock' AND datname = current_database()",
                )
                .fetch_one(&mut watcher)
                .await
                .unwrap();
                if waiting > 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the run never waited on test.b");
        // The run waits on `test.b`. It already holds `test.a` only if it
        // keeps schemas in name order.
        sqlx::query("SET LOCAL lock_timeout = '500ms'")
            .execute(&mut *held)
            .await
            .unwrap();
        let took_a_first = sqlx::query(
            "INSERT INTO public.facet_schemas VALUES \
             ('test.a', 1, 'test', 'Size', 'count', 'bytes', 'asset_version')",
        )
        .execute(&mut *held)
        .await
        .is_err();
        held.rollback().await.unwrap();
        took_a_first
    });
    assert!(
        took_a_first,
        "the run waited on test.b before it held test.a"
    );
    assert_eq!(outcome.unwrap(), RunOutcome::Succeeded);
    assert_eq!(fixture.values().await.len(), 2);
}

#[tokio::test]
async fn another_version_becomes_the_current_version_of_the_same_asset() {
    let fixture = Fixture::new(|_| {}).await;
    let asset = fixture.version(b"abc").await;
    let added = fixture.another_version(&asset).await;
    let (owner, current): (Uuid, Uuid) = sqlx::query_as(
        "SELECT v.asset_id, a.current_version_id FROM public.asset_versions v \
         JOIN public.assets a ON a.id = v.asset_id WHERE v.id = $1",
    )
    .bind(added)
    .fetch_one(&mut fixture.conn().await)
    .await
    .unwrap();
    assert_ne!(added, asset.version.id);
    assert_eq!(owner, asset.id);
    assert_eq!(current, added);
}

#[tokio::test]
async fn values_stay_on_the_runs_own_input() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.declare_facet(FacetSchema {
            scope: FacetScope::Asset,
            ..count("test.whole")
        });
        r.register_operator(op(&["test.size", "test.whole"], |context| {
            for name in ["test.size", "test.whole"] {
                context
                    .propose_facet(name, FacetValue::Integer(1))
                    .map_err(|_| OperatorError::Failed("p".into()))?;
            }
            Ok(())
        }));
    })
    .await;
    let a1 = fixture.version(b"abc").await;
    // A2 is current, so a subject taken from the Asset's current version
    // instead of the run's input lands on A2.
    fixture.another_version(&a1).await;
    fixture.version(b"other").await;
    assert_eq!(fixture.run(&a1).await.unwrap(), RunOutcome::Succeeded);
    let stored: Vec<_> = fixture
        .values()
        .await
        .into_iter()
        .map(|v| (v.facet, v.asset_id, v.asset_version_id))
        .collect();
    assert_eq!(
        stored,
        [
            ("test.size".to_string(), None, Some(a1.version.id)),
            ("test.whole".to_string(), Some(a1.id), None),
        ]
    );
}

#[tokio::test]
async fn an_operator_that_reads_its_whole_input_without_changing_it_stores_its_value() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], |context| {
            let mut whole = vec![0; 1000];
            let mut read = 0;
            while read < whole.len() {
                match context.read_candidate(read as u64, &mut whole[read..]) {
                    Ok(0) | Err(_) => return Err(OperatorError::Failed("read".into())),
                    Ok(n) => read += n,
                }
            }
            context
                .propose_facet("test.size", FacetValue::Integer(read as i64))
                .map_err(|_| OperatorError::Failed("proposal".into()))
        }));
    })
    .await;
    let version = fixture.version(&[7; 1000]).await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    let values = fixture.values().await;
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].facet, "test.size");
    assert_eq!(values[0].value, serde_json::json!(1000));
}

/// Store `test.temperature`, a decimal, as -9.899999618530273 over a new
/// version, and answer the fixture and the version.
async fn stored_temperature() -> (Fixture, crate::assets::AssetRecord) {
    let fixture = Fixture::new(|r| {
        r.declare_facet(decimal("test.temperature"));
        r.register_operator(op(&["test.temperature"], |context| {
            context
                .propose_facet("test.temperature", FacetValue::Decimal(-9.899999618530273))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    (fixture, version)
}

#[tokio::test]
async fn a_decimal_reads_back_as_exactly_the_value_proposed() {
    let (fixture, version) = stored_temperature().await;
    let facets = fixture
        .database
        .facets(version.id, version.version.id)
        .await
        .unwrap();
    assert_eq!(facets.len(), 1);
    assert_eq!(facets[0].name, "test.temperature");
    assert_eq!(facets[0].value_type(), "decimal");
    let FacetValue::Decimal(value) = facets[0].value else {
        panic!("{:?}", facets[0].value)
    };
    assert_eq!(value.to_bits(), (-9.899999618530273_f64).to_bits());
    assert_eq!(facets[0].json_value().to_string(), "-9.899999618530273");
}

#[tokio::test]
async fn a_stored_decimal_that_is_not_a_number_is_a_damaged_database() {
    let (fixture, version) = stored_temperature().await;
    sqlx::query("UPDATE public.facet_values SET value = '\"abc\"'::jsonb")
        .execute(&mut fixture.conn().await)
        .await
        .unwrap();
    let read = fixture
        .database
        .facets(version.id, version.version.id)
        .await;
    assert!(matches!(read, Err(DatabaseError::Schema)), "{read:?}");
}

#[tokio::test]
async fn a_text_value_reads_back_as_proposed() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(text("test.object"));
        r.register_operator(op(&["test.object"], |context| {
            context
                .propose_facet(
                    "test.object",
                    FacetValue::Text("M 31 — \"Andromeda\" <b>".into()),
                )
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    let facets = fixture
        .database
        .facets(version.id, version.version.id)
        .await
        .unwrap();
    assert_eq!(facets.len(), 1);
    assert_eq!(facets[0].name, "test.object");
    assert_eq!(facets[0].value_type(), "text");
    assert_eq!(
        facets[0].value,
        FacetValue::Text("M 31 — \"Andromeda\" <b>".into())
    );
    assert_eq!(
        facets[0].json_value(),
        serde_json::json!("M 31 — \"Andromeda\" <b>")
    );
}

#[tokio::test]
async fn a_timestamp_value_reads_back_as_proposed() {
    let expected = Timestamp::from_utc(2026, 12, 19, 21, 4, 33, 120).unwrap();
    let fixture = Fixture::new(|r| {
        r.declare_facet(timestamp("test.capture-time"));
        r.register_operator(op(&["test.capture-time"], |context| {
            let value = Timestamp::from_utc(2026, 12, 19, 21, 4, 33, 120).unwrap();
            context
                .propose_facet("test.capture-time", FacetValue::Timestamp(value))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    let facets = fixture
        .database
        .facets(version.id, version.version.id)
        .await
        .unwrap();
    assert_eq!(facets.len(), 1);
    assert_eq!(facets[0].name, "test.capture-time");
    assert_eq!(facets[0].value_type(), "timestamp");
    assert_eq!(facets[0].value, FacetValue::Timestamp(expected));
    assert_eq!(
        facets[0].json_value(),
        serde_json::json!("2026-12-19T21:04:33.120Z")
    );
}

#[tokio::test]
async fn the_longest_text_of_256_unicode_characters_is_stored() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(text("test.object"));
        r.register_operator(op(&["test.object"], |context| {
            context
                .propose_facet("test.object", FacetValue::Text("é".repeat(256)))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    let facets = fixture
        .database
        .facets(version.id, version.version.id)
        .await
        .unwrap();
    assert_eq!(facets.len(), 1);
    let expected = "é".repeat(256);
    assert_eq!(expected.len(), 512);
    assert_eq!(facets[0].value, FacetValue::Text(expected));
}

#[tokio::test]
async fn a_text_value_is_kept_with_leading_and_trailing_spaces() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(text("test.filter"));
        r.register_operator(op(&["test.filter"], |context| {
            context
                .propose_facet("test.filter", FacetValue::Text(" Ha ".into()))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    let facets = fixture
        .database
        .facets(version.id, version.version.id)
        .await
        .unwrap();
    assert_eq!(facets.len(), 1);
    assert_eq!(facets[0].value, FacetValue::Text(" Ha ".into()));
}

#[tokio::test]
async fn the_first_and_last_timestamp_instants_are_stored() {
    let first = Timestamp::from_utc(1, 1, 1, 0, 0, 0, 0).unwrap();
    let last = Timestamp::from_utc(9999, 12, 31, 23, 59, 59, 999).unwrap();
    let fixture = Fixture::new(|r| {
        r.declare_facet(timestamp("test.capture-time"));
        r.register_operator(Box::new(Scripted {
            id: "test.first",
            version: "1.2.3",
            writes: &["test.capture-time"],
            accepts: &["image/x-test"],
            makes_previews: false,
            script: |context| {
                let value = Timestamp::from_utc(1, 1, 1, 0, 0, 0, 0).unwrap();
                context
                    .propose_facet("test.capture-time", FacetValue::Timestamp(value))
                    .map_err(|_| OperatorError::Failed("p".into()))
            },
        }));
        r.register_operator(Box::new(Scripted {
            id: "test.last",
            version: "1.2.3",
            writes: &["test.capture-time"],
            accepts: &["image/x-test"],
            makes_previews: false,
            script: |context| {
                let value = Timestamp::from_utc(9999, 12, 31, 23, 59, 59, 999).unwrap();
                context
                    .propose_facet("test.capture-time", FacetValue::Timestamp(value))
                    .map_err(|_| OperatorError::Failed("p".into()))
            },
        }));
    })
    .await;

    for (operator, bytes, expected, expected_json) in [
        (
            "test.first",
            &b"first"[..],
            first,
            "0001-01-01T00:00:00.000Z",
        ),
        ("test.last", &b"last"[..], last, "9999-12-31T23:59:59.999Z"),
    ] {
        let version = fixture.version(bytes).await;
        assert_eq!(
            fixture
                .run_with(fixture.registry.clone(), operator, &version, Arc::default())
                .await
                .unwrap(),
            RunOutcome::Succeeded
        );
        let facets = fixture
            .database
            .facets(version.id, version.version.id)
            .await
            .unwrap();
        assert_eq!(facets.len(), 1);
        assert_eq!(facets[0].value, FacetValue::Timestamp(expected));
        assert_eq!(facets[0].json_value(), serde_json::json!(expected_json));
    }
}

/// Store `test.object`, a text, as `M 31` over a new version, and answer
/// the fixture and the version.
async fn stored_object() -> (Fixture, crate::assets::AssetRecord) {
    let fixture = Fixture::new(|r| {
        r.declare_facet(text("test.object"));
        r.register_operator(op(&["test.object"], |context| {
            context
                .propose_facet("test.object", FacetValue::Text("M 31".into()))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    (fixture, version)
}

/// Store `test.capture-time`, a timestamp, as 2026-12-19 21:04:33.120 UTC
/// over a new version, and answer the fixture and the version.
async fn stored_capture_time() -> (Fixture, crate::assets::AssetRecord) {
    let fixture = Fixture::new(|r| {
        r.declare_facet(timestamp("test.capture-time"));
        r.register_operator(op(&["test.capture-time"], |context| {
            let value = Timestamp::from_utc(2026, 12, 19, 21, 4, 33, 120).unwrap();
            context
                .propose_facet("test.capture-time", FacetValue::Timestamp(value))
                .map_err(|_| OperatorError::Failed("p".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    assert_eq!(fixture.run(&version).await.unwrap(), RunOutcome::Succeeded);
    (fixture, version)
}

/// Replace every stored value with `stored`, then read the facets back.
async fn read_after_storing(
    fixture: &Fixture,
    version: &crate::assets::AssetRecord,
    stored: serde_json::Value,
) -> Result<Vec<FacetEntry>, DatabaseError> {
    sqlx::query("UPDATE public.facet_values SET value = $1")
        .bind(stored)
        .execute(&mut fixture.conn().await)
        .await
        .unwrap();
    fixture
        .database
        .facets(version.id, version.version.id)
        .await
}

#[tokio::test]
async fn a_stored_text_that_is_not_a_bounded_string_is_a_damaged_database() {
    let (fixture, version) = stored_object().await;
    for stored in [
        serde_json::json!(42),
        serde_json::json!(""),
        serde_json::json!("M\u{7}31"),
        serde_json::json!("M".repeat(257)),
    ] {
        let read = read_after_storing(&fixture, &version, stored.clone()).await;
        assert!(
            matches!(read, Err(DatabaseError::Schema)),
            "{stored}: {read:?}"
        );
    }
}

#[tokio::test]
async fn a_stored_timestamp_that_is_not_an_instant_is_a_damaged_database() {
    let (fixture, version) = stored_capture_time().await;
    for stored in [
        serde_json::json!(42),
        serde_json::json!("2026-02-30T21:04:33.000Z"),
    ] {
        let read = read_after_storing(&fixture, &version, stored.clone()).await;
        assert!(
            matches!(read, Err(DatabaseError::Schema)),
            "{stored}: {read:?}"
        );
    }
}
