use std::path::Path;

use docker_compose_types::Volumes;
use invar_pack::Pack;
use invar_pack::instance::version::semver::Version;
use invar_pack::instance::{Instance, Loader};
use invar_pack::settings::{Settings, VcsMode};
use invar_repository::LocalRepository;
use invar_repository::persist::PersistedEntity;
use invar_server::Server;
use invar_server::docker_compose::{DATA_VOLUME_PATH, DockerCompose};
use tempdir::TempDir;

#[test]
fn setup_uses_explicit_repository() -> Result<(), Box<dyn std::error::Error>> {
    let original_directory = std::env::current_dir()?;
    let directory = TempDir::new("invar-server-setup")?;
    let pack = Pack {
        name: "server-test".into(),
        version: Version::new(0, 1, 0),
        instance: Instance::new("1.20.1".into(), Loader::Forge, "47.3.22".into()),
        settings: Settings {
            vcs_mode: VcsMode::Manual,
        },
        local_components: vec![],
    };
    let mut repo = LocalRepository::init(directory.path(), pack)?;
    let mut config = repo.git_repository.config()?;
    config.set_str("user.name", "Invar Test")?;
    config.set_str("user.email", "test@example.invalid")?;
    repo.pack.settings.vcs_mode = VcsMode::TrackComponents;
    repo.pack.write_to(&repo.root_directory)?;
    repo.setup()?;

    DockerCompose::setup(&repo)?;
    assert!(repo.root_directory.join(DATA_VOLUME_PATH).is_dir());
    assert!(repo.latest_modpack_path().exists());
    assert_eq!(std::env::current_dir()?, original_directory);

    let manifest = DockerCompose::read_from(&repo.root_directory)?;
    let service = manifest.0.services.0["server"].as_ref().unwrap();
    let expected_modpack_path = repo.latest_modpack_relative_path();
    assert!(
        service
            .volumes
            .iter()
            .any(|volume| matches!(volume, Volumes::Advanced(volume)
        if volume.source.as_deref() == Some(DATA_VOLUME_PATH) && volume.target == "/data"))
    );
    assert!(
        service
            .volumes
            .iter()
            .any(|volume| matches!(volume, Volumes::Advanced(volume)
        if volume.source.as_deref().map(Path::new) == Some(expected_modpack_path.as_path())
            && volume.target == DockerCompose::MODPACK_PATH))
    );
    assert!(!expected_modpack_path.is_absolute());
    Ok(())
}
