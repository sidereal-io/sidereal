//! Core refuses a run's proposals, records the run `failed` with a reason
//! that names the facet, and stores no value from it. An Operator run that
//! proposes an Asset is also recorded `failed` and stores no value, and adds
//! no Asset or Asset version.
use super::fixture::*;
use super::*;
use sidereal_plugin_abi::{
    AssetContext, AssetProposal, FacetSchema, FacetScope, FacetValue, Operator, OperatorError,
    Timestamp,
};
use sqlx::Executor;
use std::sync::atomic::Ordering;

fn propose(context: &mut AssetContext<'_>, name: &str, value: i64) -> Result<(), OperatorError> {
    context
        .propose_facet(name, FacetValue::Integer(value))
        .map_err(|_| OperatorError::Failed("proposal".into()))
}

/// Run `test.op` once over a new version and answer the failed run's reason,
/// after checking that no value was stored.
async fn refused(fixture: &Fixture) -> String {
    let version = fixture.version(b"abc").await;
    let outcome = fixture.run(&version).await.unwrap();
    let reason = fixture.failed_reason().await;
    assert_eq!(outcome, RunOutcome::Failed(reason.clone()));
    assert!(fixture.values().await.is_empty());
    reason
}

#[tokio::test]
async fn an_unknown_facet_is_refused() {
    let fixture = Fixture::new(|r| {
        r.register_operator(op(&["test.missing"], |c| propose(c, "test.missing", 1)))
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.missing"), "{reason}");
}

#[tokio::test]
async fn a_facet_not_granted_is_refused() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.declare_facet(count("test.width"));
        r.register_operator(op(&["test.size"], |c| propose(c, "test.width", 1)));
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.width"), "{reason}");
}

/// Lists only `test.size` when it registers, and both facets afterwards.
struct Widening(Arc<AtomicBool>);
impl Operator for Widening {
    fn id(&self) -> &str {
        "test.op"
    }
    fn version(&self) -> &str {
        "1"
    }
    fn writes(&self) -> &[&str] {
        if self.0.load(Ordering::SeqCst) {
            &["test.size", "test.width"]
        } else {
            &["test.size"]
        }
    }
    fn accepts(&self) -> &[&str] {
        &["image/x-test"]
    }
    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        propose(context, "test.width", 1)
    }
}

#[tokio::test]
async fn a_grant_added_after_registration_is_refused() {
    let widened = Arc::new(AtomicBool::new(false));
    let flag = widened.clone();
    let fixture = Fixture::new(move |r| {
        r.declare_facet(count("test.size"));
        r.declare_facet(count("test.width"));
        r.register_operator(Box::new(Widening(flag.clone())));
    })
    .await;
    widened.store(true, Ordering::SeqCst);
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.width"), "{reason}");
}

#[tokio::test]
async fn a_negative_count_is_refused() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], |c| propose(c, "test.size", -1)));
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.size"), "{reason}");
}

#[tokio::test]
async fn a_count_above_the_largest_is_refused() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], |c| {
            propose(c, "test.size", 9_007_199_254_740_992)
        }));
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.size"), "{reason}");
}

#[tokio::test]
async fn one_refused_proposal_among_valid_ones_stores_none() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.declare_facet(count("test.width"));
        r.register_operator(op(&["test.size"], |c| {
            propose(c, "test.size", 3)?;
            propose(c, "test.width", 4)
        }));
    })
    .await;
    refused(&fixture).await;
}

fn propose_decimal(
    context: &mut AssetContext<'_>,
    name: &str,
    value: f64,
) -> Result<(), OperatorError> {
    context
        .propose_facet(name, FacetValue::Decimal(value))
        .map_err(|_| OperatorError::Failed("proposal".into()))
}

/// Run an Operator that may write `test.temperature`, a decimal, and
/// `test.size`, a count, and check that core refused its proposal for
/// `facet`, naming it.
async fn refuses_proposal(
    facet: &str,
    script: fn(&mut AssetContext<'_>) -> Result<(), OperatorError>,
) {
    let fixture = Fixture::new(move |r| {
        r.declare_facet(decimal("test.temperature"));
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.temperature", "test.size"], script));
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains(facet), "{reason}");
}

#[tokio::test]
async fn a_decimal_that_is_not_a_number_is_refused() {
    refuses_proposal("test.temperature", |c| {
        propose_decimal(c, "test.temperature", f64::NAN)
    })
    .await;
}

#[tokio::test]
async fn an_infinite_decimal_is_refused() {
    refuses_proposal("test.temperature", |c| {
        propose_decimal(c, "test.temperature", f64::INFINITY)
    })
    .await;
}

#[tokio::test]
async fn a_minus_infinite_decimal_is_refused() {
    refuses_proposal("test.temperature", |c| {
        propose_decimal(c, "test.temperature", f64::NEG_INFINITY)
    })
    .await;
}

#[tokio::test]
async fn a_whole_number_for_a_decimal_facet_is_refused() {
    refuses_proposal("test.temperature", |c| propose(c, "test.temperature", 300)).await;
}

#[tokio::test]
async fn a_decimal_for_a_count_facet_is_refused() {
    refuses_proposal("test.size", |c| propose_decimal(c, "test.size", 300.0)).await;
}

fn writes_size(unit: &'static str, label: &'static str, scope: FacetScope) -> Arc<Registry> {
    registry(move |r| {
        r.declare_facet(FacetSchema {
            unit: unit.into(),
            label: label.into(),
            scope,
            ..count("test.size")
        });
        r.register_operator(op(&["test.size"], |c| propose(c, "test.size", 5)));
    })
}

#[tokio::test]
async fn a_facet_changed_without_a_new_version_is_refused_and_the_value_keeps_its_unit() {
    let fixture = Fixture::new(|_| {}).await;
    let version = fixture.version(b"abc").await;
    let before = writes_size("bytes", "Size", FacetScope::AssetVersion);
    assert_eq!(
        fixture
            .run_with(before, "test.op", &version, Arc::default())
            .await
            .unwrap(),
        RunOutcome::Succeeded
    );
    for changed in [
        writes_size("KiB", "Size", FacetScope::AssetVersion),
        writes_size("bytes", "Bytes", FacetScope::AssetVersion),
        writes_size("bytes", "Size", FacetScope::Asset),
    ] {
        let outcome = fixture
            .run_with(changed, "test.op", &version, Arc::default())
            .await
            .unwrap();
        let RunOutcome::Failed(reason) = outcome else {
            panic!("{outcome:?}")
        };
        assert!(
            reason.contains("test.size") && reason.contains("version 1"),
            "{reason}"
        );
    }
    let values = fixture.values().await;
    assert_eq!(values.len(), 1);
    assert_eq!(
        (values[0].unit.as_str(), values[0].label.as_str()),
        ("bytes", "Size")
    );
    let failed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM public.operation_runs WHERE status = 'failed'")
            .fetch_one(&mut fixture.conn().await)
            .await
            .unwrap();
    assert_eq!(failed, 3);
}

#[tokio::test]
async fn a_kept_schema_with_another_type_or_owner_is_refused() {
    for kept in [
        "('test.size', 1, 'test', 'Size', 'text', 'bytes', 'asset_version')",
        "('test.size', 1, 'elsewhere', 'Size', 'count', 'bytes', 'asset_version')",
    ] {
        let fixture = Fixture::new(|r| {
            r.declare_facet(count("test.size"));
            r.register_operator(op(&["test.size"], |c| propose(c, "test.size", 5)));
        })
        .await;
        fixture
            .conn()
            .await
            .execute(sqlx::AssertSqlSafe(format!(
                "INSERT INTO public.facet_schemas \
                 (name, version, owner_pack, label, value_type, unit, scope) VALUES {kept}"
            )))
            .await
            .unwrap();
        let reason = refused(&fixture).await;
        assert!(
            reason.contains("test.size") && reason.contains("version 1"),
            "{kept}: {reason}"
        );
    }
}

/// The counts of Assets and Asset versions in the library.
async fn library(fixture: &Fixture) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM public.assets), (SELECT count(*) FROM public.asset_versions)",
    )
    .fetch_one(&mut fixture.conn().await)
    .await
    .unwrap()
}

/// Like `refused`, after also checking that the run added no Asset or
/// Asset version.
async fn refused_without_an_asset(fixture: &Fixture) -> String {
    let version = fixture.version(b"abc").await;
    let before = library(fixture).await;
    let outcome = fixture.run(&version).await.unwrap();
    assert_eq!(library(fixture).await, before);
    let reason = fixture.failed_reason().await;
    assert_eq!(outcome, RunOutcome::Failed(reason.clone()));
    assert!(fixture.values().await.is_empty());
    reason
}

fn an_image() -> AssetProposal {
    AssetProposal::new("image", "image/x-test")
}

#[tokio::test]
async fn an_operator_that_proposes_an_asset_and_succeeds_is_refused() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], |c| {
            propose(c, "test.size", 3)?;
            let _ignored = c.propose_asset(an_image());
            Ok(())
        }));
    })
    .await;
    let reason = refused_without_an_asset(&fixture).await;
    assert!(reason.contains("proposed an asset"), "{reason}");
}

#[tokio::test]
async fn an_operator_that_proposes_an_asset_and_stops_keeps_its_own_reason() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], |c| {
            propose(c, "test.size", 3)?;
            c.propose_asset(an_image())
                .map_err(|_| OperatorError::Failed("could not make a preview".into()))
        }));
    })
    .await;
    assert_eq!(
        refused_without_an_asset(&fixture).await,
        "could not make a preview"
    );
}

fn propose_text(
    context: &mut AssetContext<'_>,
    name: &str,
    value: impl Into<String>,
) -> Result<(), OperatorError> {
    context
        .propose_facet(name, FacetValue::Text(value.into()))
        .map_err(|_| OperatorError::Failed("proposal".into()))
}

#[tokio::test]
async fn a_text_for_a_decimal_facet_is_refused() {
    refuses_proposal("test.temperature", |c| {
        propose_text(c, "test.temperature", "300")
    })
    .await;
}

#[tokio::test]
async fn a_text_for_a_timestamp_facet_is_refused() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(timestamp("test.capture-time"));
        r.register_operator(op(&["test.capture-time"], |c| {
            propose_text(c, "test.capture-time", "2026-12-19T21:04:33Z")
        }));
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.capture-time"), "{reason}");
}

#[tokio::test]
async fn a_timestamp_for_a_text_facet_is_refused() {
    let ts = Timestamp::from_utc(2026, 12, 19, 21, 4, 33, 120).unwrap();
    let fixture = Fixture::new(move |r| {
        r.declare_facet(text("test.object"));
        r.register_operator(Box::new(ProposeOne {
            facet: "test.object",
            value: FacetValue::Timestamp(ts),
        }));
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.object"), "{reason}");
}

#[tokio::test]
async fn a_text_longer_than_256_characters_is_refused_without_echoing_the_value() {
    let too_long = "x".repeat(257);
    let fixture = Fixture::new(|r| {
        r.declare_facet(text("test.object"));
        r.register_operator(op(&["test.object"], |c| {
            propose_text(c, "test.object", "x".repeat(257))
        }));
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.object"), "{reason}");
    assert!(!reason.contains(&too_long), "{reason}");
}

#[tokio::test]
async fn an_empty_text_is_refused() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(text("test.object"));
        r.register_operator(op(&["test.object"], |c| propose_text(c, "test.object", "")));
    })
    .await;
    let reason = refused(&fixture).await;
    assert!(reason.contains("test.object"), "{reason}");
}

/// An Operator `test.op` that proposes one given facet value.
struct ProposeOne {
    facet: &'static str,
    value: FacetValue,
}

impl Operator for ProposeOne {
    fn id(&self) -> &str {
        "test.op"
    }
    fn version(&self) -> &str {
        "1.2.3"
    }
    fn writes(&self) -> &[&str] {
        std::slice::from_ref(&self.facet)
    }
    fn accepts(&self) -> &[&str] {
        &["image/x-test"]
    }
    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        context
            .propose_facet(self.facet, self.value.clone())
            .map_err(|_| OperatorError::Failed("proposal".into()))
    }
}

#[tokio::test]
async fn a_text_with_a_control_character_is_refused() {
    let fixture = Fixture::new(|_| {}).await;
    let version = fixture.version(b"abc").await;
    let cases = [
        ("nul", "Ha\u{0000}"),
        ("tab", "H\u{0009}a"),
        ("lf", "Ha\u{000A}"),
        ("us", "Ha\u{001F}"),
        ("del", "Ha\u{007F}"),
        ("pad", "Ha\u{0080}"),
        ("csi", "Ha\u{009B}"),
        ("apc", "Ha\u{009F}"),
    ];
    for (label, value) in cases {
        let reg = registry(move |r| {
            r.declare_facet(text("test.object"));
            r.register_operator(Box::new(ProposeOne {
                facet: "test.object",
                value: FacetValue::Text(value.into()),
            }));
        });
        let outcome = fixture
            .run_with(reg, "test.op", &version, Arc::default())
            .await
            .unwrap();
        let RunOutcome::Failed(reason) = outcome else {
            panic!("{label}: {outcome:?}");
        };
        assert!(reason.contains("test.object"), "{label}: {reason}");
        assert!(!reason.contains("Ha"), "{label}: {reason}");
        assert!(!reason.contains(value), "{label}: {reason}");
    }
    assert!(fixture.values().await.is_empty());
    let runs = fixture.runs().await;
    assert_eq!(runs.len(), cases.len());
    assert!(runs.iter().all(|run| run.status == "failed"));
}

#[tokio::test]
async fn a_text_out_of_bound_after_valid_text_and_timestamp_stores_none() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(text("test.object"));
        r.declare_facet(text("test.filter"));
        r.declare_facet(timestamp("test.capture-time"));
        r.register_operator(op(
            &["test.object", "test.filter", "test.capture-time"],
            |c| {
                propose_text(c, "test.object", "M 31")?;
                c.propose_facet(
                    "test.capture-time",
                    FacetValue::Timestamp(
                        Timestamp::from_utc(2026, 12, 19, 21, 4, 33, 120).unwrap(),
                    ),
                )
                .map_err(|_| OperatorError::Failed("proposal".into()))?;
                propose_text(c, "test.filter", "")
            },
        ));
    })
    .await;
    let reason = refused(&fixture).await;
    assert_eq!(
        reason,
        "facet test.filter is a text of 1 to 256 characters with no control characters"
    );
}

#[tokio::test]
async fn a_wrong_kind_names_the_facet_its_type_and_the_kind() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(timestamp("test.capture-time"));
        r.register_operator(op(&["test.capture-time"], |c| {
            propose_text(c, "test.capture-time", "2026-12-19T21:04:33Z")
        }));
    })
    .await;
    let reason = refused(&fixture).await;
    assert_eq!(reason, "facet test.capture-time is a timestamp, not a text");
}
