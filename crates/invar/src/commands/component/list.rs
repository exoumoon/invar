use std::path::PathBuf;

use color_eyre::eyre::Report;
use color_eyre::owo_colors::OwoColorize;
use invar_component::{Category, Component, Requirement};
use invar_repository::LocalRepository;
use itertools::Itertools;

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "Mirrors four independent CLI flags"
)]
pub(super) fn run(
    clientside: bool,
    serverside: bool,
    local_source: bool,
    remote_source: bool,
) -> Result<(), Report> {
    let local_repository = LocalRepository::open_at_git_root()?;
    let components = local_repository
        .components()?
        .into_iter()
        .filter(|component| {
            let matches_env_filter = (!clientside
                || component.environment.client != Requirement::Unsupported)
                && (!serverside || component.environment.server != Requirement::Unsupported);
            let matches_source_filter = (!local_source || component.source.is_local())
                && (!remote_source || component.source.is_remote());
            matches_env_filter && matches_source_filter
        })
        .collect::<Vec<_>>();
    for component @ Component {
        id,
        category,
        environment,
        source,
        tags: _,
    } in components
        .iter()
        .sorted_by_key(|component| (component.category, component.id.as_str()))
    {
        match category {
            Category::Mod => eprint!("{:>48}", id.purple().bold()),
            Category::Resourcepack => eprint!("{:>48}", id.bold().green()),
            Category::Shader => eprint!("{:>48}", id.bold().cyan()),
            Category::Datapack => eprint!("{:>48}", id.bold().red()),
            Category::Config => eprint!("{:>48}", id.bold().yellow()),
        }

        eprint!(
            " [{source} {category}] ({environment}) runtime_path: {runtime_path:?} ",
            source = source.cyan(),
            category = category.blue().bold(),
            environment = environment.blue(),
            runtime_path = PathBuf::from(component.runtime_path())
                .display()
                .bright_black(),
        );

        eprintln!(/* line termination */);
    }

    let total = components.len();
    let remote = components
        .iter()
        .filter(|component| component.source.is_remote())
        .count();
    let local = components
        .iter()
        .filter(|component| component.source.is_local())
        .count();
    eprintln!(
        "{total:>35} total components ({remote} remote, {local} local)",
        total = total.bold(),
        remote = remote.bold(),
        local = local.bold(),
    );

    Ok(())
}
