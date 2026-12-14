use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use sidereal_core::database::initialize;
use sidereal_server::{app_with_database, config::AllowedOrigins, with_web_root};
use sqlx::{Connection, Executor, PgConnection};
use std::{process::Command, time::Duration};
use tower::ServiceExt;

#[path = "../../core/src/database/test_support.rs"]
mod test_support;
use test_support::TestDatabase;

mod common;
use common::{quote, ConfigFile, WebRoot};

const SERVER: &str = env!("CARGO_BIN_EXE_sidereal-server");

/// Whether a line of `stderr` starts with `phrase`. The override line may
/// come first, so the failure need not start the output.
fn line_starts_with(stderr: &str, phrase: &str) -> bool {
    stderr.lines().any(|line| line.starts_with(phrase))
}

#[tokio::test]
async fn health_routes_are_fixed_and_methods_do_not_mutate() {
    let db = TestDatabase::new();
    let database = initialize(
        db.options.clone(),
        Duration::from_secs(2),
        Duration::from_secs(2),
    )
    .await
    .unwrap();
    let app = app_with_database(database.clone(), AllowedOrigins::default());
    let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
    let before: String = sqlx::query_scalar(
        "SELECT jsonb_agg(to_jsonb(m) ORDER BY version)::text FROM public._sqlx_migrations m",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    for (route, body) in [
        ("/healthz", "{\"status\":\"ok\"}"),
        ("/readyz", "{\"status\":\"ready\"}"),
    ] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(route).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(to_bytes(response.into_body(), 1024).await.unwrap(), body);
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(route)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        }
    }
    let after: String = sqlx::query_scalar(
        "SELECT jsonb_agg(to_jsonb(m) ORDER BY version)::text FROM public._sqlx_migrations m",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    assert_eq!(before, after);
    conn.execute("UPDATE public._sqlx_migrations SET version=99 WHERE version=2")
        .await
        .unwrap();
    for (route, status, body) in [
        ("/healthz", StatusCode::OK, "{\"status\":\"ok\"}"),
        (
            "/readyz",
            StatusCode::SERVICE_UNAVAILABLE,
            "{\"status\":\"not_ready\"}",
        ),
    ] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(route).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        assert_eq!(to_bytes(response.into_body(), 1024).await.unwrap(), body);
    }
    database.close().await;
}

#[test]
fn startup_errors_do_not_disclose_credentials_or_bind_http() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    for value in [
        None,
        Some("invalid-distinctive-secret"),
        Some(
            "postgres://distinctive-user:distinctive-password@127.0.0.1:9/database?sslmode=disable",
        ),
    ] {
        let port_text = port.to_string();
        let mut settings = vec![
            ("http.port", port_text.as_str()),
            ("database.startup_timeout_seconds", "1"),
        ];
        let url = value.map(quote);
        if let Some(url) = &url {
            settings.push(("database.url", url));
        }
        let config = ConfigFile::new(&settings);
        let output = config.command(SERVER).output().unwrap();
        assert!(!output.status.success());
        let captured = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        for secret in [
            "distinctive-secret",
            "distinctive-user",
            "distinctive-password",
            "postgres://",
        ] {
            assert!(!captured.contains(secret), "credential disclosure");
        }
        assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
    }
    let config = ConfigFile::new(&[(
        "database.url",
        &quote(
            "postgres://distinctive-user:distinctive-password@localhost/database?sslmode=prefer",
        ),
    )]);
    let output = config.command(SERVER).output().unwrap();
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("distinctive"));
}

#[test]
fn missing_configuration_names_database_url() {
    let config = ConfigFile::new(&[("http.port", "0")]);
    let output = config.command(SERVER).output().unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        line_starts_with(&stderr, "missing database configuration: set database.url"),
        "{stderr}"
    );
}

#[test]
fn authentication_errors_are_safe() {
    use sqlx::ConnectOptions;
    let db = TestDatabase::new();
    let options = db
        .options
        .clone()
        .password("distinctive-authentication-secret");
    let url = options.to_url_lossy().to_string();
    let config = ConfigFile::new(&[
        ("database.url", &quote(&url)),
        ("database.startup_timeout_seconds", "2"),
    ]);
    let output = config.command(SERVER).output().unwrap();
    assert!(!output.status.success());
    let captured = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!captured.contains("distinctive-authentication-secret"));
    assert!(!captured.contains(&url));
    assert!(!captured.contains("password authentication failed"));
}

#[tokio::test]
async fn web_root_leaves_the_probes_fixed_and_refuses_mutation() {
    let db = TestDatabase::new();
    let database = initialize(
        db.options.clone(),
        Duration::from_secs(2),
        Duration::from_secs(2),
    )
    .await
    .unwrap();
    // The web root holds files named `healthz` and `readyz`.
    let root = WebRoot::new("probes");
    let app = with_web_root(
        app_with_database(database.clone(), AllowedOrigins::default()),
        Some(&root.path),
    );
    let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
    let rows = "SELECT (SELECT jsonb_agg(to_jsonb(m) ORDER BY version) FROM public._sqlx_migrations m)::text
        || (SELECT jsonb_agg(to_jsonb(s)) FROM public.sidereal_metadata s)::text";
    let before: String = sqlx::query_scalar(rows).fetch_one(&mut conn).await.unwrap();
    for (route, body) in [
        ("/healthz", "{\"status\":\"ok\"}"),
        ("/readyz", "{\"status\":\"ready\"}"),
    ] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(route).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(to_bytes(response.into_body(), 1024).await.unwrap(), body);
    }
    for route in ["/", "/healthz", "/readyz"] {
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(route)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        }
    }
    let after: String = sqlx::query_scalar(rows).fetch_one(&mut conn).await.unwrap();
    assert_eq!(before, after);
    database.close().await;
}

#[tokio::test]
async fn api_without_a_session_changes_nothing() {
    let db = TestDatabase::new();
    let database = initialize(
        db.options.clone(),
        Duration::from_secs(2),
        Duration::from_secs(2),
    )
    .await
    .unwrap();
    let root = WebRoot::new("api");
    let app = with_web_root(
        app_with_database(database.clone(), AllowedOrigins::default()),
        Some(&root.path),
    );
    let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
    let rows = "SELECT (SELECT jsonb_agg(to_jsonb(m) ORDER BY version) FROM public._sqlx_migrations m)::text
        || (SELECT jsonb_agg(to_jsonb(s)) FROM public.sidereal_metadata s)::text";
    let before: String = sqlx::query_scalar(rows).fetch_one(&mut conn).await.unwrap();
    for method in ["GET", "POST", "PUT", "PATCH", "DELETE"] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri("/api/assets")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{method}");
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_ne!(body, common::INDEX, "{method}");
    }
    let after: String = sqlx::query_scalar(rows).fetch_one(&mut conn).await.unwrap();
    assert_eq!(before, after);
    database.close().await;
}

#[tokio::test]
async fn bad_web_root_fails_before_the_database_changes() {
    use sqlx::ConnectOptions;
    let db = TestDatabase::new();
    let url = db.options.to_url_lossy().to_string();
    let root = WebRoot::new("startup");
    std::fs::remove_file(root.path.join("index.html")).unwrap();
    for web_root in [root.path.join("no-such-folder"), root.path.clone()] {
        let config = ConfigFile::new(&[
            ("database.url", &quote(&url)),
            ("http.web_root", &quote(web_root.to_str().unwrap())),
        ]);
        let output = config.command(SERVER).output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("http.web_root"));
    }
    let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
    let tables: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_tables WHERE schemaname NOT IN ('pg_catalog', 'information_schema')",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    assert_eq!(tables, 0);
    conn.close().await.unwrap();
}

/// The URL of `options`, with certificate paths written as plain paths.
fn plain_url(options: &sqlx::postgres::PgConnectOptions) -> String {
    use sqlx::ConnectOptions;
    let mut url = options.to_url_lossy();
    let pairs: Vec<_> = url
        .query_pairs()
        .map(|(key, value)| {
            (
                key.into_owned(),
                value.strip_prefix("file: ").unwrap_or(&value).to_owned(),
            )
        })
        .collect();
    url.query_pairs_mut().clear().extend_pairs(pairs);
    url.to_string()
}

fn assert_startup_cause(options: sqlx::postgres::PgConnectOptions, phrase: &str) {
    let url = plain_url(&options);
    let config = ConfigFile::new(&[
        ("database.url", &quote(&url)),
        ("database.startup_timeout_seconds", "1"),
    ]);
    let output = config.command(SERVER).output().unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        line_starts_with(&stderr, phrase),
        "unexpected startup category: {stderr}"
    );
    let captured = format!("{}{stderr}", String::from_utf8_lossy(&output.stdout));
    for secret in [
        "distinctive-authentication-secret",
        options.get_username(),
        &url,
        "postgres://",
        "postgresql://",
    ] {
        assert!(!captured.contains(secret), "credential disclosure");
    }
}

#[tokio::test]
async fn startup_connection_causes_are_actionable_and_redacted() {
    use sqlx::postgres::PgSslMode;
    let db = TestDatabase::new();
    let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
    let tables = "SELECT count(*) FROM pg_tables WHERE schemaname NOT IN ('pg_catalog','information_schema')";
    let before: i64 = sqlx::query_scalar(tables)
        .fetch_one(&mut conn)
        .await
        .unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let fixture = format!(
        "{}/../../../.workspace/db-fixture-tls",
        env!("CARGO_MANIFEST_DIR")
    );
    for (options, phrase) in [
        (
            db.options.clone().host("127.0.0.1").port(port),
            "database unreachable",
        ),
        (
            db.options.clone().host("sidereal.invalid"),
            "database unreachable",
        ),
        (
            db.options
                .clone()
                .password("distinctive-authentication-secret"),
            "database login rejected",
        ),
        (
            db.options
                .clone()
                .host("localhost")
                .ssl_mode(PgSslMode::VerifyFull)
                .ssl_root_cert(format!("{fixture}/wrong-ca.crt")),
            "database TLS verification failed",
        ),
        (
            db.options
                .clone()
                .host("127.0.0.1")
                .ssl_mode(PgSslMode::VerifyFull)
                .ssl_root_cert(format!("{fixture}/ca.crt")),
            "database TLS verification failed",
        ),
        (
            db.options
                .clone()
                .database("sidereal_distinctive_missing_database"),
            "database does not exist",
        ),
    ] {
        assert_startup_cause(options, phrase);
        let after: i64 = sqlx::query_scalar(tables)
            .fetch_one(&mut conn)
            .await
            .unwrap();
        assert_eq!(before, after);
    }
}

#[tokio::test]
async fn verify_ca_with_trusted_certificate_starts_ready() {
    use sqlx::postgres::PgSslMode;
    let db = TestDatabase::new();
    let options = db
        .options
        .clone()
        .host("localhost")
        .ssl_mode(PgSslMode::VerifyCa)
        .ssl_root_cert(format!(
            "{}/../../../.workspace/db-fixture-tls/ca.crt",
            env!("CARGO_MANIFEST_DIR")
        ));
    let database = initialize(options, Duration::from_secs(2), Duration::from_secs(2))
        .await
        .unwrap();
    let response = app_with_database(database.clone(), AllowedOrigins::default())
        .oneshot(
            Request::builder()
                .uri("/readyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(response.into_body(), 1024).await.unwrap(),
        "{\"status\":\"ready\"}"
    );
    database.close().await;
}

/// Start the server with a valid config file and `SIDEREAL_DATABASE_URL`
/// set to `override_url`. The override line names the variable, and a later
/// line starts with `phrase`. Neither URL appears.
fn assert_override_then_cause(file_url: &str, override_url: &str, phrase: &str, secret: &str) {
    let config = ConfigFile::new(&[
        ("database.url", &quote(file_url)),
        ("database.startup_timeout_seconds", "2"),
    ]);
    let output = config
        .command(SERVER)
        .env("SIDEREAL_DATABASE_URL", override_url)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let lines: Vec<&str> = stderr.lines().collect();
    let notice = lines
        .iter()
        .position(|line| line.contains("SIDEREAL_DATABASE_URL") && line.contains("environment"))
        .unwrap_or_else(|| panic!("no override line: {stderr}"));
    let cause = lines
        .iter()
        .position(|line| line.starts_with(phrase))
        .unwrap_or_else(|| panic!("no {phrase} line: {stderr}"));
    assert!(notice < cause, "{stderr}");
    for leak in [file_url, override_url, secret, "postgres://"] {
        assert!(!stderr.contains(leak), "disclosure: {stderr}");
    }
}

#[test]
fn an_override_and_an_unreachable_database() {
    let db = TestDatabase::new();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let unreachable = plain_url(&db.options.clone().host("127.0.0.1").port(port));
    assert_override_then_cause(
        &plain_url(&db.options),
        &unreachable,
        "database unreachable",
        "fixture_test",
    );
}

#[test]
fn an_override_sets_a_url_with_a_wrong_password() {
    let db = TestDatabase::new();
    let wrong = plain_url(&db.options.clone().password("distinctive-override-secret"));
    assert_override_then_cause(
        &plain_url(&db.options),
        &wrong,
        "database login rejected",
        "distinctive-override-secret",
    );
}

#[path = "readiness/mod.rs"]
mod readiness;

#[path = "settings/mod.rs"]
mod settings;
