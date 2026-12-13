//! Black-box tests of the setting names: the real `sidereal-server` binary
//! started with a chosen environment (spec: settings).
use sqlx::ConnectOptions;
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

#[path = "../../core/src/database/test_support.rs"]
mod test_support;
use test_support::TestDatabase;

mod common;
use common::WithoutOldNames;

/// A server command with `db` as its database and every setting name
/// removed, so the caller's shell cannot reach it.
fn server(db: &TestDatabase) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sidereal-server"));
    command.without_old_names();
    for name in [
        "SIDEREAL_HTTP_PORT",
        "SIDEREAL_HTTP_WEB_ROOT",
        "SIDEREAL_HTTP_ALLOWED_ORIGINS",
        "SIDEREAL_HTTP_TRUSTED_PROXIES",
        "SIDEREAL_STORAGE_ROOT",
    ] {
        command.env_remove(name);
    }
    command
        .env(
            "SIDEREAL_DATABASE_URL",
            db.options.to_url_lossy().to_string(),
        )
        .env("SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS", "10");
    command
}

/// Start `command` and return its first stdout line, then stop it.
fn first_line(mut command: Command) -> String {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = tx.send(line);
    });
    let line = rx.recv_timeout(Duration::from_secs(30));
    let _ = child.kill();
    let output = child.wait_with_output().unwrap();
    line.unwrap_or_else(|_| {
        panic!(
            "the server printed nothing; stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

/// A port that is free now. The kernel picks it, so no other test or a
/// running dev server holds it.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Unset, the server listens on 5000: `config::http_port`'s unit test
/// covers that default, so this suite never needs port 5000 free.
#[test]
fn the_port_setting_moves_the_listener() {
    let db = TestDatabase::new();
    let port = free_port().to_string();
    let mut command = server(&db);
    command.env("SIDEREAL_HTTP_PORT", &port);
    let line = first_line(command);
    assert!(
        line.contains(&format!("sidereal-server listening on 0.0.0.0:{port}")),
        "{line}"
    );
}

/// The eight settings from the spec's "The server reads eight settings".
const SPEC_SETTINGS: [&str; 8] = [
    "SIDEREAL_HTTP_PORT",
    "SIDEREAL_HTTP_WEB_ROOT",
    "SIDEREAL_HTTP_ALLOWED_ORIGINS",
    "SIDEREAL_HTTP_TRUSTED_PROXIES",
    "SIDEREAL_DATABASE_URL",
    "SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS",
    "SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS",
    "SIDEREAL_STORAGE_ROOT",
];

/// `^SIDEREAL_(HTTP|DATABASE|STORAGE)_[A-Z0-9]+(_[A-Z0-9]+)*$`
fn follows_scheme(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("SIDEREAL_") else {
        return false;
    };
    let Some(rest) = ["HTTP_", "DATABASE_", "STORAGE_"]
        .iter()
        .find_map(|section| rest.strip_prefix(section))
    else {
        return false;
    };
    rest.split('_').all(|word| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    })
}

#[test]
fn the_scheme_check_matches_the_spec_pattern() {
    for good in SPEC_SETTINGS {
        assert!(follows_scheme(good), "{good}");
    }
    for bad in [
        "PORT",
        "SIDEREAL_PORT",
        "SIDEREAL_HOST_PORT",
        "SIDEREAL_HTTP_",
        "SIDEREAL_HTTP__PORT",
        "SIDEREAL_HTTP_port",
        "SIDEREAL_HTTP_PORT_",
    ] {
        assert!(!follows_scheme(bad), "{bad}");
    }
}

/// The string constants declared in `src/settings.rs`.
fn declared_names() -> Vec<String> {
    let source = include_str!("../src/settings.rs");
    source
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("pub const ")?;
            let (_, value) = line.split_once(": &str = \"")?;
            Some(value.strip_suffix("\";")?.to_owned())
        })
        .collect()
}

#[test]
fn every_setting_follows_the_scheme_and_the_list_is_the_spec_eight() {
    let declared = declared_names();
    for name in &declared {
        assert!(follows_scheme(name), "{name} breaks the scheme");
    }
    let mut declared = declared;
    declared.sort();
    let mut expected: Vec<String> = SPEC_SETTINGS.iter().map(|n| n.to_string()).collect();
    expected.sort();
    assert_eq!(declared, expected);
    let mut listed: Vec<&str> = sidereal_server::settings::ALL.to_vec();
    listed.sort();
    assert_eq!(listed, expected);
}

/// Every `.rs` file under `dir`, recursively.
fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_source_reads_a_setting_by_literal_name() {
    let mut files = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty());
    for file in files {
        let text: String = std::fs::read_to_string(&file)
            .unwrap()
            .split_whitespace()
            .collect();
        for call in ["env::var(\"", "env::var_os(\""] {
            assert!(
                !text.contains(call),
                "{} passes a string literal to std::{call}",
                file.display()
            );
        }
    }
}

/// The `settings` spec's table of old names and their new names.
const SPEC_RENAMES: [(&str, &str); 13] = [
    ("PORT", "SIDEREAL_HTTP_PORT"),
    ("WEB_ROOT", "SIDEREAL_HTTP_WEB_ROOT"),
    ("SIDEREAL_ALLOWED_ORIGINS", "SIDEREAL_HTTP_ALLOWED_ORIGINS"),
    ("SIDEREAL_TRUSTED_PROXIES", "SIDEREAL_HTTP_TRUSTED_PROXIES"),
    ("DATABASE_URL", "SIDEREAL_DATABASE_URL"),
    (
        "DATABASE_STARTUP_TIMEOUT_SECONDS",
        "SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS",
    ),
    (
        "DATABASE_MIGRATION_TIMEOUT_SECONDS",
        "SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS",
    ),
    ("STORAGE_ROOT", "SIDEREAL_STORAGE_ROOT"),
    ("SIDEREAL_PORT", "SIDEREAL_HOST_PORT"),
    ("SIDEREAL_BIND_ADDRESS", "SIDEREAL_HOST_BIND_ADDRESS"),
    ("SIDEREAL_STORAGE_PATH", "SIDEREAL_HOST_STORAGE_PATH"),
    ("SIDEREAL_DATABASE_PATH", "SIDEREAL_HOST_DATABASE_PATH"),
    (
        "SIDEREAL_DATABASE_TLS_PATH",
        "SIDEREAL_HOST_DATABASE_TLS_PATH",
    ),
];

/// Run `command` to its exit, which must come within 10 seconds, and
/// return its status, stdout and stderr.
fn exit_of(mut command: Command) -> (std::process::ExitStatus, String, String) {
    let mut child = command
        .env("SIDEREAL_HTTP_PORT", "0")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > deadline {
            child.kill().unwrap();
            panic!("the process kept running");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    (
        output.status,
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The number of tables in `db`: zero means nothing touched it.
async fn tables(db: &TestDatabase) -> i64 {
    use sqlx::Connection;
    let mut conn = sqlx::PgConnection::connect_with(&db.options).await.unwrap();
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_tables WHERE schemaname NOT IN ('pg_catalog', 'information_schema')",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap()
}

#[tokio::test]
async fn an_old_server_name_is_still_set() {
    let db = TestDatabase::new();
    let mut command = server(&db);
    command.env("SIDEREAL_TRUSTED_PROXIES", "172.18.0.1");
    let (status, stdout, stderr) = exit_of(command);
    assert!(!status.success());
    assert!(!stdout.contains("listening"), "{stdout}");
    assert!(stderr.contains("SIDEREAL_TRUSTED_PROXIES"), "{stderr}");
    assert!(stderr.contains("SIDEREAL_HTTP_TRUSTED_PROXIES"), "{stderr}");
    assert!(!stderr.contains("172.18.0.1"), "{stderr}");
    assert_eq!(tables(&db).await, 0);
}

/// The startup timeout in `server` is valid, so only the migration
/// setting can make this start fail.
#[tokio::test]
async fn the_migration_timeout_setting_is_read() {
    let db = TestDatabase::new();
    let mut command = server(&db);
    command.env("SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS", "0");
    let (status, stdout, stderr) = exit_of(command);
    assert!(!status.success());
    assert!(!stdout.contains("listening"), "{stdout}");
    assert!(
        stderr.contains("invalid database configuration"),
        "{stderr}"
    );
    assert_eq!(tables(&db).await, 0);
}

#[tokio::test]
async fn several_old_names_are_set() {
    let db = TestDatabase::new();
    let mut command = server(&db);
    command
        .env("DATABASE_URL", "postgres://sidereal:secret@db/sidereal")
        .env("SIDEREAL_PORT", "5080");
    let (status, stdout, stderr) = exit_of(command);
    assert!(!status.success());
    assert!(!stdout.contains("listening"), "{stdout}");
    assert_eq!(stderr.trim().lines().count(), 1, "one message: {stderr}");
    for name in [
        "DATABASE_URL",
        "SIDEREAL_DATABASE_URL",
        "SIDEREAL_PORT",
        "SIDEREAL_HOST_PORT",
    ] {
        assert!(stderr.contains(name), "{name}: {stderr}");
    }
    assert!(!stderr.contains("secret"), "{stderr}");
    assert!(!stderr.contains("5080"), "{stderr}");
    assert_eq!(tables(&db).await, 0);
}

#[tokio::test]
async fn each_old_name_is_refused_with_its_new_name() {
    let db = TestDatabase::new();
    for (old, new) in SPEC_RENAMES {
        let mut command = server(&db);
        command.env(old, "x");
        let (status, _, stderr) = exit_of(command);
        assert!(!status.success(), "{old}");
        let pair = format!("{old} is now {new}");
        assert!(stderr.contains(&pair), "{pair}: {stderr}");
    }
    assert_eq!(tables(&db).await, 0);
}

#[test]
fn an_empty_old_name_is_ignored() {
    let db = TestDatabase::new();
    let mut command = server(&db);
    command
        .env("SIDEREAL_HTTP_PORT", "0")
        .env("SIDEREAL_TRUSTED_PROXIES", "");
    let line = first_line(command);
    assert!(line.contains("sidereal-server listening on"), "{line}");
}
