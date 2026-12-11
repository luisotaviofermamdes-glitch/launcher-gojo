//! High-level Java installation workflow used by the Gojo UI.
use std::path::PathBuf;

/// Downloads Mojang version metadata/client, then libraries, Windows natives and assets.
/// Does not authenticate or start the game.
pub fn install_complete_java_version(version:&str)->Result<PathBuf,String>{
 let jar=crate::version_manager::install_client_version(version)?;
 crate::library_assets::install_libraries_and_assets(version)?;
 Ok(jar)
}
