use std::path::PathBuf;

use color_eyre::eyre::{self, Context, Report};
use inquire::validator::Validation;
use invar_component::{
    Category, Component, Env, Id, RemoteComponent, Requirement, Source, TagInformation,
};
use invar_repository::{LocalRepository, download};
use spinach::Spinner;
use strum::IntoEnumIterator;
use url::Url;

pub(super) fn add_component(
    local_repository: &mut LocalRepository,
    url: &str,
    forced_category: Option<Category>,
) -> Result<(), Report> {
    let download_url = Url::parse(url).wrap_err("Failed to parse the download URL")?;
    if !download_url.username().is_empty() || download_url.password().is_some() {
        eyre::bail!("Download URLs must not contain credentials: the URL is persisted in the pack");
    }

    let spinner = Spinner::new("Downloading component and computing hashes").start();
    let metadata = match download::fetch_metadata(&download_url) {
        Ok(metadata) => metadata,
        Err(error) => {
            spinner.text("Download failed").failure();
            return Err(error.into());
        }
    };
    spinner.text("Download metadata acquired").success();

    let mut file_name_prompt =
        inquire::Text::new("Component file name:").with_validator(file_name_validator);
    if let Some(suggested) = metadata
        .suggested_file_name
        .as_deref()
        .filter(|name| is_file_name(name))
    {
        file_name_prompt = file_name_prompt.with_default(suggested);
    }
    let file_name = PathBuf::from(file_name_prompt.prompt()?.trim());

    let default_id = file_name
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let mut id_prompt = inquire::Text::new("Component ID:").with_validator(file_name_validator);
    if is_file_name(default_id) {
        id_prompt = id_prompt.with_default(default_id);
    }
    let id = Id::from(id_prompt.prompt()?);
    if local_repository
        .components()?
        .iter()
        .any(|component| component.id == id)
    {
        eyre::bail!("A component with ID {id:?} is already installed");
    }

    let category = match forced_category {
        Some(category) => category,
        None => inquire::Select::new("Component category:", Category::iter().collect()).prompt()?,
    };

    let requirements = vec![
        Requirement::Required,
        Requirement::Optional,
        Requirement::Unsupported,
    ];
    let client = inquire::Select::new("Client-side requirement:", requirements.clone()).prompt()?;
    let server = inquire::Select::new("Server-side requirement:", requirements).prompt()?;
    if client == Requirement::Unsupported && server == Requirement::Unsupported {
        eyre::bail!("The component must support at least one environment");
    }

    let component = Component {
        id,
        category,
        tags: TagInformation::untagged(),
        environment: Env { client, server },
        source: Source::Remote(RemoteComponent {
            download_url,
            file_name,
            file_size: metadata.file_size,
            version_id: None,
            hashes: metadata.hashes,
        }),
    };
    local_repository.save_component(&component)?;

    Ok(())
}

fn is_file_name(input: &str) -> bool {
    let input = input.trim();
    !input.is_empty()
        && !matches!(input, "." | "..")
        && !input.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*'])
        && !input.chars().any(char::is_control)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "Required by Inquire's StringValidator interface"
)]
fn file_name_validator(input: &str) -> Result<Validation, inquire::CustomUserError> {
    if is_file_name(input) {
        Ok(Validation::Valid)
    } else {
        Ok(Validation::Invalid(
            "Please enter a valid, non-empty file name without path separators".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::is_file_name;

    #[test]
    fn names_must_be_single_path_components() {
        for invalid in [
            "",
            "  ",
            ".",
            "..",
            "../mod.jar",
            "/mod.jar",
            "dir\\mod.jar",
            "C:mod.jar",
            "a\0b",
        ] {
            assert!(!is_file_name(invalid), "{invalid:?}");
        }
        for valid in ["mod.jar", "My Resource Pack.zip", "some-config.toml"] {
            assert!(is_file_name(valid), "{valid:?}");
        }
    }
}
