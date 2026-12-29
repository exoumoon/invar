#![feature(normalize_lexically)]

mod cli;
mod commands;
mod diagnostics;

use clap::Parser;
use color_eyre::eyre::Report;

use crate::cli::Options;

fn main() -> Result<(), Report> {
    diagnostics::install()?;
    commands::run(Options::parse().subcommand)
}
