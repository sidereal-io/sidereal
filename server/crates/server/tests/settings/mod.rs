//! Black-box tests for the `settings` spec: the server binary started with
//! a `sidereal.toml`, the environment and its arguments.
use super::*;
use common::{assert_no_default_config, clean_command, DEFAULT_CONFIG};
use sqlx::ConnectOptions;
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Stdio},
    sync::{Arc, Mutex},
    time::Instant,
};

/// A server that printed its listening address. Killed when dropped.
struct Running {
    child: Child,
    port: u16,
    stderr: Arc<Mutex<String>>,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl Running {
    /// Spawn `command` and wait up to 10 seconds for it to listen.
    fn start(mut command: Command) -> Self {
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (port_tx, port_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let port = BufReader::new(stdout)
                .read_line(&mut line)
                .ok()
                .and_then(|_| line.split_once("listening on "))
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .and_then(|addr| addr.parse::<std::net::SocketAddr>().ok())
                .map(|addr| addr.port());
            let _ = port_tx.send(port);
        });
        let stderr = Arc::new(Mutex::new(String::new()));
        let captured = stderr.clone();
        let mut pipe = child.stderr.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = pipe.read_to_string(&mut text);
            captured.lock().unwrap().push_str(&text);
        });
        let port = port_rx.recv_timeout(Duration::from_secs(10)).ok().flatten();
        let mut running = Self {
            child,
            port: 0,
            stderr,
            reader: Some(reader),
        };
        match port {
            Some(port) => running.port = port,
            None => {
                let stderr = running.stop();
                panic!("server did not listen: {stderr}");
            }
        }
        running
    }

    /// Stop the server and return all it wrote to stderr.
    fn stop(&mut self) -> String {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            reader.join().unwrap();
        }
        self.stderr.lock().unwrap().clone()
    }

    /// Send `GET path` from 127.0.0.1 with `headers`; return the status
    /// line's code and the body.
    fn get(&self, path: &str, headers: &str) -> (u16, String) {
        let mut socket = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(
            socket,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\n{headers}Connection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).unwrap();
        let status = response[9..12].parse().unwrap();
        let body = response
            .split_once("\r\n\r\n")
            .map(|(_, body)| body.to_owned())
            .unwrap_or_default();
        (status, body)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Run `command` to its end, failing if it takes 5 seconds.
fn finish_within_five_seconds(mut command: Command) -> std::process::Output {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            panic!("the server waited on its input for 5 seconds");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

fn stderr_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// A listener that records whether anything connected to it.
fn bait() -> (std::net::TcpListener, String) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!(
        "postgres://bait@127.0.0.1:{}/bait?sslmode=disable",
        listener.local_addr().unwrap().port()
    );
    (listener, url)
}

fn untouched(listener: &std::net::TcpListener) -> bool {
    matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
}

async fn table_count(options: &sqlx::postgres::PgConnectOptions) -> i64 {
    let mut conn = PgConnection::connect_with(options).await.unwrap();
    let count = sqlx::query_scalar(
        "SELECT count(*) FROM pg_tables WHERE schemaname NOT IN ('pg_catalog', 'information_schema')",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();
    count
}

fn url_of(db: &TestDatabase) -> String {
    db.options.to_url_lossy().to_string()
}

#[test]
fn the_server_reads_the_file_that_config_names() {
    let db = TestDatabase::new();
    let config = ConfigFile::database(&url_of(&db));
    let server = Running::start(config.command(SERVER));
    assert_eq!(
        server.get("/healthz", ""),
        (200, "{\"status\":\"ok\"}".into())
    );
}

#[test]
fn help_needs_no_config_file() {
    assert_no_default_config();
    let output = clean_command(SERVER).arg("--help").output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("--config"));
}

#[test]
fn an_unknown_argument_stops_the_server() {
    for args in [&["--port", "5000"][..], &["--config"], &["serve"]] {
        let output = clean_command(SERVER).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(stderr_of(&output).contains("--config"), "{args:?}");
    }
}

#[test]
fn an_environment_variable_does_not_move_the_file() {
    assert_no_default_config();
    let config = ConfigFile::database("postgres://localhost/unused");
    let (listener, url) = bait();
    let output = clean_command(SERVER)
        .env("SIDEREAL_CONFIG", &config.path)
        .env("SIDEREAL_DATABASE_URL", &url)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(stderr_of(&output).contains(DEFAULT_CONFIG));
    assert!(untouched(&listener), "a database connection was attempted");
}

#[test]
fn a_missing_file_stops_start_up_even_when_overrides_cover_it() {
    let (listener, url) = bait();
    let config = ConfigFile::raw("");
    let missing = config.folder().join("missing/sidereal.toml");
    let output = clean_command(SERVER)
        .arg("--config")
        .arg(&missing)
        .env("SIDEREAL_DATABASE_URL", &url)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = stderr_of(&output);
    assert!(stderr.contains(missing.to_str().unwrap()), "{stderr}");
    assert!(untouched(&listener), "a database connection was attempted");
}

#[test]
fn a_file_the_server_cannot_read() {
    use std::os::unix::fs::PermissionsExt;
    let config = ConfigFile::database("postgres://localhost/unused");
    std::fs::set_permissions(&config.path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&config.path).is_ok() {
        // Running as root, which reads any file: nothing to prove here.
        return;
    }
    let output = config.command(SERVER).output().unwrap();
    assert!(!output.status.success());
    assert!(stderr_of(&output).contains(config.path.to_str().unwrap()));
}

#[test]
fn a_named_pipe_given_as_the_config_file() {
    let config = ConfigFile::raw("");
    let pipe = config.folder().join("pipe.toml");
    assert!(std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap()
        .success());
    let mut command = clean_command(SERVER);
    command.arg("--config").arg(&pipe);
    let output = finish_within_five_seconds(command);
    assert!(!output.status.success());
    assert!(stderr_of(&output).contains(pipe.to_str().unwrap()));
}

#[test]
fn a_folder_given_as_the_config_file() {
    let config = ConfigFile::raw("");
    let mut command = clean_command(SERVER);
    command.arg("--config").arg(config.folder());
    let output = finish_within_five_seconds(command);
    assert!(!output.status.success());
    assert!(stderr_of(&output).contains(config.folder().to_str().unwrap()));
}

#[test]
fn the_server_says_which_settings_came_from_the_environment() {
    let db = TestDatabase::new();
    let url = url_of(&db);
    let config = ConfigFile::new(&[("http.port", "0")]);
    let mut command = config.command(SERVER);
    command.env("SIDEREAL_DATABASE_URL", &url);
    let stderr = Running::start(command).stop();
    assert!(
        stderr
            .lines()
            .any(|line| line == "settings from the environment: SIDEREAL_DATABASE_URL"),
        "{stderr}"
    );
    assert!(!stderr.contains(&url), "{stderr}");
    assert!(!stderr.contains("postgres://"), "{stderr}");
}

#[test]
fn no_override_prints_no_override_line() {
    let db = TestDatabase::new();
    let config = ConfigFile::database(&url_of(&db));
    let mut command = config.command(SERVER);
    // A host setting is Compose's, not the server's.
    command.env("SIDEREAL_HOST_PORT", "5080");
    let stderr = Running::start(command).stop();
    assert!(!stderr.contains("SIDEREAL_"), "{stderr}");
}

#[tokio::test]
async fn a_config_file_inside_the_web_root_stops_start_up() {
    let db = TestDatabase::new();
    let root = WebRoot::new("config-inside");
    let path = root.path.join("sidereal.toml");
    std::fs::write(
        &path,
        format!(
            "[http]\nport = 0\nweb_root = {}\n[database]\nurl = {}\n",
            quote(root.path.to_str().unwrap()),
            quote(&url_of(&db))
        ),
    )
    .unwrap();
    let output = clean_command(SERVER)
        .arg("--config")
        .arg(&path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = stderr_of(&output);
    assert!(stderr.contains(path.to_str().unwrap()), "{stderr}");
    assert!(stderr.contains("http.web_root"), "{stderr}");
    assert_eq!(table_count(&db.options).await, 0);
    // A link to the web root names the same folder once resolved.
    let link = root.path.parent().unwrap().join("web-link");
    std::os::unix::fs::symlink(&root.path, &link).unwrap();
    let linked = link.join("sidereal.toml");
    let output = clean_command(SERVER)
        .arg("--config")
        .arg(&linked)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(stderr_of(&output).contains("http.web_root"));
    assert_eq!(table_count(&db.options).await, 0);
}

#[test]
fn a_config_file_beside_the_web_root_starts() {
    let db = TestDatabase::new();
    let root = WebRoot::new("config-beside");
    let config = ConfigFile::new(&[
        ("http.port", "0"),
        ("http.web_root", &quote(root.path.to_str().unwrap())),
        ("database.url", &quote(&url_of(&db))),
    ]);
    let server = Running::start(config.command(SERVER));
    assert_eq!(server.get("/", ""), (200, common::INDEX.into()));
}

#[tokio::test]
async fn a_stale_database_url_is_ignored() {
    let a = TestDatabase::new();
    let b = TestDatabase::new();
    let config = ConfigFile::database(&url_of(&a));
    let mut command = config.command(SERVER);
    command.env("DATABASE_URL", url_of(&b));
    let server = Running::start(command);
    drop(server);
    assert!(table_count(&a.options).await > 0);
    assert_eq!(table_count(&b.options).await, 0);
}

#[test]
fn stale_server_variables_are_ignored() {
    let db = TestDatabase::new();
    let config = ConfigFile::database(&url_of(&db));
    let mut command = config.command(SERVER);
    command
        .env("SIDEREAL_TRUSTED_PROXIES", "127.0.0.1")
        .env("PORT", "1")
        .env("WEB_ROOT", "/nonexistent-distinctive-web-root")
        .env("STORAGE_ROOT", "relative-distinctive-storage");
    let mut server = Running::start(command);
    assert_eq!(
        server.get("/healthz", "X-Forwarded-For: 203.0.113.9\r\n").0,
        400
    );
    assert_eq!(server.get("/", "").0, 404);
    let stderr = server.stop();
    assert!(!stderr.contains("distinctive"), "{stderr}");
}

/// A config file's text, the environment, what stderr must name and what it
/// must not show.
type Case<'a> = (String, Vec<(&'a str, &'a str)>, Vec<String>, Vec<&'a str>);

#[tokio::test]
async fn bad_settings_stop_start_up_before_the_database() {
    let db = TestDatabase::new();
    let url = url_of(&db);
    let folder = ConfigFile::raw("");
    let pipe = folder.folder().join("db_url");
    assert!(std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap()
        .success());
    let big = folder.folder().join("big");
    std::fs::write(&big, vec![b'a'; 65537]).unwrap();
    let valid = format!("[database]\nurl = {}\n", quote(&url));
    let cases: Vec<Case> = vec![
        (
            format!("{valid}[http]\ntrusted_proxy = [\"198.51.100.77\"]\n"),
            vec![],
            vec!["http.trusted_proxy".into()],
            vec!["198.51.100.77"],
        ),
        (
            format!("{valid}[logging]\nlevel = \"debug\"\n"),
            vec![],
            vec!["logging".into()],
            vec![],
        ),
        (
            "[database]\nurl = \"postgres://u:hunter2secret@db/sidereal\n".into(),
            vec![],
            vec!["line 2".into()],
            vec!["hunter2secret"],
        ),
        (
            format!("{valid}[http]\nport = \"5000\"\n"),
            vec![],
            vec!["http.port".into()],
            vec![],
        ),
        (
            format!("{valid}[http]\nport = \"5000\"\n"),
            vec![("SIDEREAL_HTTP_PORT", "0")],
            vec!["http.port".into()],
            vec![],
        ),
        (
            format!("{valid}[http]\ntrusted_proxies = \"172.18.0.1\"\n"),
            vec![],
            vec!["http.trusted_proxies".into()],
            vec![],
        ),
        (
            format!("{valid}startup_timeout_seconds = 0\n"),
            vec![],
            vec!["database.startup_timeout_seconds".into()],
            vec![],
        ),
        (
            valid.clone(),
            vec![("SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS", "0")],
            vec!["SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS".into()],
            vec![],
        ),
        (
            valid.clone(),
            vec![("SIDEREAL_HTTP_PORT", "50a0")],
            vec!["SIDEREAL_HTTP_PORT".into()],
            vec!["50a0"],
        ),
        (
            "[database]\nurl = \"postgres://sidereal:${POSTGRES_PASSWORD}@db:5432/sidereal?sslmode=disable\"\n"
                .into(),
            vec![],
            vec!["POSTGRES_PASSWORD".into(), "database.url".into()],
            vec![],
        ),
        (
            "[database]\nurl = \"${file:/run/secrets/absent}\"\n".into(),
            vec![],
            vec!["/run/secrets/absent".into(), "database.url".into()],
            vec![],
        ),
        (
            "[database]\nurl = \"${file:secrets/db_url}\"\n".into(),
            vec![],
            vec!["database.url".into()],
            vec![],
        ),
        (
            "[database]\nurl = \"postgres://u:${PASSWORD@db/sidereal\"\n".into(),
            vec![],
            vec!["database.url".into()],
            vec![],
        ),
        (
            format!("[database]\nurl = \"${{file:{}}}\"\n", pipe.display()),
            vec![],
            vec![pipe.display().to_string(), "database.url".into()],
            vec![],
        ),
        (
            format!("[database]\nurl = \"${{file:{}}}\"\n", big.display()),
            vec![],
            vec![big.display().to_string(), "database.url".into()],
            vec![],
        ),
        (
            "[http]\nport = 0\n".into(),
            vec![],
            vec!["database.url".into()],
            vec![],
        ),
    ];
    for (text, vars, named, hidden) in cases {
        let config = ConfigFile::raw(&text);
        let mut command = config.command(SERVER);
        command.envs(vars.iter().copied());
        let output = finish_within_five_seconds(command);
        assert!(!output.status.success(), "{text}");
        let stderr = stderr_of(&output);
        for name in &named {
            assert!(stderr.contains(name.as_str()), "{text}: {stderr}");
        }
        for value in hidden {
            assert!(!stderr.contains(value), "{text}: {stderr}");
        }
        assert!(!stderr.contains(&url), "{text}: {stderr}");
    }
    assert_eq!(table_count(&db.options).await, 0);
}

#[test]
fn references_and_overrides_reach_the_database() {
    let db = TestDatabase::new();
    let url = url_of(&db);
    let password = db.options.to_url_lossy().password().unwrap().to_owned();
    // The URL crate would percent-encode `{` and `}`, so the reference is
    // put in place of the password by hand.
    let referenced = url.replacen(&format!(":{password}@"), ":${POSTGRES_PASSWORD}@", 1);
    assert_ne!(referenced, url);
    let secret = ConfigFile::raw("");
    let secret_path = secret.folder().join("db_url");
    std::fs::write(&secret_path, format!("{url}\n")).unwrap();
    let file_reference = format!("${{file:{}}}", secret_path.display());
    for (settings, vars) in [
        (
            vec![
                ("http.port", "0".to_owned()),
                ("database.url", quote(&referenced)),
            ],
            vec![("POSTGRES_PASSWORD", password.as_str())],
        ),
        (
            vec![
                ("http.port", "0".into()),
                ("database.url", quote(&file_reference)),
            ],
            vec![],
        ),
        (
            vec![("http.port", "0".into())],
            vec![("SIDEREAL_DATABASE_URL", url.as_str())],
        ),
        (
            vec![
                ("http.port", "0".into()),
                ("database.url", quote("${file:/run/secrets/absent}")),
            ],
            vec![("SIDEREAL_DATABASE_URL", url.as_str())],
        ),
        (
            vec![
                ("http.port", "0".into()),
                ("database.url", quote(&url)),
                ("database.startup_timeout_seconds", "0".into()),
            ],
            vec![("SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS", "30")],
        ),
    ] {
        let settings: Vec<(&str, &str)> = settings.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let config = ConfigFile::new(&settings);
        let mut command = config.command(SERVER);
        command.envs(vars.iter().copied());
        let mut server = Running::start(command);
        assert_eq!(
            server.get("/readyz", ""),
            (200, "{\"status\":\"ready\"}".into()),
            "{settings:?}"
        );
        let stderr = server.stop();
        assert!(!stderr.contains("/run/secrets/absent"), "{stderr}");
    }
}

#[test]
fn the_environment_wins_over_the_file() {
    let db = TestDatabase::new();
    let free = || {
        std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    };
    let (file_port, env_port) = (free(), free());
    let config = ConfigFile::new(&[
        ("http.port", &file_port.to_string()),
        ("database.url", &quote(&url_of(&db))),
    ]);
    let mut command = config.command(SERVER);
    command.env("SIDEREAL_HTTP_PORT", env_port.to_string());
    let server = Running::start(command);
    assert_eq!(server.port, env_port);
}
