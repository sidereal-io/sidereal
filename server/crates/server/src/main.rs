//! Read `sidereal.toml`, check the web and storage roots, then initialize
//! PostgreSQL, pair storage and recover unfinished processing goals, before
//! binding any HTTP listener.
use sidereal_core::{
    database::{initialize, initialize_with_storage},
    storage::objects::ObjectStore,
};
use sidereal_server::{
    access::{
        relay,
        sweep::{sweep, Schedule},
    },
    app_with_library,
    config::{
        check_config_outside, check_overlap, read_config_file, server_args,
        settings::{read_reference, Settings},
        storage_root, web_root, DatabaseConfig, ServerArgs, UsageError, SERVER_USAGE,
    },
    processing::recover,
    storage::cleanup_lines,
    with_trusted_proxies, with_web_root, Library, Log, Tuning,
};
use std::{net::SocketAddr, path::Path};

#[tokio::main]
async fn main() {
    // The command line is checked before any setting is read.
    let config = match server_args(std::env::args_os().skip(1)) {
        Ok(ServerArgs::Run { config }) => config,
        Ok(ServerArgs::Help) => {
            print!("{SERVER_USAGE}");
            return;
        }
        Err(UsageError) => {
            eprint!("{SERVER_USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(error) = run(&config).await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

async fn run(config_file: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let text = read_config_file(config_file)?;
    let settings = Settings::load(
        config_file,
        &text,
        &|name| std::env::var_os(name),
        &read_reference,
    )?;
    // Before the database connection, which may then fail: the names show
    // where a setting came from, and never the values.
    if !settings.overrides.is_empty() {
        eprintln!(
            "settings from the environment: {}",
            settings.overrides.join(", ")
        );
    }
    // A start that cannot serve its web shell or reach its storage directory
    // must not change the database first.
    // Both folders are resolved once, here, and only the resolved folders
    // are used from now on.
    let web_root = web_root(settings.web_root.as_deref().map(Path::as_os_str))?;
    let storage = storage_root(settings.storage_root.as_deref().map(Path::as_os_str))?;
    if let (Some(storage), Some(web_root)) = (&storage, &web_root) {
        check_overlap(storage, web_root)?;
    }
    if let Some(web_root) = &web_root {
        check_config_outside(config_file, web_root)?;
    }
    let (allowed_origins, trusted_proxies) = (settings.allowed_origins, settings.trusted_proxies);
    let config = DatabaseConfig::from_settings(&settings.database)?;
    let (options, startup, migration) = (
        config.options,
        config.startup_timeout,
        config.migration_timeout,
    );
    let (database, objects) = match &storage {
        Some(storage) => {
            let (database, paired, cleanup) =
                initialize_with_storage(options, startup, migration, storage).await?;
            for line in cleanup_lines(&cleanup) {
                eprintln!("{line}");
            }
            // The store opens the folder pairing checked and confirms its
            // marker again, so a folder swapped in meanwhile stops startup.
            match ObjectStore::open(storage, paired) {
                Ok(objects) => (database, Some(objects)),
                Err(error) => {
                    database.close().await;
                    return Err(error.into());
                }
            }
        }
        None => (initialize(options, startup, migration).await?, None),
    };
    // Before the server answers: runs a stopped server left `running` are
    // recorded failed, and every unfinished goal goes back in the queue, or
    // is blocked when there is no managed storage. A server that cannot
    // write these rows cannot carry out goals either.
    let library = Library::new(objects);
    if let Err(error) = recover(&database, &library, &Log::default()).await {
        database.close().await;
        return Err(format!("processing goals could not be recovered: {error}").into());
    }
    if relay(&database, Log::default()).await.is_err() {
        database.close().await;
        return Err(
            "database unavailable: cannot listen for security events from siderealctl".into(),
        );
    }
    sweep(database.clone(), Schedule::HOURLY, Log::default());
    // A failed read does not stop startup: the claim route reports it as 503.
    if database.claim_open().await == Ok(true) {
        eprintln!("instance unclaimed: open the web shell and claim it");
    }
    let addr = SocketAddr::from(([0, 0, 0, 0], settings.port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(error) => {
            database.close().await;
            return Err(error.into());
        }
    };
    let addr = listener.local_addr()?;
    println!(
        "sidereal-server listening on {addr} (core abi {}, astro pack abi {})",
        sidereal_core::abi_version(),
        sidereal_pack_astro::abi_version()
    );
    let app = with_trusted_proxies(
        with_web_root(
            app_with_library(
                database.clone(),
                allowed_origins,
                Tuning::default(),
                library,
            ),
            web_root.as_deref(),
        ),
        trusted_proxies,
    );
    // The peer's address decides whether its forwarded headers are believed.
    let result = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await;
    database.close().await;
    result?;
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("install termination handler");
        tokio::select! { _=tokio::signal::ctrl_c()=>{}, _=terminate.recv()=>{} }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
