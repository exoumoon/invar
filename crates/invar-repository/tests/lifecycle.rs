use std::fs;

use color_eyre::eyre::Report;
use invar_component::RuntimeDirectory;
use invar_pack::Pack;
use invar_pack::instance::{Instance, Loader};
use invar_pack::settings::{Settings, VcsMode};
use invar_repository::LocalRepository;
use invar_repository::persist::PersistedEntity;
use semver::Version;
use strum::IntoEnumIterator;
use tempdir::TempDir;

// Repository operations currently change the process's working directory.
// Keep this lifecycle test in its own integration-test executable.
#[test]
fn repository_lifecycle() -> Result<(), Report> {
    let original_directory = std::env::current_dir()?;
    let directory = TempDir::new("invar-repository-lifecycle")?;
    let pack = Pack {
        name: "test-pack".into(),
        version: Version::new(0, 1, 0),
        instance: Instance::new("1.20.1".into(), Loader::Forge, "47.3.22".into()),
        settings: Settings {
            vcs_mode: VcsMode::Manual,
        },
        local_components: vec![],
    };

    let mut repo = LocalRepository::init(directory.path(), pack.clone())?;
    assert_eq!(Pack::read()?, pack);
    assert!(repo.git_repository.head().is_err());
    for runtime_directory in RuntimeDirectory::iter() {
        assert!(
            repo.root_directory
                .join(runtime_directory.to_string())
                .join(".gitkeep")
                .exists()
        );
    }

    // Configure the isolated repository instead of relying on the user's Git
    // config.
    let mut config = repo.git_repository.config()?;
    config.set_str("user.name", "Invar Test")?;
    config.set_str("user.email", "test@example.invalid")?;
    repo.pack.settings.vcs_mode = VcsMode::TrackComponents;
    repo.pack.write()?;
    repo.setup()?;
    let initial_commit = repo.git_repository.head()?.peel_to_commit()?.id();

    // Reinitializing an existing repository must not rewrite its history.
    let mut repo = LocalRepository::init(directory.path(), repo.pack)?;
    assert_eq!(
        repo.git_repository.head()?.peel_to_commit()?.id(),
        initial_commit
    );

    let mods = repo.root_directory.join("mods");
    fs::remove_dir_all(&mods)?;
    repo.setup_directories()?;
    assert!(mods.join(".gitkeep").exists());
    assert_eq!(
        repo.git_repository.head()?.peel_to_commit()?.id(),
        initial_commit
    );

    let initial_export = repo.export_pack()?;
    assert!(initial_export.exists());
    let latest = repo.latest_modpack_path();
    assert_eq!(fs::read(&latest)?, fs::read(&initial_export)?);

    repo.pack.version = Version::new(0, 2, 0);
    let next_export = repo.export_pack()?;
    assert_ne!(initial_export, next_export);
    assert_eq!(fs::read(&latest)?, fs::read(&next_export)?);
    assert!(initial_export.exists());

    std::env::set_current_dir(original_directory)?;
    Ok(())
}
