//! Every setting the server and `siderealctl` read, by name.
//!
//! Names follow `SIDEREAL_<SECTION>_<NAME>` (ADR-021). Code reads a setting
//! only through these constants, so the readers and the error text cannot
//! drift apart.

/// The port the HTTP listener binds; default 5000.
pub const HTTP_PORT: &str = "SIDEREAL_HTTP_PORT";
/// The folder of built web shell files; unset serves none.
pub const HTTP_WEB_ROOT: &str = "SIDEREAL_HTTP_WEB_ROOT";
/// Origins allowed beyond the request's own.
pub const HTTP_ALLOWED_ORIGINS: &str = "SIDEREAL_HTTP_ALLOWED_ORIGINS";
/// Peers whose forwarded headers the server believes.
pub const HTTP_TRUSTED_PROXIES: &str = "SIDEREAL_HTTP_TRUSTED_PROXIES";
/// The PostgreSQL URL; required.
pub const DATABASE_URL: &str = "SIDEREAL_DATABASE_URL";
/// Seconds to wait for the database at start.
pub const DATABASE_STARTUP_TIMEOUT_SECONDS: &str = "SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS";
/// Seconds to wait for migrations at start.
pub const DATABASE_MIGRATION_TIMEOUT_SECONDS: &str = "SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS";
/// The managed storage folder; unset runs database-only.
pub const STORAGE_ROOT: &str = "SIDEREAL_STORAGE_ROOT";

/// Every setting above, in the order the guide lists them.
pub const ALL: [&str; 8] = [
    HTTP_PORT,
    HTTP_WEB_ROOT,
    HTTP_ALLOWED_ORIGINS,
    HTTP_TRUSTED_PROXIES,
    DATABASE_URL,
    DATABASE_STARTUP_TIMEOUT_SECONDS,
    DATABASE_MIGRATION_TIMEOUT_SECONDS,
    STORAGE_ROOT,
];

/// Each name from before the scheme, beside the name that replaced it. The
/// last five were Compose host names; Compose passes them in as presence
/// markers so the server can refuse them.
pub const OLD_NAMES: [(&str, &str); 13] = [
    ("PORT", HTTP_PORT),
    ("WEB_ROOT", HTTP_WEB_ROOT),
    ("SIDEREAL_ALLOWED_ORIGINS", HTTP_ALLOWED_ORIGINS),
    ("SIDEREAL_TRUSTED_PROXIES", HTTP_TRUSTED_PROXIES),
    ("DATABASE_URL", DATABASE_URL),
    (
        "DATABASE_STARTUP_TIMEOUT_SECONDS",
        DATABASE_STARTUP_TIMEOUT_SECONDS,
    ),
    (
        "DATABASE_MIGRATION_TIMEOUT_SECONDS",
        DATABASE_MIGRATION_TIMEOUT_SECONDS,
    ),
    ("STORAGE_ROOT", STORAGE_ROOT),
    ("SIDEREAL_PORT", "SIDEREAL_HOST_PORT"),
    ("SIDEREAL_BIND_ADDRESS", "SIDEREAL_HOST_BIND_ADDRESS"),
    ("SIDEREAL_STORAGE_PATH", "SIDEREAL_HOST_STORAGE_PATH"),
    ("SIDEREAL_DATABASE_PATH", "SIDEREAL_HOST_DATABASE_PATH"),
    (
        "SIDEREAL_DATABASE_TLS_PATH",
        "SIDEREAL_HOST_DATABASE_TLS_PATH",
    ),
];

/// The old names that are still set, each with its new name. The text
/// never holds a value, which may be a password or a private path.
#[derive(Debug, PartialEq, Eq)]
pub struct OldNames(Vec<(&'static str, &'static str)>);

impl std::fmt::Display for OldNames {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "these settings were renamed; rename each one in .env or the environment, then restart:",
        )?;
        for (index, (old, new)) in self.0.iter().enumerate() {
            let separator = if index == 0 { " " } else { ", " };
            write!(f, "{separator}{old} is now {new}")?;
        }
        Ok(())
    }
}

impl std::error::Error for OldNames {}

/// Refuse every old name that `env` finds with a nonempty value, in one
/// error. An empty value is ignored, as an unset name is. Call this before
/// reading any setting.
pub fn refuse_old_names(env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<(), OldNames> {
    let set: Vec<_> = OLD_NAMES
        .into_iter()
        .filter(|(old, _)| env(old).is_some_and(|value| !value.is_empty()))
        .collect();
    if set.is_empty() {
        Ok(())
    } else {
        Err(OldNames(set))
    }
}
