//! Black-box tests of the setting names: the real `sidereal-server` binary
//! started with a chosen environment (spec: settings).
use sqlx::ConnectOptions;
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::{mpsc, Mutex},
    time::Duration,
};

#[path = "../../core/src/database/test_support.rs"]
mod test_support;
use test_support::TestDatabase;

mod common;
use common::WithoutOldNames;

/// The tests that bind a fixed port take turns.
static FIXED_PORT: Mutex<()> = Mutex::new(());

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

#[test]
fn the_port_setting_moves_the_listener() {
    let _turn = FIXED_PORT.lock().unwrap_or_else(|e| e.into_inner());
    let db = TestDatabase::new();
    let mut command = server(&db);
    command.env("SIDEREAL_HTTP_PORT", "5901");
    let line = first_line(command);
    assert!(
        line.contains("sidereal-server listening on 0.0.0.0:5901"),
        "{line}"
    );
}

#[test]
fn the_port_setting_is_unset() {
    let _turn = FIXED_PORT.lock().unwrap_or_else(|e| e.into_inner());
    let db = TestDatabase::new();
    let line = first_line(server(&db));
    assert!(
        line.contains("sidereal-server listening on 0.0.0.0:5000"),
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
