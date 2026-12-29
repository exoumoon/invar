use std::io;

use clap::CommandFactory;
use color_eyre::eyre::Report;
use tracing::instrument;

use crate::cli::{Options, Shell, Subcommand};

mod component;
mod pack;
mod repo;
mod server;

#[instrument]
pub fn run(subcommand: Subcommand) -> Result<(), Report> {
    match subcommand {
        Subcommand::Pack { action } => pack::run(action),
        Subcommand::Component { action } => component::run(action),
        Subcommand::Server { action } => server::run(&action),
        Subcommand::Repo { action } => repo::run(&action),
        Subcommand::Completions { shell } => completions(shell),
    }
}

#[expect(clippy::unnecessary_wraps, reason = "looks ugly in run() otherwise")]
fn completions(shell: Shell) -> Result<(), Report> {
    let mut command = Options::command();
    let bin_name = env!("CARGO_CRATE_NAME");
    let mut stdout = io::stdout();
    clap_complete::generate(shell, &mut command, bin_name, &mut stdout);

    Ok(())
}
