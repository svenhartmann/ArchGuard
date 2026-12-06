//! Linux: replaces the running AppImage file (the `APPIMAGE` path) in place.
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Writes `image` beside `installed` using a unique `create_new` file (never
/// following symlinks), marks it executable and renames it over `installed`.
pub(crate) fn replace(installed: &Path, image: &[u8]) -> io::Result<()> {
    let staged = staged_path(installed);
    let result =
        write_executable(&staged, image).and_then(|()| std::fs::rename(&staged, installed));
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result
}

pub(crate) fn staged_path(installed: &Path) -> PathBuf {
    let name = installed.file_name().unwrap_or_default().to_string_lossy();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    installed.with_file_name(format!(".{name}.new.{}.{:x}", std::process::id(), nanos))
}

pub(crate) fn write_executable(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o700);
    }
    let mut file = opts.open(path)?;
    file.write_all(data)?;
    drop(file);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}
