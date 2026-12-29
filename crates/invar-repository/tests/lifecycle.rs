use std::fs;
use std::io::Read;
use std::path::Path;

use color_eyre::eyre::Report;
use invar_component::{
    Category, Component, Env, LocalComponentEntry, RuntimeDirectory, Source, TagInformation,
};
use invar_pack::Pack;
use invar_pack::instance::{Instance, Loader};
use invar_pack::settings::{Settings, VcsMode};
use invar_repository::persist::PersistedEntity;
use invar_repository::{Error, LocalRepository};
use semver::Version;
use strum::IntoEnumIterator;
use tempdir::TempDir;

fn test_pack(name: &str) -> Pack {
    Pack {
        name: name.into(),
        version: Version::new(0, 1, 0),
        instance: Instance::new("1.20.1".into(), Loader::Forge, "47.3.22".into()),
        settings: Settings {
            vcs_mode: VcsMode::Manual,
        },
        local_components: vec![],
    }
}

fn start_tracking(repo: &mut LocalRepository) -> Result<(), Report> {
    // Configure the isolated repository instead of relying on the user's Git
    // config.
    let mut config = repo.git_repository.config()?;
    config.set_str("user.name", "Invar Test")?;
    config.set_str("user.email", "test@example.invalid")?;
    repo.pack.settings.vcs_mode = VcsMode::TrackComponents;
    repo.pack.write_to(&repo.root_directory)?;
    repo.setup()?;
    Ok(())
}

#[test]
fn repository_lifecycle() -> Result<(), Report> {
    let original_directory = std::env::current_dir()?;
    let directory = TempDir::new("invar-repository-lifecycle")?;
    let pack = test_pack("test-pack");

    let mut repo = LocalRepository::init(directory.path(), pack.clone())?;
    assert_eq!(std::env::current_dir()?, original_directory);
    assert_eq!(Pack::read_from(&repo.root_directory)?, pack);
    assert!(repo.git_repository.head().is_err());
    for runtime_directory in RuntimeDirectory::iter() {
        assert!(
            repo.root_directory
                .join(runtime_directory.to_string())
                .join(".gitkeep")
                .exists()
        );
    }

    start_tracking(&mut repo)?;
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
    assert!(initial_export.is_absolute());
    assert!(initial_export.exists());
    let latest = repo.latest_modpack_path();
    assert!(latest.is_absolute());
    assert!(!repo.latest_modpack_relative_path().is_absolute());
    assert_eq!(fs::read(&latest)?, fs::read(&initial_export)?);

    repo.pack.version = Version::new(0, 2, 0);
    let next_export = repo.export_pack()?;
    assert_ne!(initial_export, next_export);
    assert_eq!(fs::read(&latest)?, fs::read(&next_export)?);
    assert!(initial_export.exists());

    assert_eq!(std::env::current_dir()?, original_directory);
    Ok(())
}

fn read_override(archive_path: &Path) -> Result<String, Report> {
    let mut archive = zip::ZipArchive::new(fs::File::open(archive_path)?)?;
    let mut contents = String::new();
    archive
        .by_name("overrides/config/shared.cfg")?
        .read_to_string(&mut contents)?;
    Ok(contents)
}

#[test]
fn repositories_are_isolated() -> Result<(), Report> {
    let original_directory = std::env::current_dir()?;
    let first_directory = TempDir::new("invar-first-repo")?;
    let second_directory = TempDir::new("invar-second-repo")?;

    for directory in [&first_directory, &second_directory] {
        let mut repo = LocalRepository::init(directory.path(), test_pack("same-name"))?;
        start_tracking(&mut repo)?;
    }

    let mut first = LocalRepository::open(first_directory.path())?;
    let mut second = LocalRepository::discover(second_directory.path().join("config"))?;
    assert_eq!(std::env::current_dir()?, original_directory);

    let entry = LocalComponentEntry {
        source_path: "config/shared.cfg".into(),
        runtime_path: None,
        category: Category::Config,
        environment: Env::client_and_server(),
    };
    let component = Component {
        id: entry.id(),
        category: entry.category,
        tags: TagInformation::untagged(),
        environment: entry.environment.clone(),
        source: Source::Local(entry.clone().into()),
    };

    fs::write(
        first.root_directory.join(&entry.source_path),
        "first repository",
    )?;
    fs::write(
        second.root_directory.join(&entry.source_path),
        "second repository",
    )?;

    // After opening a second repository, the first must still persist to its
    // own pack.yml rather than writing to the most recently opened repository.
    first.save_component(&component)?;
    assert_eq!(
        Pack::read_from(&first.root_directory)?.local_components,
        vec![entry.clone()]
    );
    assert_eq!(
        Pack::read_from(&second.root_directory)?.local_components,
        Vec::<LocalComponentEntry>::new()
    );
    second.save_component(&component)?;
    assert_eq!(
        Pack::read_from(&second.root_directory)?.local_components,
        vec![entry.clone()]
    );
    assert!(entry.source_path.is_relative());

    let first_export = first.export_pack()?;
    let second_export = second.export_pack()?;
    assert_ne!(first_export, second_export);
    assert!(first_export.starts_with(&first.root_directory));
    assert!(second_export.starts_with(&second.root_directory));
    assert_eq!(read_override(&first_export)?, "first repository");
    assert_eq!(read_override(&second_export)?, "second repository");
    assert_eq!(
        read_override(&first.latest_modpack_path())?,
        "first repository"
    );
    assert_eq!(
        read_override(&second.latest_modpack_path())?,
        "second repository"
    );

    // The lower-level Pack::export API also accepts a relative destination.
    let relative_export = Path::new("export/direct.mrpack");
    first
        .pack
        .export(first.components()?, &first.root_directory, relative_export)?;
    assert_eq!(
        read_override(&first.root_directory.join(relative_export))?,
        "first repository"
    );

    first.remove_components(entry.id().as_str())?;
    assert_eq!(
        Pack::read_from(&first.root_directory)?.local_components,
        Vec::<LocalComponentEntry>::new()
    );
    assert_eq!(
        Pack::read_from(&second.root_directory)?.local_components,
        vec![entry]
    );
    assert_eq!(std::env::current_dir()?, original_directory);
    Ok(())
}

#[test]
fn discover_linked_worktree() -> Result<(), Report> {
    let original_directory = std::env::current_dir()?;
    let directory = TempDir::new("invar-worktree")?;
    let main_path = directory.path().join("main");
    let linked_path = directory.path().join("linked");
    fs::create_dir(&main_path)?;

    let mut repo = LocalRepository::init(&main_path, test_pack("worktree-test"))?;
    start_tracking(&mut repo)?;
    repo.git_repository.worktree("linked", &linked_path, None)?;

    let linked = LocalRepository::discover(linked_path.join("config"))?;
    assert_eq!(linked.root_directory, linked_path.canonicalize()?);
    assert_eq!(linked.pack, repo.pack);
    assert_eq!(std::env::current_dir()?, original_directory);
    Ok(())
}

#[test]
fn bare_repository_has_no_pack_root() -> Result<(), Report> {
    let directory = TempDir::new("invar-bare-repo")?;
    git2::Repository::init_bare(directory.path())?;
    assert!(matches!(
        LocalRepository::open(directory.path()),
        Err(Error::NoWorkingDirectory)
    ));
    Ok(())
}
