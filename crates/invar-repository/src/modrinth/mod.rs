use invar_pack::instance::Instance;

pub mod models;

/// A struct that represents the remote [modrinth](https://modrinth.com) repository.
#[derive(Debug)]
#[must_use]
pub struct ModrinthRepository {
    client: reqwest::blocking::Client,
}

impl Default for ModrinthRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl ModrinthRepository {
    pub const USER_AGENT: &str = crate::USER_AGENT;

    #[expect(clippy::missing_panics_doc)]
    pub fn new() -> Self {
        Self {
            client: reqwest::blocking::Client::builder()
                .user_agent(Self::USER_AGENT)
                .build()
                .expect("Failed to build a Reqwest Client with custom user agent"),
        }
    }

    pub fn fetch_project<S>(&self, project_id: S) -> Result<models::Project, reqwest::Error>
    where
        S: AsRef<str>,
    {
        let project_id = project_id.as_ref();
        let url = format!("https://api.modrinth.com/v3/project/{project_id}");
        let project = self.client.get(url).send()?.json::<models::Project>()?;
        Ok(project)
    }

    pub fn fetch_versions<S>(&self, project_id: S) -> Result<Vec<models::Version>, reqwest::Error>
    where
        S: AsRef<str>,
    {
        let project_id = project_id.as_ref();
        let url = format!("https://api.modrinth.com/v3/project/{project_id}/version");
        let version = self.client.get(url).send()?.json()?;
        Ok(version)
    }

    /// Fetch versions compatible with the instance, newest first.
    pub fn compatible_versions<S>(
        &self,
        project_id: S,
        instance: &Instance,
    ) -> Result<Vec<models::Version>, reqwest::Error>
    where
        S: AsRef<str>,
    {
        let mut versions = self.fetch_versions(project_id)?;
        versions.retain(|version| version.is_compatible(instance));
        versions.sort_unstable_by_key(|version| version.date_published);
        versions.reverse();
        Ok(versions)
    }
}

// modrinth: fetch all versions
// inquire:  pick compatible one
// modrinth: fetch all required/optional dependencies
// inquire:  list deps, select optional ones
// modrinth: build components
// local:    save components
