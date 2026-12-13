//! Check the web and storage roots, then initialize PostgreSQL and pair
//! storage, before binding any HTTP listener.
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
        allowed_origins_from_env, check_overlap, storage_root_from_env, trusted_proxies_from_env,
        web_root_from_env, DatabaseConfig,
    },
    settings,
    storage::cleanup_lines,
    with_trusted_proxies, with_web_root, Library, Log, Tuning,
};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // A name from before the setting scheme stops the start before any
    // setting is read, so it is never silently ignored.
    settings::refuse_old_names(|name| std::env::var_os(name))?;
    // A start that cannot serve its web shell or reach its storage directory
    // must not change the database first.
    // Both folders are resolved once, here, and only the resolved folders
    // are used from now on.
    let web_root = web_root_from_env()?;
    let storage = storage_root_from_env()?;
    if let (Some(storage), Some(web_root)) = (&storage, &web_root) {
        check_overlap(storage, web_root)?;
    }
    let allowed_origins = allowed_origins_from_env()?;
    let trusted_proxies = trusted_proxies_from_env()?;
    let config = DatabaseConfig::from_env()?;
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
    let port = std::env::var(settings::HTTP_PORT)
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(5000);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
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
                Library::new(objects),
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
