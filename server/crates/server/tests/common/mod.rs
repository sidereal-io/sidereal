//! A throwaway web root with a secret beside it, and a throwaway
//! `sidereal.toml`, each removed when the test ends.
#![allow(dead_code)]
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

/// The eight override variables. A test's caller may export any of them.
pub const OVERRIDES: [&str; 8] = [
    "SIDEREAL_HTTP_PORT",
    "SIDEREAL_HTTP_WEB_ROOT",
    "SIDEREAL_HTTP_ALLOWED_ORIGINS",
    "SIDEREAL_HTTP_TRUSTED_PROXIES",
    "SIDEREAL_DATABASE_URL",
    "SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS",
    "SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS",
    "SIDEREAL_STORAGE_ROOT",
];

/// The eight names the server read before `sidereal.toml`. Removed too, so
/// a file that references one cannot pick up a caller's value.
pub const OLD_NAMES: [&str; 8] = [
    "DATABASE_URL",
    "WEB_ROOT",
    "STORAGE_ROOT",
    "PORT",
    "DATABASE_STARTUP_TIMEOUT_SECONDS",
    "DATABASE_MIGRATION_TIMEOUT_SECONDS",
    "SIDEREAL_TRUSTED_PROXIES",
    "SIDEREAL_ALLOWED_ORIGINS",
];

/// Where both binaries look without `--config`.
pub const DEFAULT_CONFIG: &str = "/etc/sidereal/sidereal.toml";

/// `value` as a TOML basic string, quotes included.
pub fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A command for `binary` with none of the override variables or old names
/// in its environment, and no `--config`.
pub fn clean_command(binary: &str) -> Command {
    let mut command = Command::new(binary);
    for name in OVERRIDES.iter().chain(&OLD_NAMES) {
        command.env_remove(name);
    }
    command
}

/// Fail, naming the path, when a file exists where the binaries look by
/// default: a test that starts a binary without `--config` would read it.
pub fn assert_no_default_config() {
    assert!(
        !Path::new(DEFAULT_CONFIG).exists(),
        "{DEFAULT_CONFIG} exists on this machine; the default-path tests need it absent"
    );
}

/// A `sidereal.toml` in its own temporary folder.
pub struct ConfigFile {
    folder: PathBuf,
    pub path: PathBuf,
}

static NEXT_CONFIG: AtomicU64 = AtomicU64::new(0);

impl ConfigFile {
    /// Write a file from `settings`, each a dotted key such as `http.port`
    /// and a TOML value such as `0` or the result of [`quote`].
    pub fn new(settings: &[(&str, &str)]) -> Self {
        let mut sections: Vec<(&str, Vec<String>)> = Vec::new();
        for (key, value) in settings {
            let (section, name) = key.split_once('.').expect("a dotted key");
            let line = format!("{name} = {value}");
            match sections.iter_mut().find(|(known, _)| *known == section) {
                Some((_, lines)) => lines.push(line),
                None => sections.push((section, vec![line])),
            }
        }
        let text: String = sections
            .iter()
            .map(|(section, lines)| format!("[{section}]\n{}\n", lines.join("\n")))
            .collect();
        Self::raw(&text)
    }

    /// A file that sets only `database.url` and `http.port = 0`.
    pub fn database(url: &str) -> Self {
        Self::new(&[("http.port", "0"), ("database.url", &quote(url))])
    }

    /// Write `text` as written, which need not be valid.
    pub fn raw(text: &str) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "config-{}-{}",
            std::process::id(),
            NEXT_CONFIG.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("sidereal.toml");
        std::fs::write(&path, text).unwrap();
        Self { folder, path }
    }

    /// The folder that holds the file, for other files a test needs.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// A [`clean_command`] for `binary` with `--config` naming this file.
    pub fn command(&self, binary: &str) -> Command {
        let mut command = clean_command(binary);
        command.arg("--config").arg(&self.path);
        command
    }
}

impl Drop for ConfigFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub const INDEX: &str = "<!doctype html><title>Sidereal</title>\
<link rel=\"stylesheet\" href=\"/assets/index-a1b2.css\">\
<script type=\"module\" src=\"/assets/index-c3d4.js\"></script>";
pub const SCRIPT: &str = "console.log('shell');";
pub const STYLES: &str = "body { margin: 0 }";
/// An asset page address: a lowercase Asset id under `/assets/`.
pub const ASSET_PAGE: &str = "/assets/0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091";
pub const FOLDER_INDEX: &str = "<!doctype html><title>folder index</title>";
pub const SECRET: &str = "distinctive-secret-outside-the-web-root";

pub struct WebRoot {
    parent: PathBuf,
    pub path: PathBuf,
}

impl WebRoot {
    /// `name` must be unique among the tests of one binary.
    pub fn new(name: &str) -> Self {
        let parent = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("web-root-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        let path = parent.join("web");
        std::fs::create_dir_all(path.join("assets")).unwrap();
        std::fs::write(parent.join("secret.txt"), SECRET).unwrap();
        std::fs::write(path.join("index.html"), INDEX).unwrap();
        std::fs::write(path.join("assets/app.js"), SCRIPT).unwrap();
        std::fs::write(path.join("assets/index-c3d4.js"), SCRIPT).unwrap();
        std::fs::write(path.join("assets/index-a1b2.css"), STYLES).unwrap();
        std::fs::write(path.join("assets/index.html"), FOLDER_INDEX).unwrap();
        std::fs::write(path.join("healthz"), "shadow").unwrap();
        std::fs::write(path.join("readyz"), "shadow").unwrap();
        Self { parent, path }
    }
}

impl Drop for WebRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.parent);
    }
}

/// A throwaway storage folder under the target tree, removed when the test
/// ends.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "storage-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
