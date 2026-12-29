use std::collections::HashSet;
use std::fmt;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use color_eyre::owo_colors::OwoColorize;
use invar_component::{
    Category, Component, Hashes, Id, RemoteComponent, Requirement, Source, TagInformation,
};
use invar_pack::instance::version::MinecraftVersion;
use invar_pack::instance::{Instance, Loader};
use serde::Deserialize;
use url::Url;

#[derive(Deserialize, Debug)]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub summary: Option<String>,
    #[serde(rename = "project_types")]
    pub types: HashSet<Category>,
    pub game_versions: HashSet<MinecraftVersion>,
    pub loaders: HashSet<Loader>,
    pub versions: HashSet<String>,
}

#[derive(Deserialize, Debug)]
pub struct Version {
    pub id: String,
    pub name: String,
    pub project_types: HashSet<Category>,
    pub game_versions: HashSet<String>,
    pub loaders: HashSet<Loader>,
    pub date_published: DateTime<Utc>,
    pub environment: Option<Environment>,
    pub files: Vec<File>,
    pub dependencies: Vec<Dependency>,
}

impl Version {
    #[must_use]
    pub fn is_compatible(&self, instance: &Instance) -> bool {
        let version_agnostic_project_types =
            HashSet::from([Category::Resourcepack, Category::Shader]);
        let is_version_agnostic = self
            .project_types
            .intersection(&version_agnostic_project_types)
            .count()
            >= 1;
        let is_for_correct_version = self
            .game_versions
            .contains(&instance.minecraft_version.to_string());
        let version_loaders: HashSet<Loader> = self.loaders.iter().copied().collect();
        let has_unknown_loader = self.loaders.contains(&Loader::Other);
        let has_supported_loader = instance
            .allowed_loaders()
            .intersection(&version_loaders)
            .count()
            >= 1;
        (is_version_agnostic || is_for_correct_version)
            && (has_unknown_loader || has_supported_loader)
    }

    pub fn required_dependencies(&self) -> impl Iterator<Item = &Dependency> {
        self.dependencies
            .iter()
            .filter(|dependency| dependency.dependency_type == Requirement::Required)
    }

    pub fn optional_dependencies(&self) -> impl Iterator<Item = &Dependency> {
        self.dependencies
            .iter()
            .filter(|dependency| dependency.dependency_type == Requirement::Optional)
    }

    /// Convert a selected Modrinth version into a remote component.
    pub fn into_component(
        self,
        id: Id,
        forced_category: Option<Category>,
    ) -> Result<Component, ComponentConversionError> {
        let first_file = self
            .files
            .into_iter()
            .next()
            .ok_or(ComponentConversionError::NoFiles)?;
        let remote_component = RemoteComponent {
            download_url: first_file.url,
            file_name: PathBuf::from(first_file.name),
            file_size: first_file.size,
            version_id: Some(self.id),
            hashes: first_file.hashes,
        };

        let category = match forced_category {
            Some(category) => category,
            None => self
                .project_types
                .into_iter()
                .next()
                .ok_or(ComponentConversionError::NoProjectTypes)?,
        };

        Ok(Component {
            id,
            category,
            tags: TagInformation::untagged(),
            environment: self
                .environment
                .unwrap_or(match category {
                    Category::Resourcepack | Category::Shader => Environment::ClientOnly,
                    Category::Mod | Category::Datapack | Category::Config => {
                        Environment::ClientAndServer
                    }
                })
                .into(),
            source: Source::Remote(remote_component),
        })
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ComponentConversionError {
    #[error("The selected Modrinth version has no files")]
    NoFiles,
    #[error("Component has no project types")]
    NoProjectTypes,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub hashes: Hashes,
    pub url: Url,
    #[serde(rename = "filename")]
    pub name: String,
    pub size: usize,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Dependency {
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub file_name: Option<String>,
    pub dependency_type: Requirement,
    pub display_name: Option<String>,
    pub summary: Option<String>,
}

impl std::fmt::Display for Dependency {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(display_name) = &self.display_name {
            write!(formatter, "{} ", display_name.purple())?;
        }

        write!(
            formatter,
            "[{id}]",
            id = self
                .project_id
                .as_ref()
                .map_or("Unknown", |project_id| project_id.as_str())
                .underline()
        )?;

        if let Some(summary) = &self.summary {
            let summary_cutoff = format!("{}...", summary.split_at(summary.len().min(80)).0);
            write!(formatter, " {}", summary_cutoff.bright_black())?;
        }

        Ok(())
    }
}

#[derive(Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    ClientOnly,
    ServerOnly,
    #[serde(other)]
    ClientAndServer,
}

impl From<Environment> for invar_component::Env {
    fn from(environment: Environment) -> Self {
        match environment {
            Environment::ClientOnly => Self {
                client: Requirement::Required,
                server: Requirement::Unsupported,
            },

            Environment::ServerOnly => Self {
                client: Requirement::Unsupported,
                server: Requirement::Required,
            },

            Environment::ClientAndServer => Self {
                client: Requirement::Required,
                server: Requirement::Required,
            },
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, stream: &mut fmt::Formatter<'_>) -> fmt::Result {
        use color_eyre::owo_colors::OwoColorize;
        write!(
            stream,
            "{name} [ID: {id}] - Supported loaders: {loaders:?}, released: {date}",
            name = self.name.purple().bold(),
            id = self.id.bold(),
            loaders = self.loaders.blue(),
            date = self.date_published.format("%b %e, %Y").cyan().bold()
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::Path;

    use invar_component::{Category, Env, Hashes, Requirement, Source};
    use invar_pack::instance::Loader;
    use rstest::rstest;
    use url::Url;

    use super::{ComponentConversionError, Environment, File, Version};

    fn version(category: Category) -> Version {
        Version {
            id: "version-id".into(),
            name: "Component 1.0.0".into(),
            project_types: HashSet::from([category]),
            game_versions: HashSet::from(["1.20.1".into()]),
            loaders: HashSet::from([Loader::Forge]),
            date_published: "2025-01-01T00:00:00Z".parse().unwrap(),
            environment: None,
            files: vec![File {
                hashes: Hashes::new([1; 20], [2; 64]),
                url: Url::parse("https://example.com/component.jar").unwrap(),
                name: "component.jar".into(),
                size: 42,
            }],
            dependencies: vec![],
        }
    }

    #[rstest]
    #[case(Category::Mod, Requirement::Required)]
    #[case(Category::Datapack, Requirement::Required)]
    #[case(Category::Config, Requirement::Required)]
    #[case(Category::Resourcepack, Requirement::Unsupported)]
    #[case(Category::Shader, Requirement::Unsupported)]
    fn component_conversion(#[case] category: Category, #[case] server: Requirement) {
        let component = version(category)
            .into_component("component".into(), None)
            .unwrap();
        assert_eq!(component.id.as_str(), "component");
        assert_eq!(component.category, category);
        assert_eq!(
            component.environment,
            Env {
                client: Requirement::Required,
                server
            }
        );
        let Source::Remote(remote) = component.source else {
            panic!("Expected remote component")
        };
        assert_eq!(remote.version_id.as_deref(), Some("version-id"));
        assert_eq!(remote.file_name, Path::new("component.jar"));
        assert_eq!(
            remote.download_url.as_str(),
            "https://example.com/component.jar"
        );
        assert_eq!(remote.file_size, 42);
        assert_eq!(remote.hashes, Hashes::new([1; 20], [2; 64]));
    }

    #[test]
    fn category_override_and_explicit_environment() {
        let mut version = version(Category::Mod);
        version.project_types.clear();
        version.environment = Some(Environment::ServerOnly);
        let component = version
            .into_component("component".into(), Some(Category::Config))
            .unwrap();
        assert_eq!(component.category, Category::Config);
        assert_eq!(component.environment.client, Requirement::Unsupported);
        assert_eq!(component.environment.server, Requirement::Required);
    }

    #[test]
    fn missing_version_data() {
        let mut without_files = version(Category::Mod);
        without_files.files.clear();
        assert!(matches!(
            without_files.into_component("component".into(), None),
            Err(ComponentConversionError::NoFiles)
        ));

        let mut without_types = version(Category::Mod);
        without_types.project_types.clear();
        assert!(matches!(
            without_types.into_component("component".into(), None),
            Err(ComponentConversionError::NoProjectTypes)
        ));
    }
}
