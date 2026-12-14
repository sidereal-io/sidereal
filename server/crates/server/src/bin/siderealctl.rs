//! `siderealctl`: run on the box, with the server's database settings from
//! the same `sidereal.toml`.
use sidereal_server::{
    config::load_database_config,
    siderealctl::{run, terminal::Console},
};
use std::{io, process::ExitCode};

#[tokio::main]
async fn main() -> ExitCode {
    ExitCode::from(
        run(
            std::env::args().skip(1),
            load_database_config,
            &mut Console::stdio(),
            &mut io::stdout(),
            &mut io::stderr(),
        )
        .await,
    )
}
