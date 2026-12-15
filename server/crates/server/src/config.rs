//! Parse configuration before connecting. Never retain URLs in error values.
pub mod settings;

use settings::{read_regular_file, DatabaseSettings, ReadError, DEFAULT_PATH};
use sidereal_core::{
    database::DatabaseError,
    storage::{StorageError, StorageRoot},
};
use sqlx::{
    postgres::{PgConnectOptions, PgSslMode},
    ConnectOptions,
};
use std::{
    ffi::{OsStr, OsString},
    fmt,
    io::Read,
    net::IpAddr,
    path::{Path, PathBuf},
    str::FromStr,
    sync::Arc,
    time::Duration,
};

pub struct DatabaseConfig {
    pub options: PgConnectOptions,
    pub startup_timeout: Duration,
    pub migration_timeout: Duration,
}

impl DatabaseConfig {
    /// Parse `database.url` and take the two timeouts the loader checked.
    /// Reads every certificate file the URL or the `PGSSL*` variables name.
    pub fn from_settings(settings: &DatabaseSettings) -> Result<Self, DatabaseError> {
        Ok(Self {
            options: connect_options(settings.url.as_deref())?,
            startup_timeout: settings.startup_timeout,
            migration_timeout: settings.migration_timeout,
        })
    }

    pub fn parse(
        value: Option<&str>,
        startup: Option<&str>,
        migration: Option<&str>,
    ) -> Result<Self, DatabaseError> {
        let startup_timeout = seconds(startup)?;
        let migration_timeout = seconds(migration)?;
        Ok(Self {
            options: connect_options(value)?,
            startup_timeout,
            migration_timeout,
        })
    }
}

fn connect_options(value: Option<&str>) -> Result<PgConnectOptions, DatabaseError> {
    let value = value
        .filter(|s| !s.is_empty())
        .ok_or(DatabaseError::MissingConfiguration)?;
    let url = url::Url::parse(value).map_err(|_| DatabaseError::Configuration)?;
    if !matches!(url.scheme(), "postgres" | "postgresql") {
        return Err(DatabaseError::Configuration);
    }
    let mut hosts = Vec::new();
    let mut modes = Vec::new();
    for (key, value) in url.query_pairs() {
        if matches!(key.as_ref(), "host" | "hostaddr") {
            hosts.extend(value.split(',').map(str::to_owned));
        }
        if matches!(key.as_ref(), "sslmode" | "ssl-mode") {
            modes.push(value.into_owned());
        }
    }
    if hosts.is_empty() {
        hosts.extend(
            url.host_str()
                .unwrap_or("localhost")
                .split(',')
                .map(str::to_owned),
        );
    }
    let parsed = PgConnectOptions::from_str(value).map_err(|_| DatabaseError::Configuration)?;
    let mode = match modes.as_slice() {
        [] if hosts.iter().all(|host| local(host))
            || (hosts.len() == 1 && parsed.get_socket().is_some()) =>
        {
            PgSslMode::Disable
        }
        [] => PgSslMode::VerifyFull,
        [mode] => match mode.as_str() {
            "disable" => PgSslMode::Disable,
            "verify-ca" => PgSslMode::VerifyCa,
            "verify-full" => PgSslMode::VerifyFull,
            _ => return Err(DatabaseError::Configuration),
        },
        _ => return Err(DatabaseError::Configuration),
    };
    let options = parsed.ssl_mode(mode).disable_statement_logging();
    certificate_files(&options)?;
    Ok(options)
}

fn certificate_files(options: &PgConnectOptions) -> Result<(), DatabaseError> {
    const LIMIT: u64 = 1024 * 1024;
    for (name, value) in options.to_url_lossy().query_pairs() {
        if !matches!(name.as_ref(), "sslrootcert" | "sslcert" | "sslkey") {
            continue;
        }
        let Some(path) = value.strip_prefix("file: ") else {
            continue;
        };
        let check = || -> std::io::Result<bool> {
            let metadata = std::fs::metadata(path)?;
            if !metadata.is_file() || metadata.len() > LIMIT {
                return Ok(false);
            }
            let file = std::fs::File::open(path)?;
            // One extra byte distinguishes a file that grew since metadata().
            let count = std::io::copy(&mut file.take(LIMIT + 1), &mut std::io::sink())?;
            Ok(count <= LIMIT)
        };
        if !check().unwrap_or(false) {
            return Err(DatabaseError::CertificateFile);
        }
    }
    Ok(())
}

/// The database settings `siderealctl` uses: the config file at `path`,
/// checked whole, with references and values checked only for the
/// `database` settings, and the same override variables as the server.
pub fn load_database_config(path: &Path) -> Result<DatabaseConfig, Box<dyn std::error::Error>> {
    let text = read_config_file(path)?;
    let database = settings::Settings::load_database(
        path,
        &text,
        &|name| std::env::var_os(name),
        &settings::read_reference,
    )?;
    DatabaseConfig::from_settings(&database).map_err(|error| {
        // The URL's own check names only database.url, so name the override
        // that replaced the file's value, or the operator edits the file in vain.
        match std::env::var_os("SIDEREAL_DATABASE_URL") {
            Some(_) => format!("{error}; database.url comes from SIDEREAL_DATABASE_URL").into(),
            None => error.into(),
        }
    })
}

/// What `sidereal-server`'s command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum ServerArgs {
    /// Print [`SERVER_USAGE`] and exit with status 0, reading no file.
    Help,
    /// Start with the settings in this config file.
    Run { config: PathBuf },
}

/// The server's usage text, for `--help` and for a refused argument.
pub const SERVER_USAGE: &str = "usage: sidereal-server [--config <path>]

Options:
  --config <path>  read settings from <path>; the default is /etc/sidereal/sidereal.toml
  --help           print this text and exit
";

/// A command line the server does not accept.
#[derive(Debug, PartialEq, Eq)]
pub struct UsageError;

/// Read `sidereal-server`'s arguments, without the program name. Accepts
/// only `--config <path>`, once, and `--help`. Anything else is an error,
/// and the caller prints [`SERVER_USAGE`] and exits with status 2. No
/// environment variable changes the config file's path.
pub fn server_args(args: impl IntoIterator<Item = OsString>) -> Result<ServerArgs, UsageError> {
    let mut args = args.into_iter();
    let mut config = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help") => return Ok(ServerArgs::Help),
            Some("--config") if config.is_none() => {
                // A flag in the value's place means the value is missing: a
                // path that starts with `--` can still be given as `./--name`.
                let value = args
                    .next()
                    .filter(|value| !value.as_encoded_bytes().starts_with(b"--"));
                config = Some(PathBuf::from(value.ok_or(UsageError)?));
            }
            _ => return Err(UsageError),
        }
    }
    Ok(ServerArgs::Run {
        config: config.unwrap_or_else(|| PathBuf::from(DEFAULT_PATH)),
    })
}

/// Why the config file itself cannot be read. Names the path, never the
/// contents.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigFileError {
    path: PathBuf,
    problem: ReadError,
}

impl fmt::Display for ConfigFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        match self.problem {
            ReadError::Missing => write!(f, "config file not found: {path}"),
            ReadError::NotRegular => write!(f, "config file is not a regular file: {path}"),
            ReadError::NotText => write!(f, "config file is not UTF-8 text: {path}"),
            ReadError::Unreadable | ReadError::TooLarge => {
                write!(f, "cannot read config file: {path}")
            }
        }
    }
}

impl std::error::Error for ConfigFileError {}

/// Read the config file at `path`. A folder, a named pipe or a device is
/// refused at once, without waiting on it.
pub fn read_config_file(path: &Path) -> Result<String, ConfigFileError> {
    let error = |problem| ConfigFileError {
        path: path.to_owned(),
        problem,
    };
    let bytes = read_regular_file(path, None).map_err(error)?;
    String::from_utf8(bytes).map_err(|_| error(ReadError::NotText))
}

/// The config file lies inside `http.web_root`, which serves its files to
/// anyone.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigInWebRootError(PathBuf);

impl fmt::Display for ConfigInWebRootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "config file {} lies inside http.web_root, which serves its files to anyone; move the config file out of the web root, then restart",
            self.0.display()
        )
    }
}

impl std::error::Error for ConfigInWebRootError {}

/// Refuse a config file whose path, with symbolic links followed, lies
/// inside the resolved web root. A link or mount inside the web root that
/// points at the file is outside this check; `docs/install.md` says so.
pub fn check_config_outside(config: &Path, web_root: &Path) -> Result<(), ConfigInWebRootError> {
    match std::fs::canonicalize(config) {
        Ok(resolved) if resolved.starts_with(web_root) => {
            Err(ConfigInWebRootError(config.to_owned()))
        }
        _ => Ok(()),
    }
}

/// Why the optional `http.web_root` folder cannot be served.
#[derive(Debug, PartialEq, Eq)]
pub enum WebRootError {
    MissingFolder,
    MissingIndex,
}

impl fmt::Display for WebRootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingFolder => "http.web_root must name an existing folder",
            Self::MissingIndex => "http.web_root must name a folder that holds index.html",
        })
    }
}

impl std::error::Error for WebRootError {}

/// An unset or empty value serves no files.
///
/// The folder is resolved once, with symbolic links followed. The overlap
/// check, the `index.html` check and the file server all use that resolved
/// folder, so a `http.web_root` link repointed later changes nothing until the
/// server restarts.
pub fn web_root(value: Option<&OsStr>) -> Result<Option<PathBuf>, WebRootError> {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let Ok(root) = std::fs::canonicalize(value) else {
        return Err(WebRootError::MissingFolder);
    };
    if !root.is_dir() {
        return Err(WebRootError::MissingFolder);
    }
    if !root.join("index.html").is_file() {
        return Err(WebRootError::MissingIndex);
    }
    Ok(Some(root))
}

/// `storage.root` and `http.web_root` name the same folder, or one holds the other.
#[derive(Debug, PartialEq, Eq)]
pub struct OverlapError;

impl fmt::Display for OverlapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "storage.root and http.web_root must not overlap: the web root serves its files to anyone, so managed storage must be neither the web root, inside it, nor the folder that holds it; move one of them, then restart",
        )
    }
}

impl std::error::Error for OverlapError {}

/// Refuse a storage root and a web root that are the same folder, or where
/// one holds the other. Both are already resolved, with symbolic links
/// followed. A link or mount created inside the web root later is outside
/// this check; `docs/install.md` says so.
pub fn check_overlap(storage: &StorageRoot, web_root: &Path) -> Result<(), OverlapError> {
    let storage = storage.path();
    if storage.starts_with(web_root) || web_root.starts_with(storage) {
        Err(OverlapError)
    } else {
        Ok(())
    }
}

/// Unset runs database-only. Set but empty or relative is an error, unlike
/// `http.web_root`, so a blank setting never silently disables storage checks.
pub fn storage_root(value: Option<&OsStr>) -> Result<Option<StorageRoot>, StorageError> {
    value
        .map(|value| StorageRoot::new(Path::new(value)))
        .transpose()
}

/// An origin reduced to what the origin check compares: the scheme, the
/// lowercase host, and the port, with 80 and 443 stored as none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    scheme: String,
    host: String,
    port: Option<u16>,
}

/// The origins named in `http.allowed_origins`, beyond the request's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AllowedOrigins(Arc<[Origin]>);

impl AllowedOrigins {
    /// Whether `origin`, an `Origin` value or a whole `Referer`, is allowed
    /// for a request whose `Host` header is `host`. The scheme is not
    /// compared against `host`, which carries none. A value that does not
    /// parse, `null` included, is not allowed.
    pub fn admit(&self, origin: &str, host: Option<&str>) -> bool {
        let Some(origin) = url::Url::parse(origin)
            .ok()
            .and_then(|url| Origin::from_url(&url))
        else {
            return false;
        };
        let own = host.and_then(host_origin);
        own.is_some_and(|own| own.host == origin.host && own.port == origin.port)
            || self.0.contains(&origin)
    }
}

fn host_origin(host: &str) -> Option<Origin> {
    let url = url::Url::parse(&format!("http://{host}")).ok()?;
    let bare = url.username().is_empty() && url.password().is_none() && url.path() == "/";
    bare.then(|| Origin::from_url(&url)).flatten()
}

impl From<Vec<Origin>> for AllowedOrigins {
    fn from(origins: Vec<Origin>) -> Self {
        Self(origins.into())
    }
}

impl Origin {
    fn from_url(url: &url::Url) -> Option<Self> {
        let port = url
            .port_or_known_default()
            .filter(|port| ![80, 443].contains(port));
        Some(Self {
            scheme: url.scheme().to_owned(),
            host: url.host_str()?.to_ascii_lowercase(),
            port,
        })
    }
}

/// Why `http.allowed_origins` cannot be used. The text never holds the
/// item, which may be a private host name.
#[derive(Debug, PartialEq, Eq)]
pub enum AllowedOriginsError {
    NotUnicode,
    Malformed,
}

impl fmt::Display for AllowedOriginsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotUnicode => "http.allowed_origins must be text",
            Self::Malformed => {
                "http.allowed_origins must be a list of http or https \
                 origins, each a scheme and host with an optional port, and no path, \
                 trailing slash, wildcard or user name"
            }
        })
    }
}

impl std::error::Error for AllowedOriginsError {}

/// An unset or empty value adds no origin.
pub fn allowed_origins(value: Option<&OsStr>) -> Result<AllowedOrigins, AllowedOriginsError> {
    let Some(value) = value else {
        return Ok(AllowedOrigins::default());
    };
    let value = value
        .to_str()
        .ok_or(AllowedOriginsError::NotUnicode)?
        .trim();
    if value.is_empty() {
        return Ok(AllowedOrigins::default());
    }
    value
        .split(',')
        .map(|item| listed_origin(item.trim()).ok_or(AllowedOriginsError::Malformed))
        .collect::<Result<Vec<_>, _>>()
        .map(AllowedOrigins::from)
}

fn listed_origin(item: &str) -> Option<Origin> {
    // The parser accepts `*` in a host and reads `scheme://host/` as the
    // root path, so both are refused on the raw text.
    if item.contains('*') || item.ends_with('/') {
        return None;
    }
    let url = url::Url::parse(item).ok()?;
    let bare = matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none();
    bare.then(|| Origin::from_url(&url)).flatten()
}

/// The peers named in `http.trusted_proxies`, whose forwarded headers
/// the server believes. Each entry is a canonical address and its prefix
/// length; a bare address has the full length.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrustedProxies(Arc<[(IpAddr, u8)]>);

impl TrustedProxies {
    /// Whether `peer` equals a listed address or lies in a listed range.
    pub fn contains(&self, peer: IpAddr) -> bool {
        let peer = peer.to_canonical();
        self.0
            .iter()
            .any(|&(network, prefix)| match (network, peer) {
                (IpAddr::V4(network), IpAddr::V4(peer)) => {
                    // A shift by the full width is `None`, which is prefix 0.
                    let mask = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
                    u32::from(network) & mask == u32::from(peer) & mask
                }
                (IpAddr::V6(network), IpAddr::V6(peer)) => {
                    let mask = u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0);
                    u128::from(network) & mask == u128::from(peer) & mask
                }
                _ => false,
            })
    }
}

impl From<Vec<(IpAddr, u8)>> for TrustedProxies {
    fn from(entries: Vec<(IpAddr, u8)>) -> Self {
        Self(entries.into())
    }
}

/// Why `http.trusted_proxies` cannot be used. The text never holds the
/// item, which may be a private address.
#[derive(Debug, PartialEq, Eq)]
pub enum TrustedProxiesError {
    NotUnicode,
    Malformed,
}

impl fmt::Display for TrustedProxiesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotUnicode => "http.trusted_proxies must be text",
            Self::Malformed => {
                "http.trusted_proxies must be a list of IPv4 or IPv6 \
                 addresses and CIDR ranges"
            }
        })
    }
}

impl std::error::Error for TrustedProxiesError {}

/// An unset or empty value trusts nobody.
pub fn trusted_proxies(value: Option<&OsStr>) -> Result<TrustedProxies, TrustedProxiesError> {
    let Some(value) = value else {
        return Ok(TrustedProxies::default());
    };
    let value = value
        .to_str()
        .ok_or(TrustedProxiesError::NotUnicode)?
        .trim();
    if value.is_empty() {
        return Ok(TrustedProxies::default());
    }
    value
        .split(',')
        .map(|item| listed_proxy(item.trim()).ok_or(TrustedProxiesError::Malformed))
        .collect::<Result<Vec<_>, _>>()
        .map(TrustedProxies::from)
}

/// An address or a CIDR range, canonical: an IPv4-mapped IPv6 range of
/// prefix 96 or more becomes the IPv4 range it covers.
fn listed_proxy(item: &str) -> Option<(IpAddr, u8)> {
    let (address, prefix) = match item.split_once('/') {
        Some((address, prefix)) => (address.parse::<IpAddr>().ok()?, Some(prefix)),
        None => (item.parse::<IpAddr>().ok()?, None),
    };
    let width = if address.is_ipv4() { 32 } else { 128 };
    let prefix = match prefix {
        // `u8::from_str` takes a leading `+`, which is not CIDR.
        Some(prefix) if prefix.bytes().all(|byte| byte.is_ascii_digit()) => prefix
            .parse::<u8>()
            .ok()
            .filter(|&prefix| prefix <= width)?,
        Some(_) => return None,
        None => width,
    };
    match address {
        IpAddr::V6(v6) if prefix >= 96 => match v6.to_ipv4_mapped() {
            Some(v4) => Some((IpAddr::V4(v4), prefix - 96)),
            None => Some((address, prefix)),
        },
        _ => Some((address, prefix)),
    }
}

fn local(host: &str) -> bool {
    host == "localhost"
        || host.starts_with('/')
        || host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

fn seconds(value: Option<&str>) -> Result<Duration, DatabaseError> {
    let seconds = match value {
        None => 30,
        Some(value) => value
            .parse::<u64>()
            .map_err(|_| DatabaseError::Configuration)?,
    };
    if seconds == 0 {
        return Err(DatabaseError::Configuration);
    }
    Ok(Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Result<ServerArgs, UsageError> {
        server_args(values.iter().map(OsString::from))
    }

    #[test]
    fn the_server_reads_the_default_path_without_config() {
        assert_eq!(
            args(&[]),
            Ok(ServerArgs::Run {
                config: PathBuf::from("/etc/sidereal/sidereal.toml")
            })
        );
        assert_eq!(
            args(&["--config", "/tmp/a/sidereal.toml"]),
            Ok(ServerArgs::Run {
                config: PathBuf::from("/tmp/a/sidereal.toml")
            })
        );
        assert_eq!(args(&["--help"]), Ok(ServerArgs::Help));
        assert_eq!(args(&["--config", "/a", "--help"]), Ok(ServerArgs::Help));
        for refused in [
            &["--config"][..],
            &["--config", "--help"],
            &["--port", "5000"],
            &["--config", "/a", "--config", "/b"],
            &["--config=/a"],
            &["serve"],
        ] {
            assert_eq!(args(refused), Err(UsageError), "{refused:?}");
        }
    }

    #[test]
    fn sidereal_config_does_not_move_the_file() {
        const CHILD: &str = "SIDEREAL_ARGS_ENV_TEST";
        if std::env::var_os(CHILD).is_some() {
            assert_eq!(
                args(&[]),
                Ok(ServerArgs::Run {
                    config: PathBuf::from(DEFAULT_PATH)
                })
            );
            return;
        }
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "config::tests::sidereal_config_does_not_move_the_file",
            ])
            .env(CHILD, "1")
            .env("SIDEREAL_CONFIG", "/tmp/a/sidereal.toml")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
    }

    #[test]
    fn config_file_errors_name_the_path() {
        let root =
            std::env::temp_dir().join(format!("sidereal-config-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let missing = read_config_file(&root.join("absent.toml")).unwrap_err();
        assert!(missing.to_string().starts_with("config file not found: "));
        assert!(missing.to_string().contains("absent.toml"));
        let folder = read_config_file(&root).unwrap_err().to_string();
        assert!(
            folder.starts_with("config file is not a regular file: "),
            "{folder}"
        );
        std::fs::write(root.join("binary.toml"), b"\xff\xfe").unwrap();
        let binary = read_config_file(&root.join("binary.toml"))
            .unwrap_err()
            .to_string();
        assert!(binary.contains("binary.toml"), "{binary}");
        std::fs::write(root.join("ok.toml"), "[http]\n").unwrap();
        assert_eq!(read_config_file(&root.join("ok.toml")).unwrap(), "[http]\n");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn certificate_paths_are_checked_and_redacted() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.workspace/certificate-tests");
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let valid = root.join("valid.pem");
        std::fs::write(&valid, "test certificate bytes").unwrap();
        let large = root.join("large.pem");
        std::fs::File::create(&large)
            .unwrap()
            .set_len(1024 * 1024 + 1)
            .unwrap();
        let pipe = root.join("pipe");
        let _ = std::fs::remove_file(&pipe);
        assert!(std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap()
            .success());
        for path in [
            root.join("missing.pem"),
            root.clone(),
            pipe.clone(),
            large.clone(),
        ] {
            for key in ["sslrootcert", "sslcert", "sslkey"] {
                let mut url = url::Url::parse("postgres://localhost/db").unwrap();
                url.query_pairs_mut()
                    .append_pair(key, path.to_str().unwrap());
                let start = std::time::Instant::now();
                let error = DatabaseConfig::parse(Some(url.as_str()), None, None)
                    .err()
                    .unwrap();
                assert!(start.elapsed() < Duration::from_secs(1));
                assert_eq!(error, DatabaseError::CertificateFile);
                assert!(!error.to_string().contains(path.to_str().unwrap()));
            }
        }
        let options = PgConnectOptions::new().ssl_root_cert(&valid);
        assert_eq!(certificate_files(&options), Ok(()));
        let inline = PgConnectOptions::new()
            .ssl_root_cert_from_pem(b"inline CA".to_vec())
            .ssl_client_cert_from_pem(b"inline certificate")
            .ssl_client_key_from_pem(b"inline key");
        assert_eq!(certificate_files(&inline), Ok(()));
        std::fs::remove_file(pipe).unwrap();
        std::fs::remove_file(large).unwrap();
        std::fs::remove_file(valid).unwrap();
    }

    #[test]
    fn certificate_environment_is_checked() {
        const CHILD: &str = "SIDEREAL_CERTIFICATE_ENV_TEST";
        if std::env::var_os(CHILD).is_some() {
            let error = DatabaseConfig::parse(Some("postgres://localhost/db"), None, None)
                .err()
                .unwrap();
            assert_eq!(error, DatabaseError::CertificateFile);
            assert!(!error.to_string().contains("distinctive-missing-ca.pem"));
            return;
        }
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "config::tests::certificate_environment_is_checked",
            ])
            .env(CHILD, "1")
            .env("PGSSLROOTCERT", "distinctive-missing-ca.pem")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
    }

    #[test]
    fn transport_policy() {
        for (value, expected) in [
            ("postgres://localhost/db", PgSslMode::Disable),
            ("postgres://127.0.0.2/db", PgSslMode::Disable),
            ("postgres://[::1]/db", PgSslMode::Disable),
            (
                "postgres:///db?host=/var/run/postgresql",
                PgSslMode::Disable,
            ),
            ("postgres://db/db", PgSslMode::VerifyFull),
            (
                "postgres://user@%2Fvar%2Frun%2Fpostgresql/db",
                PgSslMode::Disable,
            ),
            ("postgres://localhost,localhost/db", PgSslMode::Disable),
            ("postgres://loopback.example/db", PgSslMode::VerifyFull),
            ("postgres:///db?host=localhost,db", PgSslMode::VerifyFull),
            (
                "postgres:///db?host=localhost,127.0.0.1",
                PgSslMode::Disable,
            ),
            ("postgres://db/db?sslmode=disable", PgSslMode::Disable),
            ("postgres://db/db?sslmode=verify-ca", PgSslMode::VerifyCa),
            (
                "postgres://localhost/db?sslmode=verify-full",
                PgSslMode::VerifyFull,
            ),
        ] {
            assert_eq!(
                std::mem::discriminant(
                    &DatabaseConfig::parse(Some(value), None, None)
                        .unwrap()
                        .options
                        .get_ssl_mode()
                ),
                std::mem::discriminant(&expected)
            );
        }
        for mode in ["allow", "prefer", "require", "invalid"] {
            assert!(DatabaseConfig::parse(
                Some(&format!("postgres://db/db?sslmode={mode}")),
                None,
                None
            )
            .is_err());
        }
        assert!(DatabaseConfig::parse(
            Some("postgres://db/db?sslmode=disable&ssl-mode=require"),
            None,
            None
        )
        .is_err());
    }
    #[test]
    fn configuration_fails_before_connections() {
        assert!(matches!(
            DatabaseConfig::parse(None, None, None),
            Err(DatabaseError::MissingConfiguration)
        ));
        for value in ["bad-distinctive-password", "http://secret.example/db"] {
            assert!(DatabaseConfig::parse(Some(value), None, None).is_err());
        }
        for value in ["0", "-1", "", "1.5", "invalid"] {
            assert!(
                DatabaseConfig::parse(Some("postgres://localhost/db"), Some(value), None).is_err()
            );
            assert!(
                DatabaseConfig::parse(Some("postgres://localhost/db"), None, Some(value)).is_err()
            );
        }
        let config = DatabaseConfig::parse(Some("postgres://localhost/db"), None, None).unwrap();
        assert_eq!(config.startup_timeout, Duration::from_secs(30));
        assert_eq!(config.migration_timeout, Duration::from_secs(30));
    }
    #[test]
    fn web_root_is_optional_and_checked() {
        assert_eq!(web_root(None), Ok(None));
        assert_eq!(web_root(Some(OsStr::new(""))), Ok(None));
        let root = std::env::temp_dir().join(format!("sidereal-web-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let missing = web_root(Some(root.as_os_str())).unwrap_err();
        assert_eq!(missing, WebRootError::MissingFolder);
        assert!(missing.to_string().contains("http.web_root"));
        std::fs::create_dir_all(root.join("index.html")).unwrap();
        let no_index = web_root(Some(root.as_os_str())).unwrap_err();
        assert_eq!(no_index, WebRootError::MissingIndex);
        assert!(no_index.to_string().contains("http.web_root"));
        std::fs::remove_dir(root.join("index.html")).unwrap();
        assert_eq!(
            web_root(Some(root.as_os_str())),
            Err(WebRootError::MissingIndex)
        );
        std::fs::write(root.join("index.html"), "<!doctype html>").unwrap();
        assert_eq!(web_root(Some(root.as_os_str())), Ok(Some(root.clone())));
        std::fs::remove_dir_all(&root).unwrap();
    }
    fn origin(scheme: &str, host: &str, port: Option<u16>) -> Origin {
        Origin {
            scheme: scheme.into(),
            host: host.into(),
            port,
        }
    }

    #[test]
    fn allowed_origins_unset_or_empty_adds_none() {
        for value in [None, Some(OsStr::new("")), Some(OsStr::new("  "))] {
            assert_eq!(allowed_origins(value).unwrap(), AllowedOrigins::default());
        }
    }

    #[test]
    fn allowed_origins_list_is_normalized() {
        let parsed = allowed_origins(Some(OsStr::new(
            " https://Photos.Example:443 , http://localhost:5173,http://lan.example:80,https://alt.example:8443",
        )))
        .unwrap();
        assert_eq!(
            parsed,
            AllowedOrigins::from(vec![
                origin("https", "photos.example", None),
                origin("http", "localhost", Some(5173)),
                origin("http", "lan.example", None),
                origin("https", "alt.example", Some(8443)),
            ])
        );
    }

    #[test]
    fn allowed_origins_refuses_a_malformed_item_without_naming_it() {
        for item in [
            "https://photos.example/",
            "https://photos.example/gallery",
            "https://photos.example?x=1",
            "https://photos.example#top",
            "https://*.example",
            "*",
            "ftp://photos.example",
            "https://user:distinctive@photos.example",
            "https://distinctive@photos.example",
            "photos.example",
            "https://",
            "file:///srv",
            "https://photos.example,",
        ] {
            let error = allowed_origins(Some(OsStr::new(item))).unwrap_err();
            let message = error.to_string();
            assert!(
                message.contains("http.allowed_origins"),
                "{item}: {message}"
            );
            assert!(!message.contains("photos.example"), "{item}: {message}");
            assert!(!message.contains("distinctive"), "{item}: {message}");
        }
    }

    fn listed(value: &str) -> AllowedOrigins {
        allowed_origins(Some(OsStr::new(value))).unwrap()
    }

    #[test]
    fn origin_matches_the_host_header() {
        let none = AllowedOrigins::default();
        assert!(none.admit("http://localhost:5000", Some("localhost:5000")));
        assert!(!none.admit("http://localhost:5001", Some("localhost:5000")));
        assert!(!none.admit("http://evil.example", Some("localhost:5000")));
    }

    #[test]
    fn origin_matches_ignoring_case_and_default_ports() {
        let none = AllowedOrigins::default();
        for (origin, host) in [
            ("https://photos.example:443", "photos.example"),
            ("https://photos.example", "photos.example:443"),
            ("https://Photos.Example", "photos.example"),
            ("https://photos.example", "PHOTOS.example"),
            ("http://photos.example:80", "photos.example"),
        ] {
            assert!(none.admit(origin, Some(host)), "{origin} {host}");
        }
    }

    #[test]
    fn origin_matches_any_scheme_against_the_host_header() {
        let none = AllowedOrigins::default();
        assert!(none.admit("http://photos.example", Some("photos.example")));
        assert!(none.admit("https://photos.example", Some("photos.example")));
    }

    #[test]
    fn origin_matches_the_origin_part_of_a_referer() {
        let none = AllowedOrigins::default();
        assert!(none.admit(
            "http://localhost:5000/sign-in?next=/",
            Some("localhost:5000")
        ));
        assert!(!none.admit("http://evil.example/", Some("localhost:5000")));
    }

    #[test]
    fn origin_matches_a_listed_origin_on_scheme_host_and_port() {
        let list = listed("https://photos.example, http://localhost:5173");
        assert!(list.admit("https://photos.example", Some("app:5000")));
        assert!(list.admit("https://photos.example:443", None));
        assert!(list.admit("http://localhost:5173", Some("app:5000")));
        assert!(!list.admit("http://photos.example", Some("app:5000")));
        assert!(!list.admit("https://photos.example:8443", Some("app:5000")));
        assert!(!list.admit("http://localhost:5174", Some("app:5000")));
    }

    #[test]
    fn origin_matches_nothing_when_unparsable() {
        let list = listed("https://photos.example");
        for origin in [
            "null",
            "",
            "photos.example",
            "not a url",
            "file:///etc/passwd",
        ] {
            assert!(!list.admit(origin, Some("photos.example")), "{origin}");
        }
        assert!(!list.admit("http://localhost:5000", None));
        assert!(!list.admit("http://localhost:5000", Some("local host")));
    }

    fn trusting(value: &str) -> TrustedProxies {
        trusted_proxies(Some(OsStr::new(value))).unwrap()
    }

    fn ip(value: &str) -> IpAddr {
        value.parse().unwrap()
    }

    #[test]
    fn trusted_proxies_unset_or_empty_trusts_nobody() {
        for value in [None, Some(OsStr::new("")), Some(OsStr::new("  "))] {
            let trusted = trusted_proxies(value).unwrap();
            for peer in ["127.0.0.1", "::1", "0.0.0.0"] {
                assert!(!trusted.contains(ip(peer)), "{value:?} {peer}");
            }
        }
    }

    #[test]
    fn trusted_proxies_list_trusts_only_its_addresses_and_ranges() {
        let trusted = trusting("127.0.0.1, 172.16.0.0/12, ::1, fd00::/8");
        for peer in ["127.0.0.1", "172.18.0.1", "::1", "fd12::5"] {
            assert!(trusted.contains(ip(peer)), "{peer}");
        }
        for peer in ["192.168.1.20", "127.0.0.2", "172.32.0.1", "::2", "fe00::1"] {
            assert!(!trusted.contains(ip(peer)), "{peer}");
        }
    }

    #[test]
    fn trusted_proxies_refuses_a_malformed_item_without_naming_it() {
        for item in [
            "proxy.example",
            "10.0.0.1/33",
            "::1/129",
            "10.0.0.1/",
            "10.0.0.1/x",
            "10.0.0.256",
            "10.0.0.1,",
            "10.0.0.1,,10.0.0.2",
            "[::1]",
            "10.0.0.1:80",
        ] {
            let error = trusted_proxies(Some(OsStr::new(item))).unwrap_err();
            let message = error.to_string();
            assert!(
                message.contains("http.trusted_proxies"),
                "{item}: {message}"
            );
            assert!(!message.contains(item), "{item}: {message}");
            assert!(!message.contains("proxy.example"), "{item}: {message}");
        }
    }

    #[test]
    fn trusted_proxies_match_only_within_a_family() {
        assert!(!trusting("::/0").contains(ip("10.0.0.1")));
        assert!(!trusting("0.0.0.0/0").contains(ip("fd00::1")));
    }

    #[test]
    fn trusted_proxies_match_ipv4_mapped_addresses_as_ipv4() {
        assert!(trusting("172.18.0.1").contains(ip("::ffff:172.18.0.1")));
        assert!(trusting("::ffff:172.18.0.1").contains(ip("172.18.0.1")));
        assert!(trusting("::ffff:172.16.0.0/108").contains(ip("172.18.0.1")));
        assert!(!trusting("::ffff:172.16.0.0/108").contains(ip("172.32.0.1")));
    }

    #[test]
    fn trusted_proxies_mask_ipv4_at_boundary_prefixes() {
        for (range, inside, outside) in [
            ("0.0.0.0/0", "255.255.255.255", None),
            ("128.0.0.0/1", "255.0.0.1", Some("127.255.255.255")),
            ("10.0.0.0/31", "10.0.0.1", Some("10.0.0.2")),
            ("10.0.0.1/32", "10.0.0.1", Some("10.0.0.0")),
        ] {
            let trusted = trusting(range);
            assert!(trusted.contains(ip(inside)), "{range} {inside}");
            if let Some(outside) = outside {
                assert!(!trusted.contains(ip(outside)), "{range} {outside}");
            }
        }
    }

    #[test]
    fn trusted_proxies_mask_ipv6_at_boundary_prefixes() {
        for (range, inside, outside) in [
            ("::/0", "ffff::1", None),
            ("8000::/1", "ffff::1", Some("7fff::1")),
            ("fd00::/127", "fd00::1", Some("fd00::2")),
            ("fd00::1/128", "fd00::1", Some("fd00::")),
        ] {
            let trusted = trusting(range);
            assert!(trusted.contains(ip(inside)), "{range} {inside}");
            if let Some(outside) = outside {
                assert!(!trusted.contains(ip(outside)), "{range} {outside}");
            }
        }
    }

    #[test]
    fn web_root_resolves_a_symbolic_link_once() {
        let parent = std::env::temp_dir().join(format!("sidereal-web-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(parent.join("build")).unwrap();
        std::fs::write(parent.join("build/index.html"), "<!doctype html>").unwrap();
        std::os::unix::fs::symlink(parent.join("build"), parent.join("current")).unwrap();
        assert_eq!(
            web_root(Some(parent.join("current").as_os_str())),
            Ok(Some(parent.join("build")))
        );
        std::fs::remove_dir_all(&parent).unwrap();
    }

    /// Folders under one throwaway parent, removed afterwards.
    fn overlap_case(name: &str, check: impl FnOnce(&Path)) {
        let parent =
            std::env::temp_dir().join(format!("sidereal-overlap-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        check(&parent);
        std::fs::remove_dir_all(&parent).unwrap();
    }

    /// Checks `web` resolved once, as startup resolves `http.web_root`.
    fn overlap(storage: &Path, web: &Path) -> Result<(), OverlapError> {
        let web = std::fs::canonicalize(web).unwrap();
        check_overlap(&StorageRoot::new(storage).unwrap(), &web)
    }

    #[test]
    fn web_root_overlap_refuses_the_same_folder() {
        overlap_case("same", |parent| {
            let error = overlap(parent, parent).unwrap_err();
            assert!(error.to_string().contains("storage.root"), "{error}");
            assert!(error.to_string().contains("http.web_root"), "{error}");
        });
    }

    #[test]
    fn web_root_overlap_refuses_storage_inside_the_web_root() {
        overlap_case("inside", |parent| {
            std::fs::create_dir(parent.join("storage")).unwrap();
            assert!(overlap(&parent.join("storage"), parent).is_err());
        });
    }

    #[test]
    fn web_root_overlap_refuses_a_web_root_inside_storage() {
        overlap_case("holds", |parent| {
            std::fs::create_dir(parent.join("web")).unwrap();
            assert!(overlap(parent, &parent.join("web")).is_err());
        });
    }

    #[test]
    fn web_root_overlap_refuses_storage_linked_to_the_web_root() {
        overlap_case("link", |parent| {
            std::fs::create_dir(parent.join("web")).unwrap();
            std::os::unix::fs::symlink(parent.join("web"), parent.join("storage")).unwrap();
            assert!(overlap(&parent.join("storage"), &parent.join("web")).is_err());
        });
    }

    #[test]
    fn web_root_overlap_compares_the_resolved_root_it_is_given() {
        // Startup resolves http.web_root once. A folder replaced by a link after
        // that must not change which folder the check compares.
        overlap_case("resolved", |parent| {
            let parent = std::fs::canonicalize(parent).unwrap();
            std::fs::create_dir(parent.join("storage")).unwrap();
            let storage = StorageRoot::new(&parent.join("storage")).unwrap();
            std::os::unix::fs::symlink(parent.join("storage"), parent.join("web")).unwrap();
            assert_eq!(check_overlap(&storage, &parent.join("web")), Ok(()));
        });
    }

    #[test]
    fn web_root_overlap_allows_separate_folders() {
        overlap_case("separate", |parent| {
            std::fs::create_dir(parent.join("web")).unwrap();
            std::fs::create_dir(parent.join("web-storage")).unwrap();
            assert_eq!(
                overlap(&parent.join("web-storage"), &parent.join("web")),
                Ok(())
            );
        });
    }

    #[test]
    fn storage_root_is_optional_but_never_blank() {
        use sidereal_core::storage::Problem;
        assert!(storage_root(None).unwrap().is_none());
        let root =
            std::env::temp_dir().join(format!("sidereal-storage-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (value, problem) in [
            (OsStr::new(""), Problem::NotAbsolute),
            (OsStr::new("relative/storage"), Problem::NotAbsolute),
            (root.as_os_str(), Problem::Missing),
        ] {
            assert_eq!(storage_root(Some(value)).unwrap_err().problem(), &problem);
        }
        assert!(!root.exists());
        std::fs::create_dir(&root).unwrap();
        assert_eq!(
            storage_root(Some(root.as_os_str()))
                .unwrap()
                .unwrap()
                .path(),
            root
        );
        std::fs::remove_dir(&root).unwrap();
    }
}
