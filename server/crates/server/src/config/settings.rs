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
    ffi::OsString,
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

impl Key {
    /// What a valid override value is, for error text.
    fn expected_override(self) -> &'static str {
        match self {
            Key::HttpAllowedOrigins => {
                "a comma-separated list of http or https origins, each a scheme and host \
                 with an optional port, and no path, trailing slash, wildcard or user name"
            }
            Key::HttpTrustedProxies => {
                "a comma-separated list of IPv4 or IPv6 addresses and CIDR ranges"
            }
            _ => self.expected(),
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
    /// The override variables the loader used, never their values.
    pub overrides: Vec<&'static str>,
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
    /// `${` with no closing `}`, or a name that is empty or holds another
    /// character.
    Malformed(Key),
    MissingVariable(Key, String),
    VariableNotText(Key, String),
    RelativePath(Key, PathBuf),
    File(Key, PathBuf, ReadError),
    /// An override variable whose value cannot be used.
    Override(Key),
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
            Problem::Malformed(key) => write!(
                f,
                "{file}: {key} holds a malformed reference: write ${{NAME}} for an \
                 environment variable, ${{file:/absolute/path}} for a file, or $${{ for a \
                 literal ${{"
            ),
            Problem::MissingVariable(key, name) => write!(
                f,
                "{file}: {key} references environment variable {name}, which is not set"
            ),
            Problem::VariableNotText(key, name) => write!(
                f,
                "{file}: {key} references environment variable {name}, which is not text"
            ),
            Problem::RelativePath(key, path) => write!(
                f,
                "{file}: {key} references file {}, which is not an absolute path",
                path.display()
            ),
            Problem::Override(key) => write!(
                f,
                "environment variable {} must be {}",
                key.variable(),
                key.expected_override()
            ),
            Problem::File(key, path, error) => write!(
                f,
                "{file}: {key} references file {}, which {error}",
                path.display()
            ),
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

/// Looks up an environment variable. `None` means not present.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<OsString>;

/// Reads a file that a `${file:...}` reference names. Production code passes
/// [`read_reference`].
pub type ReadFile<'a> = &'a dyn Fn(&Path) -> Result<Vec<u8>, ReadError>;

/// The most a `${file:...}` reference may hold.
pub const REFERENCE_LIMIT: u64 = 64 * 1024;

/// Why a file could not be read. Never holds the file's contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    Missing,
    Unreadable,
    NotRegular,
    TooLarge,
    NotText,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Missing => "does not exist",
            Self::Unreadable => "cannot be read",
            Self::NotRegular => "is not a regular file",
            Self::TooLarge => "is larger than 64 KiB",
            Self::NotText => "is not UTF-8 text",
        })
    }
}

/// Open `path` and read it, refusing anything that is not a regular file
/// once symbolic links are followed. The file is opened without blocking,
/// so a named pipe with no writer is refused at once instead of holding up
/// start-up. With a `limit`, at most `limit` and one more byte are read, and
/// a larger file is refused.
pub fn read_regular_file(path: &Path, limit: Option<u64>) -> Result<Vec<u8>, ReadError> {
    use std::{io::Read, os::unix::fs::OpenOptionsExt};
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => ReadError::Missing,
            _ => ReadError::Unreadable,
        })?;
    let metadata = file.metadata().map_err(|_| ReadError::Unreadable)?;
    if !metadata.is_file() {
        return Err(ReadError::NotRegular);
    }
    let mut bytes = Vec::new();
    match limit {
        Some(limit) => {
            file.take(limit + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| ReadError::Unreadable)?;
            if bytes.len() as u64 > limit {
                return Err(ReadError::TooLarge);
            }
        }
        None => {
            (&file)
                .read_to_end(&mut bytes)
                .map_err(|_| ReadError::Unreadable)?;
        }
    }
    Ok(bytes)
}

/// The production reader for `${file:...}` references.
pub fn read_reference(path: &Path) -> Result<Vec<u8>, ReadError> {
    read_regular_file(path, Some(REFERENCE_LIMIT))
}

impl Settings {
    /// Load the settings from the text of the config file at `file`.
    ///
    /// Each of the eight override variables that is present, even empty,
    /// replaces the file's value for its setting, and the file's references
    /// for that setting are not read. Then the references in every string
    /// from the file are expanded, and each value is checked. Fails on
    /// invalid TOML, an unknown section or key, a wrong type in the file
    /// (even when an override sets that setting), a reference that cannot be
    /// expanded, an invalid override, an out-of-range number and a malformed
    /// list item. `file` is used only to name the file in errors.
    pub fn load(file: &Path, text: &str, env: Env, read: ReadFile) -> Result<Self, ConfigError> {
        let loader = Loader::new(file, text, env, read, &Key::ALL)?;
        Ok(Self {
            port: loader.port()?,
            web_root: loader
                .string(Key::HttpWebRoot)?
                .filter(|path| !path.is_empty())
                .map(PathBuf::from),
            allowed_origins: loader.list(Key::HttpAllowedOrigins, listed_origin)?.into(),
            trusted_proxies: loader.list(Key::HttpTrustedProxies, listed_proxy)?.into(),
            database: loader.database()?,
            storage_root: loader.string(Key::StorageRoot)?.map(PathBuf::from),
            overrides: loader.overrides(),
        })
    }

    /// Load only the database settings, for `siderealctl`.
    ///
    /// Parses and checks the whole file like [`Settings::load`], so invalid
    /// TOML, an unknown key and a wrong type stop it with the same errors.
    /// It reads the overrides and expands references only for the three
    /// `database` settings, so a broken `storage.root` or web root, or an
    /// unreadable reference in one, cannot block an admin password reset.
    pub fn load_database(
        file: &Path,
        text: &str,
        env: Env,
        read: ReadFile,
    ) -> Result<DatabaseSettings, ConfigError> {
        let database = [
            Key::DatabaseUrl,
            Key::DatabaseStartupTimeout,
            Key::DatabaseMigrationTimeout,
        ];
        Loader::new(file, text, env, read, &database)?.database()
    }
}

/// A setting's value before its checks: from the file, after its type is
/// checked, or from its override variable, as written.
enum Value {
    File(Raw),
    Override(OsString),
}

struct Loader<'a> {
    file: &'a Path,
    env: Env<'a>,
    read: ReadFile<'a>,
    values: [Option<Value>; 8],
}

impl<'a> Loader<'a> {
    /// Parse the file, then take each of `keys` from its override variable
    /// when one is present, or else from the file.
    fn new(
        file: &'a Path,
        text: &str,
        env: Env<'a>,
        read: ReadFile<'a>,
        keys: &[Key],
    ) -> Result<Self, ConfigError> {
        let raw = parse(file, text)?;
        let mut values: [Option<Value>; 8] = Default::default();
        for (key, raw) in Key::ALL.into_iter().zip(raw) {
            if !keys.contains(&key) {
                continue;
            }
            values[key.index()] = match env(key.variable()) {
                Some(value) => Some(Value::Override(value)),
                None => raw.map(Value::File),
            };
        }
        Ok(Self {
            file,
            env,
            read,
            values,
        })
    }
}

impl Loader<'_> {
    fn error(&self, problem: Problem) -> ConfigError {
        ConfigError::new(self.file, problem)
    }

    /// The override variables in use, in [`Key::ALL`] order.
    fn overrides(&self) -> Vec<&'static str> {
        Key::ALL
            .into_iter()
            .filter(|key| matches!(self.values[key.index()], Some(Value::Override(_))))
            .map(Key::variable)
            .collect()
    }

    fn database(&self) -> Result<DatabaseSettings, ConfigError> {
        Ok(DatabaseSettings {
            url: self.string(Key::DatabaseUrl)?,
            startup_timeout: self.timeout(Key::DatabaseStartupTimeout)?,
            migration_timeout: self.timeout(Key::DatabaseMigrationTimeout)?,
        })
    }

    /// An override's value as text. Never expanded.
    fn text(&self, key: Key, value: &OsString) -> Result<String, ConfigError> {
        value
            .clone()
            .into_string()
            .map_err(|_| self.error(Problem::Override(key)))
    }

    fn string(&self, key: Key) -> Result<Option<String>, ConfigError> {
        match &self.values[key.index()] {
            Some(Value::File(Raw::String(text))) => self.expand(key, text).map(Some),
            Some(Value::Override(value)) => self.text(key, value).map(Some),
            _ => Ok(None),
        }
    }

    fn list<T>(&self, key: Key, check: fn(&str) -> Option<T>) -> Result<Vec<T>, ConfigError> {
        match &self.values[key.index()] {
            Some(Value::File(Raw::List(items))) => items
                .iter()
                .map(|item| {
                    let item = self.expand(key, item)?;
                    check(item.trim()).ok_or_else(|| self.error(Problem::ListItem(key)))
                })
                .collect(),
            Some(Value::Override(value)) => {
                let value = self.text(key, value)?;
                if value.trim().is_empty() {
                    return Ok(Vec::new());
                }
                value
                    .split(',')
                    .map(|item| {
                        check(item.trim()).ok_or_else(|| self.error(Problem::Override(key)))
                    })
                    .collect()
            }
            _ => Ok(Vec::new()),
        }
    }

    /// A whole number from the file, or an override of decimal digits only,
    /// checked by `range`.
    fn number<T>(
        &self,
        key: Key,
        default: T,
        range: fn(i64) -> Option<T>,
    ) -> Result<T, ConfigError> {
        match &self.values[key.index()] {
            Some(Value::File(Raw::Integer(value))) => {
                range(*value).ok_or_else(|| self.error(Problem::OutOfRange(key)))
            }
            Some(Value::Override(value)) => {
                let value = self.text(key, value)?;
                Some(value.as_str())
                    .filter(|digits| {
                        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
                    })
                    .and_then(|digits| digits.parse::<i64>().ok())
                    .and_then(range)
                    .ok_or_else(|| self.error(Problem::Override(key)))
            }
            _ => Ok(default),
        }
    }

    fn port(&self) -> Result<u16, ConfigError> {
        self.number(Key::HttpPort, 5000, |value| u16::try_from(value).ok())
    }

    fn timeout(&self, key: Key) -> Result<Duration, ConfigError> {
        self.number(key, Duration::from_secs(30), |value| {
            u64::try_from(value)
                .ok()
                .filter(|seconds| *seconds >= 1)
                .map(Duration::from_secs)
        })
    }

    /// Replace each `${NAME}` and `${file:/path}` in `text`, and each `$${`
    /// with `${`. A replacement is never searched again.
    fn expand(&self, key: Key, text: &str) -> Result<String, ConfigError> {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('$') {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some(after) = rest.strip_prefix("$${") {
                out.push_str("${");
                rest = after;
            } else if let Some(after) = rest.strip_prefix("${") {
                let Some(end) = after.find('}') else {
                    return Err(self.error(Problem::Malformed(key)));
                };
                out.push_str(&self.reference(key, &after[..end])?);
                rest = &after[end + 1..];
            } else {
                out.push('$');
                rest = &rest[1..];
            }
        }
        out.push_str(rest);
        Ok(out)
    }

    /// The value of one reference, the text between `${` and `}`.
    fn reference(&self, key: Key, inner: &str) -> Result<String, ConfigError> {
        if let Some(path) = inner.strip_prefix("file:") {
            let path = Path::new(path);
            if !path.is_absolute() {
                return Err(self.error(Problem::RelativePath(key, path.to_owned())));
            }
            let file_error = |error| self.error(Problem::File(key, path.to_owned(), error));
            let mut bytes = (self.read)(path).map_err(file_error)?;
            if bytes.ends_with(b"\r\n") {
                bytes.truncate(bytes.len() - 2);
            } else if bytes.ends_with(b"\n") {
                bytes.pop();
            }
            return String::from_utf8(bytes).map_err(|_| file_error(ReadError::NotText));
        }
        let mut chars = inner.chars();
        let valid = chars
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(self.error(Problem::Malformed(key)));
        }
        match (self.env)(inner) {
            None => Err(self.error(Problem::MissingVariable(key, inner.to_owned()))),
            Some(value) => value
                .into_string()
                .map_err(|_| self.error(Problem::VariableNotText(key, inner.to_owned()))),
        }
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

    fn no_env(_: &str) -> Option<OsString> {
        None
    }

    fn no_files(_: &Path) -> Result<Vec<u8>, ReadError> {
        Err(ReadError::Missing)
    }

    fn load(text: &str) -> Result<Settings, ConfigError> {
        Settings::load(Path::new(FILE), text, &no_env, &no_files)
    }

    /// Load with the environment `vars` and the files `files`.
    fn load_with(
        text: &str,
        vars: &[(&str, &str)],
        files: &[(&str, Result<&[u8], ReadError>)],
    ) -> Result<Settings, ConfigError> {
        let env = |name: &str| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        };
        let read = |path: &Path| {
            files
                .iter()
                .find(|(name, _)| Path::new(name) == path)
                .map_or(Err(ReadError::Missing), |(_, result)| match result {
                    Ok(bytes) => Ok(bytes.to_vec()),
                    Err(error) => Err(error.clone()),
                })
        };
        Settings::load(Path::new(FILE), text, &env, &read)
    }

    fn url(settings: Settings) -> String {
        settings.database.url.unwrap()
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

    #[test]
    fn a_variable_reference_is_replaced_inside_a_string() {
        let settings = load_with(
            "[database]\nurl = \"postgres://sidereal:${POSTGRES_PASSWORD}@db:5432/sidereal?sslmode=disable\"\n",
            &[("POSTGRES_PASSWORD", "s3cret")],
            &[],
        )
        .unwrap();
        assert_eq!(
            url(settings),
            "postgres://sidereal:s3cret@db:5432/sidereal?sslmode=disable"
        );
    }

    #[test]
    fn an_empty_variable_gives_an_empty_string() {
        let settings =
            load_with("[database]\nurl = \"a${EMPTY}b\"\n", &[("EMPTY", "")], &[]).unwrap();
        assert_eq!(url(settings), "ab");
    }

    #[test]
    fn a_missing_variable_names_the_setting_and_the_variable() {
        let message = load_with(
            "[database]\nurl = \"postgres://sidereal:${POSTGRES_PASSWORD}@db/sidereal\"\n",
            &[],
            &[],
        )
        .unwrap_err()
        .to_string();
        assert!(message.contains("database.url"), "{message}");
        assert!(message.contains("POSTGRES_PASSWORD"), "{message}");
        assert!(!message.contains("postgres://"), "{message}");
    }

    #[test]
    fn list_items_are_expanded() {
        let settings = load_with(
            "[http]\ntrusted_proxies = [\"${PROXY}\", \"10.0.0.0/8\"]\n",
            &[("PROXY", "172.18.0.1")],
            &[],
        )
        .unwrap();
        assert!(settings
            .trusted_proxies
            .contains("172.18.0.1".parse().unwrap()));
        let message = load_with("[http]\nallowed_origins = [\"${ORIGIN}\"]\n", &[], &[])
            .unwrap_err()
            .to_string();
        assert!(message.contains("http.allowed_origins"), "{message}");
        assert!(message.contains("ORIGIN"), "{message}");
    }

    #[test]
    fn a_file_reference_is_read_and_loses_one_trailing_line_ending() {
        for (contents, expected) in [
            (&b"postgres://u:p@db/x\n"[..], "postgres://u:p@db/x"),
            (b"postgres://u:p@db/x\r\n", "postgres://u:p@db/x"),
            (b"postgres://u:p@db/x\n\n", "postgres://u:p@db/x\n"),
            (b"postgres://u:p@db/x", "postgres://u:p@db/x"),
        ] {
            let settings = load_with(
                "[database]\nurl = \"${file:/run/secrets/db_url}\"\n",
                &[],
                &[("/run/secrets/db_url", Ok(contents))],
            )
            .unwrap();
            assert_eq!(url(settings), expected);
        }
    }

    #[test]
    fn a_file_that_cannot_be_used_names_the_setting_and_the_path_but_not_its_contents() {
        for (result, reason) in [
            (Err(ReadError::Missing), "does not exist"),
            (Err(ReadError::Unreadable), "cannot be read"),
            (Err(ReadError::NotRegular), "is not a regular file"),
            (Err(ReadError::TooLarge), "larger than 64 KiB"),
            (Ok(&b"distinctive\xff\xfe"[..]), "not UTF-8"),
        ] {
            let message = load_with(
                "[database]\nurl = \"${file:/run/secrets/absent}\"\n",
                &[],
                &[("/run/secrets/absent", result)],
            )
            .unwrap_err()
            .to_string();
            assert!(message.contains("database.url"), "{message}");
            assert!(message.contains("/run/secrets/absent"), "{message}");
            assert!(message.contains(reason), "{message}");
            assert!(!message.contains("distinctive"), "{message}");
        }
    }

    #[test]
    fn a_relative_file_path_is_refused() {
        let message = load_with(
            "[database]\nurl = \"${file:secrets/db_url}\"\n",
            &[],
            &[("secrets/db_url", Ok(b"postgres://db/x"))],
        )
        .unwrap_err()
        .to_string();
        assert!(message.contains("database.url"), "{message}");
        assert!(message.contains("absolute"), "{message}");
    }

    #[test]
    fn an_escaped_reference_is_literal() {
        let settings = load_with(
            "[http]\nweb_root = \"/srv/$${weird}\"\n[storage]\nroot = \"/a$b/$$c/$\"\n",
            &[("weird", "no")],
            &[],
        )
        .unwrap();
        assert_eq!(settings.web_root, Some(PathBuf::from("/srv/${weird}")));
        assert_eq!(settings.storage_root, Some(PathBuf::from("/a$b/$$c/$")));
    }

    #[test]
    fn a_malformed_reference_names_the_setting_without_the_value() {
        for value in [
            "postgres://u:${PASSWORD@db/sidereal",
            "postgres://u:${}@db/sidereal",
            "postgres://u:${1PASSWORD}@db/sidereal",
            "postgres://u:${PASS-WORD}@db/sidereal",
            "postgres://u:${PASS WORD}@db/sidereal",
        ] {
            let message = load_with(
                &format!("[database]\nurl = \"{value}\"\n"),
                &[("PASSWORD", "x")],
                &[],
            )
            .unwrap_err()
            .to_string();
            assert!(message.contains("database.url"), "{value}: {message}");
            assert!(!message.contains("postgres://"), "{value}: {message}");
        }
    }

    #[test]
    fn a_replacement_is_never_expanded_again() {
        let settings = load_with(
            "[database]\nurl = \"postgres://u:${DB_PASSWORD}@db:5432/sidereal\"\n",
            &[("DB_PASSWORD", "a${HOME}b"), ("HOME", "/home/x")],
            &[],
        )
        .unwrap();
        assert_eq!(url(settings), "postgres://u:a${HOME}b@db:5432/sidereal");
        let settings = load_with(
            "[database]\nurl = \"${file:/run/secrets/u}\"\n",
            &[("HOME", "/home/x")],
            &[("/run/secrets/u", Ok(b"x${HOME}$${y}"))],
        )
        .unwrap();
        assert_eq!(url(settings), "x${HOME}$${y}");
    }

    #[test]
    fn numbers_are_never_expanded() {
        // A number cannot hold `${`, and a string where a number belongs is
        // a wrong type, even when it would expand to digits.
        let message = load_with("[http]\nport = \"${PORT}\"\n", &[("PORT", "5000")], &[])
            .unwrap_err()
            .to_string();
        assert!(
            message.contains("http.port must be a whole number"),
            "{message}"
        );
    }

    /// A folder for the real-file tests, removed afterwards.
    fn scratch(name: &str, check: impl FnOnce(&Path)) {
        let root =
            std::env::temp_dir().join(format!("sidereal-read-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        check(&root);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Run `read` on another thread, failing if it blocks for 5 seconds.
    fn within_five_seconds(path: &Path, limit: Option<u64>) -> Result<Vec<u8>, ReadError> {
        let (send, receive) = std::sync::mpsc::channel();
        let path = path.to_owned();
        std::thread::spawn(move || {
            let _ = send.send(read_regular_file(&path, limit));
        });
        receive
            .recv_timeout(Duration::from_secs(5))
            .expect("read_regular_file blocked on its path")
    }

    #[test]
    fn the_reader_refuses_a_named_pipe_without_blocking() {
        scratch("pipe", |root| {
            let pipe = root.join("db_url");
            assert!(std::process::Command::new("mkfifo")
                .arg(&pipe)
                .status()
                .unwrap()
                .success());
            for limit in [Some(REFERENCE_LIMIT), None] {
                assert_eq!(
                    within_five_seconds(&pipe, limit),
                    Err(ReadError::NotRegular)
                );
            }
        });
    }

    #[test]
    fn the_reader_refuses_a_folder_and_a_missing_path() {
        scratch("folder", |root| {
            assert_eq!(
                within_five_seconds(root, Some(REFERENCE_LIMIT)),
                Err(ReadError::NotRegular)
            );
            assert_eq!(
                within_five_seconds(&root.join("absent"), None),
                Err(ReadError::Missing)
            );
        });
    }

    #[test]
    fn the_reader_takes_64_kib_and_refuses_one_byte_more() {
        scratch("size", |root| {
            let exact = root.join("exact");
            std::fs::write(&exact, vec![b'a'; 65536]).unwrap();
            assert_eq!(read_reference(&exact).unwrap().len(), 65536);
            let big = root.join("big");
            std::fs::write(&big, vec![b'a'; 65537]).unwrap();
            assert_eq!(read_reference(&big), Err(ReadError::TooLarge));
            assert_eq!(read_regular_file(&big, None).unwrap().len(), 65537);
        });
    }

    #[test]
    fn the_reader_follows_a_symbolic_link_to_a_regular_file() {
        scratch("link", |root| {
            std::fs::write(root.join("target"), "value\n").unwrap();
            std::os::unix::fs::symlink(root.join("target"), root.join("link")).unwrap();
            assert_eq!(read_reference(&root.join("link")).unwrap(), b"value\n");
        });
    }

    const VALID: &str = "[database]\nurl = \"postgres://sidereal@localhost/sidereal\"\n";

    #[test]
    fn the_environment_wins_over_the_file() {
        let settings = load_with(
            "[http]\nport = 5001\n",
            &[("SIDEREAL_HTTP_PORT", "5002")],
            &[],
        )
        .unwrap();
        assert_eq!(settings.port, 5002);
        assert_eq!(settings.overrides, ["SIDEREAL_HTTP_PORT"]);
    }

    #[test]
    fn every_setting_has_one_override() {
        let settings = load_with(
            "",
            &[
                ("SIDEREAL_HTTP_PORT", "0"),
                ("SIDEREAL_HTTP_WEB_ROOT", "/srv/web"),
                ("SIDEREAL_HTTP_ALLOWED_ORIGINS", "https://photos.example"),
                ("SIDEREAL_HTTP_TRUSTED_PROXIES", "172.18.0.1, 10.0.0.0/8"),
                ("SIDEREAL_DATABASE_URL", "postgres://db/x"),
                ("SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS", "7"),
                ("SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS", "8"),
                ("SIDEREAL_STORAGE_ROOT", "/srv/storage"),
            ],
            &[],
        )
        .unwrap();
        assert_eq!(settings.port, 0);
        assert_eq!(settings.web_root, Some(PathBuf::from("/srv/web")));
        assert!(settings
            .allowed_origins
            .admit("https://photos.example", None));
        assert!(settings
            .trusted_proxies
            .contains("10.1.2.3".parse().unwrap()));
        assert!(settings
            .trusted_proxies
            .contains("172.18.0.1".parse().unwrap()));
        assert_eq!(settings.database.url.as_deref(), Some("postgres://db/x"));
        assert_eq!(settings.database.startup_timeout, Duration::from_secs(7));
        assert_eq!(settings.database.migration_timeout, Duration::from_secs(8));
        assert_eq!(settings.storage_root, Some(PathBuf::from("/srv/storage")));
        assert_eq!(
            settings.overrides,
            Key::ALL.map(Key::variable).to_vec(),
            "every override is reported, in order"
        );
    }

    #[test]
    fn an_override_supplies_a_setting_the_file_leaves_out() {
        let settings = load_with(
            "[http]\nport = 0\n",
            &[("SIDEREAL_DATABASE_URL", "postgres://db/x")],
            &[],
        )
        .unwrap();
        assert_eq!(url(settings), "postgres://db/x");
    }

    #[test]
    fn an_override_hides_the_files_reference_and_is_never_expanded() {
        let settings = load_with(
            "[database]\nurl = \"${file:/run/secrets/absent}\"\n",
            &[
                ("SIDEREAL_DATABASE_URL", "postgres://u:${X}@db/x"),
                ("X", "no"),
            ],
            &[],
        )
        .unwrap();
        assert_eq!(url(settings), "postgres://u:${X}@db/x");
        let settings = load_with(
            "[database]\nurl = \"${MISSING}\"\n[http]\ntrusted_proxies = [\"${MISSING}\"]\n",
            &[
                ("SIDEREAL_DATABASE_URL", "postgres://db/x"),
                ("SIDEREAL_HTTP_TRUSTED_PROXIES", ""),
            ],
            &[],
        )
        .unwrap();
        assert_eq!(settings.trusted_proxies, TrustedProxies::default());
    }

    #[test]
    fn an_empty_override_counts_as_set() {
        let settings = load_with(
            "[http]\nweb_root = \"/srv/web\"\nallowed_origins = [\"https://a.example\"]\n",
            &[
                ("SIDEREAL_HTTP_WEB_ROOT", ""),
                ("SIDEREAL_HTTP_ALLOWED_ORIGINS", "  "),
                ("SIDEREAL_STORAGE_ROOT", ""),
            ],
            &[],
        )
        .unwrap();
        assert_eq!(settings.web_root, None);
        assert_eq!(settings.allowed_origins, AllowedOrigins::default());
        assert_eq!(settings.storage_root, Some(PathBuf::new()));
        let message = load_with("", &[("SIDEREAL_HTTP_PORT", "")], &[])
            .unwrap_err()
            .to_string();
        assert!(message.contains("SIDEREAL_HTTP_PORT"), "{message}");
    }

    #[test]
    fn an_override_does_not_hide_a_wrong_type_in_the_file() {
        let message = load_with(
            "[http]\nport = \"5000\"\n",
            &[("SIDEREAL_HTTP_PORT", "0")],
            &[],
        )
        .unwrap_err()
        .to_string();
        assert!(message.contains("http.port"), "{message}");
    }

    #[test]
    fn a_valid_override_hides_an_out_of_range_value_in_the_file() {
        let settings = load_with(
            &format!("{VALID}startup_timeout_seconds = 0\n"),
            &[("SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS", "30")],
            &[],
        )
        .unwrap();
        assert_eq!(settings.database.startup_timeout, Duration::from_secs(30));
    }

    #[test]
    fn an_invalid_override_names_the_variable_but_not_its_value() {
        for (name, value) in [
            ("SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS", "0"),
            ("SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS", "+12345"),
            ("SIDEREAL_HTTP_PORT", "50a0"),
            ("SIDEREAL_HTTP_PORT", "65536"),
            ("SIDEREAL_HTTP_PORT", " 5000"),
            ("SIDEREAL_HTTP_PORT", "-1"),
            (
                "SIDEREAL_HTTP_TRUSTED_PROXIES",
                "10.0.0.1,,proxy.distinctive.example",
            ),
            ("SIDEREAL_HTTP_TRUSTED_PROXIES", "10.0.0.1,"),
            (
                "SIDEREAL_HTTP_ALLOWED_ORIGINS",
                "https://distinctive.example/path",
            ),
        ] {
            let message = load_with(VALID, &[(name, value)], &[])
                .unwrap_err()
                .to_string();
            assert!(message.contains(name), "{name}={value}: {message}");
            assert!(!message.contains(value.trim()), "{name}={value}: {message}");
            assert!(
                !message.contains("distinctive"),
                "{name}={value}: {message}"
            );
        }
    }

    #[test]
    fn a_non_text_override_names_the_variable() {
        use std::os::unix::ffi::OsStringExt;
        let env = |name: &str| {
            (name == "SIDEREAL_DATABASE_URL").then(|| OsString::from_vec(vec![0xff, 0xfe]))
        };
        let message = Settings::load(Path::new(FILE), "", &env, &no_files)
            .unwrap_err()
            .to_string();
        assert!(message.contains("SIDEREAL_DATABASE_URL"), "{message}");
    }

    #[test]
    fn no_override_reports_nothing() {
        assert!(load(VALID).unwrap().overrides.is_empty());
    }

    /// Every environment name the loader looked up while loading `text`.
    fn lookups(text: &str, database_only: bool) -> Vec<String> {
        let seen = std::cell::RefCell::new(Vec::new());
        let env = |name: &str| {
            seen.borrow_mut().push(name.to_owned());
            (name == "REFERENCED").then(|| OsString::from("x"))
        };
        if database_only {
            let _ = Settings::load_database(Path::new(FILE), text, &env, &no_files);
        } else {
            let _ = Settings::load(Path::new(FILE), text, &env, &no_files);
        }
        seen.into_inner()
    }

    #[test]
    fn only_the_eight_overrides_and_referenced_names_are_read() {
        let mut seen = lookups(
            "[database]\nurl = \"postgres://u:${REFERENCED}@db/x\"\n",
            false,
        );
        seen.sort();
        let mut expected: Vec<String> = Key::ALL
            .into_iter()
            .map(|key| key.variable().to_owned())
            .chain(["REFERENCED".to_owned()])
            .collect();
        expected.sort();
        assert_eq!(seen, expected);
        for old in [
            "DATABASE_URL",
            "WEB_ROOT",
            "STORAGE_ROOT",
            "PORT",
            "SIDEREAL_TRUSTED_PROXIES",
            "SIDEREAL_ALLOWED_ORIGINS",
            "SIDEREAL_CONFIG",
        ] {
            assert!(!seen.iter().any(|name| name == old), "{old}");
        }
    }

    fn load_database(text: &str, vars: &[(&str, &str)]) -> Result<DatabaseSettings, ConfigError> {
        let env = |name: &str| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        };
        Settings::load_database(Path::new(FILE), text, &env, &no_files)
    }

    #[test]
    fn the_database_loader_ignores_broken_values_outside_database() {
        let settings = load_database(
            "[http]\nport = 70000\nweb_root = \"${file:/run/secrets/absent}\"\n\
             trusted_proxies = [\"not a proxy\", \"${MISSING}\"]\n\
             [storage]\nroot = \"${file:relative}\"\n\
             [database]\nurl = \"postgres://u:${PASSWORD}@db/x\"\n",
            &[("PASSWORD", "p"), ("SIDEREAL_HTTP_PORT", "bad")],
        )
        .unwrap();
        assert_eq!(settings.url.as_deref(), Some("postgres://u:p@db/x"));
        assert_eq!(
            lookups("[storage]\nroot = \"${NOT_DATABASE}\"\n", true)
                .iter()
                .filter(|name| !name.starts_with("SIDEREAL_DATABASE_"))
                .count(),
            0
        );
    }

    #[test]
    fn the_database_loader_still_refuses_the_whole_files_mistakes() {
        for (text, named) in [
            ("[http]\nport = \"5000\"\n", "http.port"),
            ("[http]\ntrusted_proxy = []\n", "http.trusted_proxy"),
            ("[logging]\n", "logging"),
            ("[database\n", "line 1"),
        ] {
            let message = load_database(text, &[]).unwrap_err().to_string();
            assert!(message.contains(named), "{text}: {message}");
        }
    }

    #[test]
    fn the_database_loader_applies_database_overrides_and_checks_database_values() {
        let settings = load_database(
            "[storage]\nroot = \"${file:/run/secrets/absent}\"\n",
            &[("SIDEREAL_DATABASE_URL", "postgres://db/x")],
        )
        .unwrap();
        assert_eq!(settings.url.as_deref(), Some("postgres://db/x"));
        let message = load_database("[database]\nurl = \"${file:/run/secrets/absent}\"\n", &[])
            .unwrap_err()
            .to_string();
        assert!(message.contains("database.url"), "{message}");
        let message = load_database(&format!("{VALID}startup_timeout_seconds = 0\n"), &[])
            .unwrap_err()
            .to_string();
        assert!(
            message.contains("database.startup_timeout_seconds"),
            "{message}"
        );
    }
}
