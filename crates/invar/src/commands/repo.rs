use color_eyre::eyre::Report;
use invar_repository::LocalRepository;

use crate::cli::RepoAction;

pub(super) fn run(action: &RepoAction) -> Result<(), Report> {
    match action {
        RepoAction::Show => {
            let repo = LocalRepository::open_at_git_root()?;
            eprintln!("root_directory: {}", repo.root_directory.display());
            eprintln!("pack:\n{:#?}", repo.pack);
            Ok(())
        }
    }
}
