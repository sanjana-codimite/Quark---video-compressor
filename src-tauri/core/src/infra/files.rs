use crate::domain::naming::free_path;
use crate::error::{AppError, AppResult};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::{Duration, SystemTime};

/// A virus scanner can hold a new file for a moment, so try again for a second.
const TRIES: u32 = 10;
const PAUSE: Duration = Duration::from_millis(100);

pub fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Creates an empty file. Fails if the name is taken or the folder is protected.
pub fn create_new(path: &Path) -> AppResult<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map(|_| ())
        .map_err(|_| AppError::NoPermission)
}

pub fn create_folder(path: &Path) -> AppResult<()> {
    std::fs::create_dir_all(path).map_err(|_| AppError::NoPermission)
}

/// Deletes what an earlier run left behind.
pub fn empty_folder(path: &Path) {
    let _ = std::fs::remove_dir_all(path);
    let _ = std::fs::create_dir_all(path);
}

pub async fn remove_file(path: &Path) {
    for _ in 0..TRIES {
        match tokio::fs::remove_file(path).await {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                tokio::time::sleep(PAUSE).await;
            }
            _ => return,
        }
    }
}

pub async fn remove_folder(path: &Path) {
    for _ in 0..TRIES {
        match tokio::fs::remove_dir_all(path).await {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                tokio::time::sleep(PAUSE).await;
            }
            _ => return,
        }
    }
}

/// Gives a finished file its real name and returns that name. If another file
/// took the name in the meantime, a number is added.
pub async fn publish(partial: &Path, wanted: &Path) -> AppResult<PathBuf> {
    for _ in 0..TRIES {
        let target = free_path(wanted, Path::exists);
        // Windows replaces an existing file when renaming. Creating the name
        // first makes sure that only our own empty file is replaced.
        if create_new(&target).is_ok() {
            if tokio::fs::rename(partial, &target).await.is_ok() {
                return Ok(target);
            }
            remove_file(&target).await;
        }
        tokio::time::sleep(PAUSE).await;
    }
    Err(AppError::NoPermission)
}

pub async fn file_size(path: &Path) -> AppResult<u64> {
    tokio::fs::metadata(path)
        .await
        .map(|metadata| metadata.len())
        .map_err(|error| AppError::EncodeFailed {
            details: error.to_string(),
        })
}

pub fn check_space(folder: &Path, needed_bytes: u64) -> AppResult<()> {
    match fs4::available_space(folder) {
        Ok(free) if free < needed_bytes => Err(AppError::NoSpace {
            drive: drive_name(folder),
            needed_bytes,
        }),
        // If Windows cannot tell, start anyway. FFmpeg notices a full drive too.
        _ => Ok(()),
    }
}

/// "C" for `C:\Videos`, or the share name for a network folder.
pub fn drive_name(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => char::from(letter).to_string(),
            _ => prefix.as_os_str().to_string_lossy().into_owned(),
        },
        _ => text(path),
    }
}

/// Deletes older folders whose name starts with `prefix`, so that previews do
/// not pile up while the app is open.
pub fn keep_newest(parent: &Path, prefix: &str, keep: usize) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    let mut folders: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    folders.sort();
    let surplus = folders.len().saturating_sub(keep);
    for (_, folder) in folders.into_iter().take(surplus) {
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn publishing_never_replaces_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let partial = folder.path().join("a.partial.mp4");
        let wanted = folder.path().join("a.mp4");
        std::fs::write(&partial, "new").unwrap();
        std::fs::write(&wanted, "old").unwrap();

        let result = publish(&partial, &wanted).await.unwrap();

        assert_eq!(result, folder.path().join("a (1).mp4"));
        assert_eq!(std::fs::read_to_string(&wanted).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(&result).unwrap(), "new");
        assert!(!partial.exists());
    }

    #[test]
    fn a_missing_folder_counts_as_no_permission() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("missing").join("a.mp4");
        assert!(matches!(create_new(&path), Err(AppError::NoPermission)));
    }

    #[test]
    fn notices_a_full_drive() {
        let folder = tempfile::tempdir().unwrap();
        assert!(check_space(folder.path(), 1).is_ok());
        assert!(matches!(
            check_space(folder.path(), u64::MAX),
            Err(AppError::NoSpace {
                needed_bytes: u64::MAX,
                ..
            })
        ));
    }

    #[cfg(windows)]
    #[test]
    fn names_the_drive() {
        assert_eq!(drive_name(Path::new("C:\\Videos")), "C");
        assert_eq!(drive_name(Path::new("\\\\?\\D:\\Videos")), "D");
        assert_eq!(
            drive_name(Path::new("\\\\nas\\films\\a.mp4")),
            "\\\\nas\\films"
        );
    }

    #[test]
    fn old_previews_are_deleted() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["compare-1", "compare-2", "compare-3", "frame-1"] {
            std::fs::create_dir(folder.path().join(name)).unwrap();
            std::thread::sleep(Duration::from_millis(30));
        }
        keep_newest(folder.path(), "compare-", 2);
        assert!(!folder.path().join("compare-1").exists());
        assert!(folder.path().join("compare-2").exists());
        assert!(folder.path().join("compare-3").exists());
        assert!(folder.path().join("frame-1").exists());
    }

    #[tokio::test]
    async fn removing_a_missing_file_is_fine() {
        let folder = tempfile::tempdir().unwrap();
        remove_file(&folder.path().join("nothing.mp4")).await;
        remove_folder(&folder.path().join("nothing")).await;
    }
}
