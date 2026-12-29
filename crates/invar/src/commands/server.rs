use color_eyre::eyre::{Context, Report};
use invar_server::Server;
use invar_server::docker_compose::DockerCompose;

use crate::cli::ServerAction;

pub(super) fn run(action: &ServerAction) -> Result<(), Report> {
    match action {
        ServerAction::Setup => DockerCompose::setup()
            .map(|_| ())
            .wrap_err("Failed to setup the server"),
    }
}
