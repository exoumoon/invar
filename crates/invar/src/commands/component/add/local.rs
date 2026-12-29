use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use color_eyre::eyre::{Context, ContextCompat, Report};
use invar_component::{
    Category, Component, Env, Id, LocalComponent, LocalComponentEntry, RuntimeDirectory, Source,
    TagInformation,
};
use invar_repository::LocalRepository;

pub(super) fn add_component(
    local_repository: &mut LocalRepository,
    id: String,
    forced_category: Option<Category>,
) -> Result<(), Report> {
    // Keep relative source paths relative to the repository, not the process
    // working directory or the directory from which the CLI was invoked.
    let path = PathBuf::from(&id).normalize_lexically()?;
    let category = match forced_category {
        Some(forced_category) => forced_category,
        None => {
            let parent_dir = path
                .parent()
                .and_then(Path::file_name)
                .and_then(OsStr::to_str)
                .wrap_err("Failed to get the component's parent dir")?
                .parse::<RuntimeDirectory>()
                .wrap_err("Failed to auto-categorize the component")?;
            Category::from(parent_dir)
        }
    };

    let source = Source::Local(LocalComponent::from(LocalComponentEntry {
        source_path: path,
        runtime_path: None,
        category,
        environment: Env::client_and_server(),
    }));

    let component = Component {
        id: Id::from(id),
        source,
        environment: Env::client_and_server(),
        tags: TagInformation::untagged(), // TODO: Figure out tags.
        category,
    };

    local_repository.save_component(&component)?;
    Ok(())
}
