use color_eyre::eyre::{Context, Report};
use color_eyre::{Section, eyre};
use invar_repository::LocalRepository;

use crate::cli::ComponentAction;

mod add;
mod list;

pub(super) fn run(action: ComponentAction) -> Result<(), Report> {
    match action {
        ComponentAction::List {
            clientside,
            serverside,
            local_source,
            remote_source,
        } => list::run(clientside, serverside, local_source, remote_source),
        ComponentAction::Add {
            ids,
            local,
            url,
            forced_category,
        } => add::run(ids, local, url, forced_category),
        ComponentAction::Remove { ids } => {
            let mut local_repository = LocalRepository::open_at_git_root()?;
            for id in ids {
                local_repository
                    .remove_components(&id)
                    .wrap_err(format!("Failed to remove component {id:?}"))?;
            }
            Ok(())
        }
        ComponentAction::Update { .. } => {
            let error = eyre::eyre!("Updating components isn't yet implemented")
                .with_note(|| "This will be implemented in a future version of Invar.")
                .with_suggestion(|| "Remove and re-add this component to update it.");
            Err(error)
        }
    }
}
