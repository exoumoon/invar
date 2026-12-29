#![allow(clippy::missing_errors_doc)]

use invar_pack::Pack;

use crate::local::persist::PersistedEntity;

pub mod download;
mod local;
mod modrinth;
pub use local::*;
pub use modrinth::*;

const USER_AGENT: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    '/',
    env!("CARGO_PKG_VERSION"),
    ' ',
    '(',
    env!("CARGO_PKG_AUTHORS"),
    ')',
);

impl PersistedEntity for Pack {
    const FILE_PATH: &'static str = "pack.yml";
}
