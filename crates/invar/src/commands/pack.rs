use std::fs;

use color_eyre::eyre::Report;
use inquire::validator::{StringValidator, Validation};
use invar_pack::Pack;
use invar_pack::instance::version::{LoaderVersion, MinecraftVersion};
use invar_pack::instance::{Instance, Loader};
use invar_pack::settings::Settings;
use invar_repository::LocalRepository;
use invar_repository::persist::PersistedEntity;
use semver::Version;
use strum::IntoEnumIterator;

use crate::cli::PackAction;

const DEFAULT_PACK_VERSION: Version = Version::new(0, 1, 0);
const VERSION_WARNING: &str = "Version verification is not implemented. Entering a non-existent version may result in an unusable modpack.";

pub(super) fn run(action: PackAction) -> Result<(), Report> {
    match action {
        PackAction::Show => {
            let local_repository = LocalRepository::discover(".")?;
            println!("{}", serde_yml::to_string(&local_repository.pack)?);
            Ok(())
        }
        PackAction::Export => {
            let local_repository = LocalRepository::discover(".")?;
            local_repository.export_pack()?;
            Ok(())
        }
        PackAction::SetupDirectories => {
            let local_repository = LocalRepository::discover(".")?;
            local_repository.setup_directories()?;
            Ok(())
        }
        PackAction::Setup {
            name,
            minecraft_version,
            loader,
            loader_version,
            overwrite,
        } => setup_pack(name, minecraft_version, loader, loader_version, overwrite),
    }
}

fn setup_pack(
    name: Option<String>,
    minecraft_version: Option<MinecraftVersion>,
    loader: Option<Loader>,
    loader_version: Option<Version>,
    overwrite: bool,
) -> Result<(), Report> {
    let root_directory = std::env::current_dir()?;
    if !overwrite
        && let message = "A pack already exists in this directory, are you sure you wish to overwrite it with a new one?"
        && fs::exists(Pack::path_in(&root_directory)).is_ok_and(|exists| exists)
        && !inquire::Confirm::new(message)
            .with_placeholder("yes/no")
            .prompt()
            .unwrap_or(false)
    {
        tracing::info!("Pack overwrite not confirmed, exiting");
        return Ok(());
    }

    let name = name.unwrap_or_else(|| {
        inquire::Text::new("Modpack name:")
            .with_validator(non_empty_validator("Please enter a non-empty name"))
            .prompt()
            .unwrap()
            .trim()
            .to_string()
    });
    let minecraft_version = minecraft_version.unwrap_or_else(|| {
        inquire::CustomType::new("Minecraft version:")
            .with_placeholder("X.X.X")
            .with_help_message(VERSION_WARNING)
            .with_error_message("That's not a valid semantic version.")
            .prompt()
            .unwrap()
    });
    let loader = loader.unwrap_or_else(|| {
        inquire::Select::new("Modloader:", Loader::iter().collect::<Vec<_>>())
            .prompt()
            .unwrap()
    });
    let loader_version: LoaderVersion = match loader {
        Loader::Minecraft => LoaderVersion::from(minecraft_version.clone()),
        _ => loader_version.map_or_else(
            || {
                inquire::CustomType::new("Modloader version:")
                    .with_placeholder("X.X.X")
                    .with_help_message(VERSION_WARNING)
                    .with_error_message("That's not a valid semantic version.")
                    .prompt()
                    .unwrap()
            },
            LoaderVersion::Semantic,
        ),
    };
    let pack = Pack {
        name,
        version: DEFAULT_PACK_VERSION,
        instance: Instance::new(minecraft_version, loader, loader_version),
        settings: Settings::default(),
        local_components: vec![],
    };

    LocalRepository::init(root_directory, pack)?;

    Ok(())
}

fn non_empty_validator(error_msg: &str) -> impl StringValidator + '_ {
    |input: &str| match input.trim().is_empty() {
        true => Ok(Validation::Invalid(error_msg.into())),
        false => Ok(Validation::Valid),
    }
}
