//! The ordin server program (OrdinServer.md): parses its command line, reads its environment once,
//! holds its data root and runs one command.

// The setup commands' arguments are read by the team profile only.
#[cfg_attr(not(feature = "team-profile"), allow(dead_code))]
mod cli;
// A running server is the team profile's until the other profiles are built (plan 48 FU-001).
#[cfg(feature = "team-profile")]
mod backup;
#[cfg_attr(not(feature = "team-profile"), allow(dead_code))]
mod control;
mod data_root;
mod env;
mod error;
#[cfg(feature = "team-profile")]
mod http;
#[cfg(feature = "team-profile")]
mod notify;
mod profile;
mod run;
#[cfg(feature = "team-profile")]
mod setup;
#[cfg_attr(not(feature = "team-profile"), allow(dead_code))]
mod stop;
#[cfg(feature = "team-profile")]
mod team;
#[cfg(feature = "team-profile")]
mod team_api;

use std::process::ExitCode;

use clap::Parser as _;

use crate::error::{ServerError, EXIT_UNEXPECTED};

/// Exit status of wrong usage (clap's usage text on standard error).
const EXIT_USAGE: u8 = 2;

// spec: ordin-desktop/components/OrdinServer#SERVER_ENV_INVALID
fn main() -> ExitCode {
    // `--version` and `--help` print and exit 0 before anything else; wrong usage exits 2.
    let cli = match cli::Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return ExitCode::from(if e.use_stderr() { EXIT_USAGE } else { 0 });
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(_) => return fail(ServerError::unexpected("the async runtime cannot start")),
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        runtime.block_on(run::run(cli.command))
    }));
    match outcome {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(e)) => fail(e),
        Err(_) => ExitCode::from(EXIT_UNEXPECTED),
    }
}

fn fail(e: ServerError) -> ExitCode {
    eprintln!("{}", e.line());
    ExitCode::from(e.exit)
}
