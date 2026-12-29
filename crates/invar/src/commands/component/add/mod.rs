use color_eyre::eyre::Report;
use invar_component::Category;
use invar_repository::{LocalRepository, ModrinthRepository};

mod local;
mod modrinth;
mod url;

pub(super) fn run(
    ids: Vec<String>,
    local: bool,
    url: bool,
    forced_category: Option<Category>,
) -> Result<(), Report> {
    let mut local_repository = LocalRepository::open_at_git_root()?;

    if local {
        for id in ids {
            local::add_component(&mut local_repository, id, forced_category)?;
        }
    } else if url {
        for id in ids {
            url::add_component(&mut local_repository, &id, forced_category)?;
        }
    } else {
        let modrinth_repository = ModrinthRepository::new();
        for id in ids {
            modrinth::add_component(
                &mut local_repository,
                &modrinth_repository,
                &id,
                forced_category,
            )?;
        }
    }
    Ok(())
}
