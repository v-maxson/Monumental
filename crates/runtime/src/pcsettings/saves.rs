//! The save folder (`user\saves` beside the programs) and the import of saves made elsewhere,
//! applied when the port starts: the title keeps its saves open while it runs.
//!
//! The saves a player copied into the save folder in another layout (another program's `_SaveData`,
//! a title's folder without the user folder above it: `dsconfig::saves::misplaced`) are imported
//! and their folder renamed "<name> (imported <time>)". Import PS5 Saves takes the saves in the
//! folder "PS5 Saves" (`import_dir`): a decrypted PS5 save or another program's save folder
//! (`dsconfig::saves`), keeps the saves it replaces in save-backups, and renames the folder when
//! done.

use std::path::{Path, PathBuf};

/// The folder the import reads (`import_dir`).
pub const IMPORT_DIR: &str = "PS5 Saves";

/// Where the import looks: the checkout's root in development, else the settings' folder.
pub fn import_dir(paths: &dsconfig::paths::Paths) -> PathBuf {
    paths.root.as_ref().unwrap_or(&paths.user).join(IMPORT_DIR)
}

/// The saves' folder for this start (after `super::init`), with a pending import applied.
pub fn start(paths: &dsconfig::paths::Paths, title: &str) -> PathBuf {
    let dir = paths.saves();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        crate::warn!("saves: cannot make the save folder {}: {e}", dir.display());
    }
    // Saves a player copied into the save folder in another layout (2026-11-26 evening: saves
    // from another program put there by hand were not seen: the port reads
    // `<saves>\<user>\<title>\<save>`).
    for m in dsconfig::saves::misplaced(&dir, title) {
        if import(&m, &dir, title, "saves copied into the save folder") > 0 {
            let stamp = crate::utc_stamp();
            let to = m.with_file_name(format!("{} (imported {stamp})", m.file_name().unwrap_or_default().to_string_lossy()));
            match std::fs::rename(&m, &to) {
                Ok(()) => crate::info!("saves: {} renamed to {}", m.display(), to.display()),
                Err(e) => {
                    // (Else it is imported again at every start, over the progress made since:
                    // the review of 2026-11-27.)
                    let marked = std::fs::write(m.join(dsconfig::saves::IMPORTED_MARK), format!("imported {stamp}\n")).is_ok();
                    crate::warn!("saves: renaming {} failed: {e}; {}", m.display(), if marked { "marked as imported instead" } else { "it could not be marked either: it is imported again at the next start" });
                }
            }
        }
    }
    if super::store::value("Setting_PC_ImportSaves") == Some(1) {
        let from = import_dir(paths);
        if import(&from, &dir, title, "Import PS5 Saves") > 0 {
            let stamp = crate::utc_stamp();
            let to = from.with_file_name(format!("{} (imported {stamp})", from.file_name().unwrap_or_default().to_string_lossy()));
            match std::fs::rename(&from, &to) {
                Ok(()) => crate::info!("saves: {} renamed to {}", from.display(), to.display()),
                Err(e) => crate::warn!("saves: renaming {} failed: {e}", from.display()),
            }
        }
        super::store::set_value("Setting_PC_ImportSaves", 0);
    }
    dir
}

/// Imports the saves found in `from` into `saves` (`dsconfig::saves::import`: the current ones
/// kept in save-backups first) and logs what it did (`why`: what asked for it). Returns how many.
pub fn import(from: &Path, saves: &Path, title: &str, why: &str) -> usize {
    let r = dsconfig::saves::import(from, saves, title, &crate::utc_stamp());
    for k in &r.kept {
        crate::info!("saves: import ({why}): the current save kept in {}", k.display());
    }
    for (name, src, n) in &r.imported {
        crate::info!("saves: import ({why}): {name} imported from {} ({n} files)", src.display());
    }
    for note in &r.notes {
        crate::warn!("saves: import ({why}): {note}");
    }
    r.imported.len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_import_writes_where_the_game_reads() {
        // (The save-data module's paths are `<saves>\<user id>\<title>`: the import's user folder
        // is that id's.)
        assert_eq!(crate::hle::libs::app::USER_ID.to_string(), dsconfig::saves::USER);
    }
}
