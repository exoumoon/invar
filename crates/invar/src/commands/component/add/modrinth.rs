use color_eyre::eyre::{Context, Report};
use color_eyre::owo_colors::OwoColorize;
use color_eyre::{Section, eyre};
use invar_component::{Category, Id};
use invar_repository::{LocalRepository, ModrinthRepository};
use itertools::Itertools;
use spinach::Spinner;

pub(super) fn add_component(
    local_repository: &mut LocalRepository,
    modrinth_repository: &ModrinthRepository,
    id: &str,
    forced_category: Option<Category>,
) -> Result<(), Report> {
    let installed_components = local_repository.components()?;

    if installed_components
        .iter()
        .any(|component| component.id == Id::from(id))
    {
        eprintln!("- {} is already installed", id.green().bold());
        return Ok(());
    }

    let spinner_text = &format!("Fetching {} versions from Modrinth", id.underline());
    let spinner = Spinner::new(spinner_text).start();
    let instance = &local_repository.pack.instance;
    let versions = modrinth_repository.compatible_versions(id, instance)?;
    spinner.text("Fetch complete").success();

    if versions.is_empty() {
        let loaders = instance.allowed_loaders();
        let note = format!("No version is compatible with any of: {loaders:?}");
        let suggestion = "If a cross-loader compatibility layer like Connector is present, remember to tweak the allowed foreign loaders";
        let report = eyre::eyre!("No compatible versions of {id:?} found")
            .with_note(|| note)
            .with_suggestion(|| suggestion);
        return Err(report);
    }

    let help_msg = "Only ones with a matching MC version and loader are listed";
    let prompt = format!("Which version of {} should be added?", id.underline());
    let mut selected_version = inquire::Select::new(&prompt, versions)
        .with_help_message(help_msg)
        .prompt()
        .wrap_err("Failed to prompt for a component version")?;

    if !selected_version.dependencies.is_empty() {
        let spinner = Spinner::new("Resolving dependency names").start();
        selected_version.dependencies.retain_mut(|dependency| {
            let Some(project_id) = &dependency.project_id else {
                return false;
            };

            let text = &format!("Resolving project ID: {}", project_id.purple());
            spinner.text(text).update();
            match modrinth_repository.fetch_project(project_id) {
                Err(_) => false,
                Ok(project) => {
                    dependency.project_id = Some(project.slug);
                    dependency.display_name = Some(project.name);
                    dependency.summary = project.summary;
                    true
                }
            }
        });
        spinner.text("Dependency names resolved").success();
    }

    let mut pending_dependencies = vec![];
    pending_dependencies.extend(selected_version.required_dependencies().cloned());

    let optional_deps = selected_version
        .optional_dependencies()
        .sorted_unstable_by_key(|d| d.project_id.as_ref().expect("Must be resolved").as_str())
        .cloned()
        .collect::<Vec<_>>();
    if !optional_deps.is_empty() {
        let message = format!("{} has optional dependencies:", id.purple());
        let selected = inquire::MultiSelect::new(&message, optional_deps).prompt()?;
        pending_dependencies.extend(selected);
    }

    for installed_dependency in pending_dependencies.extract_if(.., |dependency| {
        installed_components.iter().any(|component| {
            *component.id == *dependency.project_id.as_ref().expect("Must be resolved")
        })
    }) {
        eprintln!(
            "- {id} ({type:?}): already installed",
            id = installed_dependency.project_id.expect("Must be resolved").green().bold(),
            type = installed_dependency.dependency_type.bold(),
        );
    }

    for pending_dependency in &pending_dependencies {
        eprintln!(
            "- {id} ({type:?}): pending",
            id = pending_dependency.project_id.as_ref().expect("Must be resolved").red().bold(),
            type = pending_dependency.dependency_type.bold(),
        );
    }

    let component = selected_version.into_component(Id::from(id), forced_category)?;

    local_repository.save_component(&component)?;
    for pending_dependency in &pending_dependencies {
        add_component(
            local_repository,
            modrinth_repository,
            pending_dependency
                .project_id
                .as_ref()
                .expect("Must be resolved")
                .as_str(),
            forced_category,
        )?;
    }

    Ok(())
}
