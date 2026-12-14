//! The loader: turns the text of `sidereal.toml` into the eight checked
//! settings.
//!
//! The loader is pure. It takes the file's text and returns [`Settings`] or
//! a [`ConfigError`]. The checks that touch the filesystem or the database
//! client (resolving the web root and storage root, parsing `database.url`)
//! run after it, at start-up.
//!
//! No error text holds a value from the file: the `toml` crate's own error
//! text quotes the line it failed on, so it is never shown.
use super::{listed_origin, listed_proxy, AllowedOrigins, TrustedProxies};
use std::{
    fmt,
    path::{Path, PathBuf},
    time::Duration,
};

/// Where both binaries look for the config file when no `--config` is given.
pub const DEFAULT_PATH: &str = "/etc/sidereal/sidereal.toml";

/// One of the eight settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    HttpPort,
    HttpWebRoot,
    HttpAllowedOrigins,
    HttpTrustedProxies,
    DatabaseUrl,
    DatabaseStartupTimeout,
    DatabaseMigrationTimeout,
    StorageRoot,
}

/// The TOML type a setting must have in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Integer,
    String,
    List,
}

impl Key {
    pub const ALL: [Key; 8] = [
        Key::HttpPort,
        Key::HttpWebRoot,
        Key::HttpAllowedOrigins,
        Key::HttpTrustedProxies,
        Key::DatabaseUrl,
        Key::DatabaseStartupTimeout,
        Key::DatabaseMigrationTimeout,
        Key::StorageRoot,
    ];

    pub const SECTIONS: [&'static str; 3] = ["http", "database", "storage"];

    /// The section, such as `http`.
    pub fn section(self) -> &'static str {
        match self {
            Key::HttpPort
            | Key::HttpWebRoot
            | Key::HttpAllowedOrigins
            | Key::HttpTrustedProxies => "http",
            Key::DatabaseUrl | Key::DatabaseStartupTimeout | Key::DatabaseMigrationTimeout => {
                "database"
            }
            Key::StorageRoot => "storage",
        }
    }

    /// The key within its section, such as `port`.
    pub fn name(self) -> &'static str {
        match self {
            Key::HttpPort => "port",
            Key::HttpWebRoot => "web_root",
            Key::HttpAllowedOrigins => "allowed_origins",
            Key::HttpTrustedProxies => "trusted_proxies",
            Key::DatabaseUrl => "url",
            Key::DatabaseStartupTimeout => "startup_timeout_seconds",
            Key::DatabaseMigrationTimeout => "migration_timeout_seconds",
            Key::StorageRoot => "root",
        }
    }

    /// The one environment variable that overrides this setting.
    pub fn variable(self) -> &'static str {
        match self {
            Key::HttpPort => "SIDEREAL_HTTP_PORT",
            Key::HttpWebRoot => "SIDEREAL_HTTP_WEB_ROOT",
            Key::HttpAllowedOrigins => "SIDEREAL_HTTP_ALLOWED_ORIGINS",
            Key::HttpTrustedProxies => "SIDEREAL_HTTP_TRUSTED_PROXIES",
            Key::DatabaseUrl => "SIDEREAL_DATABASE_URL",
            Key::DatabaseStartupTimeout => "SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS",
            Key::DatabaseMigrationTimeout => "SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS",
            Key::StorageRoot => "SIDEREAL_STORAGE_ROOT",
        }
    }

    fn kind(self) -> Kind {
        match self {
            Key::HttpPort | Key::DatabaseStartupTimeout | Key::DatabaseMigrationTimeout => {
                Kind::Integer
            }
            Key::HttpAllowedOrigins | Key::HttpTrustedProxies => Kind::List,
            Key::HttpWebRoot | Key::DatabaseUrl | Key::StorageRoot => Kind::String,
        }
    }

    fn index(self) -> usize {
        Key::ALL.iter().position(|key| *key == self).unwrap_or(0)
    }

    /// What a valid value is, for error text. Never holds a value.
    fn expected(self) -> &'static str {
        match self {
            Key::HttpPort => "a whole number from 0 to 65535",
            Key::DatabaseStartupTimeout | Key::DatabaseMigrationTimeout => {
                "a whole number of at least 1"
            }
            Key::HttpAllowedOrigins => {
                "a list of http or https origins, each a scheme and host with an optional \
                 port, and no path, trailing slash, wildcard or user name"
            }
            Key::HttpTrustedProxies => "a list of IPv4 or IPv6 addresses and CIDR ranges",
            Key::HttpWebRoot | Key::DatabaseUrl | Key::StorageRoot => "text",
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.section(), self.name())
    }
}

/// The database settings, before `database.url` is parsed.
#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseSettings {
    /// Absent when neither the file nor the environment sets it.
    pub url: Option<String>,
    pub startup_timeout: Duration,
    pub migration_timeout: Duration,
}

impl fmt::Debug for DatabaseSettings {
    // The URL may hold a password.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseSettings")
            .field("url", &self.url.as_ref().map(|_| "<redacted>"))
            .field("startup_timeout", &self.startup_timeout)
            .field("migration_timeout", &self.migration_timeout)
            .finish()
    }
}

/// The eight settings after the loader's checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub port: u16,
    /// `None` when unset or empty: the server serves no web shell files.
    pub web_root: Option<PathBuf>,
    pub allowed_origins: AllowedOrigins,
    pub trusted_proxies: TrustedProxies,
    pub database: DatabaseSettings,
    /// `None` when unset: the server runs without managed storage. An empty
    /// value is kept, so the storage check refuses it.
    pub storage_root: Option<PathBuf>,
}

/// Why the config file cannot be used. The text names the file, the setting
/// or the line and column, and never a value from the file.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigError {
    file: PathBuf,
    problem: Problem,
}

#[derive(Debug, PartialEq, Eq)]
enum Problem {
    /// Not valid TOML. Line and column count from 1.
    Syntax(Option<(usize, usize)>),
    UnknownSection(String),
    UnknownKey(String),
    NotSection(String),
    WrongType(Key),
    OutOfRange(Key),
    ListItem(Key),
}

impl ConfigError {
    fn new(file: &Path, problem: Problem) -> Self {
        Self {
            file: file.to_owned(),
            problem,
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let file = self.file.display();
        match &self.problem {
            Problem::Syntax(Some((line, column))) => {
                write!(f, "{file}: not valid TOML at line {line}, column {column}")
            }
            Problem::Syntax(None) => write!(f, "{file}: not valid TOML"),
            Problem::UnknownSection(name) => write!(f, "{file}: unknown section {name}"),
            Problem::UnknownKey(name) => write!(f, "{file}: unknown key {name}"),
            Problem::NotSection(name) => write!(f, "{file}: {name} must be a section"),
            Problem::WrongType(key) => {
                let kind = match key.kind() {
                    Kind::Integer => "a whole number",
                    Kind::String => "a string",
                    Kind::List => "an array of strings",
                };
                write!(f, "{file}: {key} must be {kind}")
            }
            Problem::OutOfRange(key) | Problem::ListItem(key) => {
                write!(f, "{file}: {key} must be {}", key.expected())
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// A value as the file wrote it, after its type is checked.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Raw {
    Integer(i64),
    String(String),
    List(Vec<String>),
}

impl Settings {
    /// Load the settings from the text of the config file at `file`.
    ///
    /// Fails on invalid TOML, an unknown section or key, a wrong type and an
    /// out-of-range number or a malformed list item. `file` is used only to
    /// name the file in errors.
    pub fn load(file: &Path, text: &str) -> Result<Self, ConfigError> {
        let raw = parse(file, text)?;
        let value = |key: Key| raw[key.index()].clone();
        Ok(Self {
            port: port(file, value(Key::HttpPort))?,
            web_root: string(value(Key::HttpWebRoot))
                .filter(|path| !path.is_empty())
                .map(PathBuf::from),
            allowed_origins: list(
                file,
                Key::HttpAllowedOrigins,
                value(Key::HttpAllowedOrigins),
            )?
            .iter()
            .map(|item| listed_origin(item.trim()))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| ConfigError::new(file, Problem::ListItem(Key::HttpAllowedOrigins)))?
            .into(),
            trusted_proxies: list(
                file,
                Key::HttpTrustedProxies,
                value(Key::HttpTrustedProxies),
            )?
            .iter()
            .map(|item| listed_proxy(item.trim()))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| ConfigError::new(file, Problem::ListItem(Key::HttpTrustedProxies)))?
            .into(),
            database: database(file, &raw)?,
            storage_root: string(value(Key::StorageRoot)).map(PathBuf::from),
        })
    }
}

fn database(file: &Path, raw: &[Option<Raw>; 8]) -> Result<DatabaseSettings, ConfigError> {
    let value = |key: Key| raw[key.index()].clone();
    Ok(DatabaseSettings {
        url: string(value(Key::DatabaseUrl)),
        startup_timeout: timeout(
            file,
            Key::DatabaseStartupTimeout,
            value(Key::DatabaseStartupTimeout),
        )?,
        migration_timeout: timeout(
            file,
            Key::DatabaseMigrationTimeout,
            value(Key::DatabaseMigrationTimeout),
        )?,
    })
}

fn string(value: Option<Raw>) -> Option<String> {
    match value {
        Some(Raw::String(value)) => Some(value),
        _ => None,
    }
}

fn list(file: &Path, key: Key, value: Option<Raw>) -> Result<Vec<String>, ConfigError> {
    match value {
        None => Ok(Vec::new()),
        Some(Raw::List(items)) => Ok(items),
        Some(_) => Err(ConfigError::new(file, Problem::WrongType(key))),
    }
}

fn port(file: &Path, value: Option<Raw>) -> Result<u16, ConfigError> {
    match value {
        None => Ok(5000),
        Some(Raw::Integer(value)) => u16::try_from(value)
            .map_err(|_| ConfigError::new(file, Problem::OutOfRange(Key::HttpPort))),
        Some(_) => Err(ConfigError::new(file, Problem::WrongType(Key::HttpPort))),
    }
}

fn timeout(file: &Path, key: Key, value: Option<Raw>) -> Result<Duration, ConfigError> {
    match value {
        None => Ok(Duration::from_secs(30)),
        Some(Raw::Integer(value)) => u64::try_from(value)
            .ok()
            .filter(|seconds| *seconds >= 1)
            .map(Duration::from_secs)
            .ok_or_else(|| ConfigError::new(file, Problem::OutOfRange(key))),
        Some(_) => Err(ConfigError::new(file, Problem::WrongType(key))),
    }
}

/// Parse the file and check every section, key and type. Returns each
/// setting's raw value, in [`Key::ALL`] order.
fn parse(file: &Path, text: &str) -> Result<[Option<Raw>; 8], ConfigError> {
    let table: toml::Table = text.parse().map_err(|error: toml::de::Error| {
        ConfigError::new(
            file,
            Problem::Syntax(error.span().map(|span| position(text, span.start))),
        )
    })?;
    let mut raw: [Option<Raw>; 8] = Default::default();
    for (section, value) in &table {
        if !Key::SECTIONS.contains(&section.as_str()) {
            return Err(ConfigError::new(
                file,
                if value.is_table() {
                    Problem::UnknownSection(section.clone())
                } else {
                    Problem::UnknownKey(section.clone())
                },
            ));
        }
        let toml::Value::Table(keys) = value else {
            return Err(ConfigError::new(file, Problem::NotSection(section.clone())));
        };
        for (name, value) in keys {
            let Some(key) = Key::ALL
                .into_iter()
                .find(|key| key.section() == section && key.name() == name)
            else {
                return Err(ConfigError::new(
                    file,
                    Problem::UnknownKey(format!("{section}.{name}")),
                ));
            };
            let wrong = || ConfigError::new(file, Problem::WrongType(key));
            raw[key.index()] = Some(match (key.kind(), value) {
                (Kind::Integer, toml::Value::Integer(value)) => Raw::Integer(*value),
                (Kind::String, toml::Value::String(value)) => Raw::String(value.clone()),
                (Kind::List, toml::Value::Array(items)) => Raw::List(
                    items
                        .iter()
                        .map(|item| item.as_str().map(str::to_owned))
                        .collect::<Option<_>>()
                        .ok_or_else(wrong)?,
                ),
                _ => return Err(wrong()),
            });
        }
    }
    Ok(raw)
}

/// The line and column, counted from 1, of the byte at `offset`.
fn position(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..text.floor_char_boundary(offset.min(text.len()))];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |last| last.chars().count())
        + 1;
    (line, column)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "/etc/sidereal/sidereal.toml";

    fn load(text: &str) -> Result<Settings, ConfigError> {
        Settings::load(Path::new(FILE), text)
    }

    fn error(text: &str) -> String {
        load(text).unwrap_err().to_string()
    }

    #[test]
    fn an_empty_file_gives_every_default() {
        let settings = load("").unwrap();
        assert_eq!(settings.port, 5000);
        assert_eq!(settings.web_root, None);
        assert_eq!(settings.allowed_origins, AllowedOrigins::default());
        assert_eq!(settings.trusted_proxies, TrustedProxies::default());
        assert_eq!(settings.database.url, None);
        assert_eq!(settings.database.startup_timeout, Duration::from_secs(30));
        assert_eq!(settings.database.migration_timeout, Duration::from_secs(30));
        assert_eq!(settings.storage_root, None);
    }

    #[test]
    fn every_setting_is_read_from_its_section() {
        let settings = load(
            r#"
            [http]
            port = 0
            web_root = "/usr/share/sidereal/web"
            allowed_origins = ["https://photos.example", " http://localhost:5173 "]
            trusted_proxies = ["172.18.0.1", "10.0.0.0/8"]

            [database]
            url = "postgres://sidereal@db/sidereal"
            startup_timeout_seconds = 1
            migration_timeout_seconds = 600

            [storage]
            root = "/var/lib/sidereal/storage"
            "#,
        )
        .unwrap();
        assert_eq!(settings.port, 0);
        assert_eq!(
            settings.web_root,
            Some(PathBuf::from("/usr/share/sidereal/web"))
        );
        assert!(settings
            .allowed_origins
            .admit("http://localhost:5173", None));
        assert!(settings
            .allowed_origins
            .admit("https://photos.example", None));
        assert!(settings
            .trusted_proxies
            .contains("10.1.2.3".parse().unwrap()));
        assert!(settings
            .trusted_proxies
            .contains("172.18.0.1".parse().unwrap()));
        assert!(!settings
            .trusted_proxies
            .contains("192.168.1.1".parse().unwrap()));
        assert_eq!(
            settings.database.url.as_deref(),
            Some("postgres://sidereal@db/sidereal")
        );
        assert_eq!(settings.database.startup_timeout, Duration::from_secs(1));
        assert_eq!(
            settings.database.migration_timeout,
            Duration::from_secs(600)
        );
        assert_eq!(
            settings.storage_root,
            Some(PathBuf::from("/var/lib/sidereal/storage"))
        );
    }

    #[test]
    fn an_empty_web_root_serves_nothing_but_an_empty_storage_root_is_kept() {
        let settings = load("[http]\nweb_root = \"\"\n[storage]\nroot = \"\"\n").unwrap();
        assert_eq!(settings.web_root, None);
        assert_eq!(settings.storage_root, Some(PathBuf::new()));
    }

    #[test]
    fn an_unknown_key_is_named_without_its_value() {
        let message = error("[http]\ntrusted_proxy = [\"198.51.100.77\"]\n");
        assert!(message.contains("http.trusted_proxy"), "{message}");
        assert!(message.contains(FILE), "{message}");
        assert!(!message.contains("198.51.100.77"), "{message}");
    }

    #[test]
    fn an_unknown_section_is_named() {
        let message =
            error("[database]\nurl = \"postgres://db/x\"\n[logging]\nlevel = \"debug\"\n");
        assert!(message.contains("logging"), "{message}");
        assert!(!message.contains("debug"), "{message}");
    }

    #[test]
    fn a_top_level_key_or_a_section_that_is_not_a_table_is_refused() {
        let message = error("port = 5000\n");
        assert!(message.contains("unknown key port"), "{message}");
        let message = error("http = \"distinctive-value\"\n");
        assert!(message.contains("http"), "{message}");
        assert!(!message.contains("distinctive-value"), "{message}");
        let message = error("[http.extra]\nx = 1\n");
        assert!(message.contains("http.extra"), "{message}");
    }

    #[test]
    fn a_wrong_type_names_the_setting_without_its_value() {
        for (text, key) in [
            ("[http]\nport = \"5000\"\n", "http.port"),
            ("[http]\nport = 5000.0\n", "http.port"),
            ("[http]\nweb_root = 5\n", "http.web_root"),
            (
                "[http]\ntrusted_proxies = \"172.18.0.1\"\n",
                "http.trusted_proxies",
            ),
            (
                "[http]\nallowed_origins = [\"https://a.example\", 5]\n",
                "http.allowed_origins",
            ),
            (
                "[database]\nurl = [\"postgres://u:distinctive@db/x\"]\n",
                "database.url",
            ),
            (
                "[database]\nstartup_timeout_seconds = \"30\"\n",
                "database.startup_timeout_seconds",
            ),
            (
                "[database]\nmigration_timeout_seconds = true\n",
                "database.migration_timeout_seconds",
            ),
            ("[storage]\nroot = { path = \"/srv\" }\n", "storage.root"),
        ] {
            let message = error(text);
            assert!(message.contains(key), "{text}: {message}");
            assert!(message.contains(FILE), "{text}: {message}");
            assert!(!message.contains("5000"), "{text}: {message}");
            assert!(!message.contains("172.18.0.1"), "{text}: {message}");
            assert!(!message.contains("distinctive"), "{text}: {message}");
        }
    }

    #[test]
    fn invalid_toml_names_the_line_and_never_the_line_itself() {
        let message =
            error("[database]\nurl = \"postgres://u:hunter2secret@db/sidereal\n[http]\nport = 0\n");
        assert!(message.contains(FILE), "{message}");
        assert!(message.contains("line 2"), "{message}");
        assert!(!message.contains("hunter2secret"), "{message}");
    }

    #[test]
    fn a_duplicate_key_is_invalid_toml_without_its_value() {
        let message = error("[http]\nport = 1\nport = 2345\n");
        assert!(message.contains("line 3"), "{message}");
        assert!(!message.contains("2345"), "{message}");
    }

    #[test]
    fn ranges_are_checked() {
        for (text, key) in [
            ("[http]\nport = 65536\n", "http.port"),
            ("[http]\nport = -1\n", "http.port"),
            (
                "[database]\nstartup_timeout_seconds = 0\n",
                "database.startup_timeout_seconds",
            ),
            (
                "[database]\nmigration_timeout_seconds = -5\n",
                "database.migration_timeout_seconds",
            ),
        ] {
            let message = error(text);
            assert!(message.contains(key), "{text}: {message}");
            assert!(!message.contains("65536"), "{text}: {message}");
        }
        assert_eq!(load("[http]\nport = 65535\n").unwrap().port, 65535);
    }

    #[test]
    fn a_malformed_list_item_names_the_setting_without_the_item() {
        for (text, key) in [
            (
                "[http]\ntrusted_proxies = [\"proxy.distinctive.example\"]\n",
                "http.trusted_proxies",
            ),
            ("[http]\ntrusted_proxies = [\"\"]\n", "http.trusted_proxies"),
            (
                "[http]\nallowed_origins = [\"https://distinctive.example/path\"]\n",
                "http.allowed_origins",
            ),
            ("[http]\nallowed_origins = [\"\"]\n", "http.allowed_origins"),
        ] {
            let message = error(text);
            assert!(message.contains(key), "{text}: {message}");
            assert!(!message.contains("distinctive"), "{text}: {message}");
        }
    }

    #[test]
    fn the_database_url_is_never_debug_printed() {
        let settings = load("[database]\nurl = \"postgres://u:hunter2secret@db/x\"\n").unwrap();
        assert!(!format!("{settings:?}").contains("hunter2secret"));
    }
}
