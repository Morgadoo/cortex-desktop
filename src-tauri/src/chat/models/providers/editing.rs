//! Changing one thing in the saved provider settings.

use std::path::Path;

use super::ProvidersFile;
use crate::chat::error::ChatError;
use cortex_store::file_lock::one_at_a_time;

/// Changes the saved settings, one change at a time also between processes, so none writes back
/// what another had just changed: Privado turned on, above all.
pub(crate) fn update<T>(
    config_dir: &Path,
    change: impl FnOnce(&mut ProvidersFile) -> T,
) -> Result<T, ChatError> {
    let path = super::file_path(config_dir);
    let saved = one_at_a_time(&path, || {
        let mut file = super::load(config_dir);
        let answer = change(&mut file);
        super::save(config_dir, &file).map(|()| answer)
    });
    saved.map_err(ChatError::internal)?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A change that was under way when Privado was turned on does not turn it off again.
    #[test]
    fn a_change_made_at_the_same_time_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        std::thread::scope(|threads| {
            for i in 0..8 {
                threads.spawn(move || {
                    update(dir, |file| {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        match i {
                            0 => file.profiles.private = true,
                            _ => {
                                file.providers.entry(format!("p{i}")).or_default();
                            }
                        }
                    })
                    .unwrap();
                });
            }
        });
        let saved = super::super::load(dir);
        assert!(saved.profiles.private);
        assert_eq!(saved.providers.len(), 7);
    }
}
