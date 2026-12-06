//! Windows: replaces a portable `archguard-desktop.exe` (`install.ps1`, the
//! portable ZIP) in place. Windows lets a running executable be renamed but
//! not overwritten: the old file moves to `<exe>.old`, the new one takes its
//! name, and the next start removes the old one ([`remove_replaced`]).
use std::io;
use std::path::{Path, PathBuf};

use crate::appimage::{staged_path, write_executable};
use crate::http::MAX_DOWNLOAD;

/// Takes `<package stem>/archguard-desktop.exe` from the verified `zip` and
/// puts it in place of `exe`; `false` when the folder is not writable.
pub(crate) fn install(exe: &Path, package: &str, zip: &[u8]) -> Result<bool, String> {
    let stem = package
        .strip_suffix(".zip")
        .ok_or_else(|| format!("{package} is not a portable package"))?;
    let entry = format!("{stem}/archguard-desktop.exe");
    let binary = crate::binary::unpack(zip, true, &[(entry, MAX_DOWNLOAD)])?
        .pop()
        .expect("one file");
    match replace(exe, &binary) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Ok(false),
        Err(e) => Err(format!("cannot replace {}: {e}", exe.display())),
    }
}

fn replace(exe: &Path, binary: &[u8]) -> io::Result<()> {
    let old = old_path(exe);
    let _ = std::fs::remove_file(&old);
    let staged = staged_path(exe);
    let result = write_executable(&staged, binary)
        .and_then(|()| std::fs::rename(exe, &old))
        .and_then(|()| {
            std::fs::rename(&staged, exe).inspect_err(|_| {
                let _ = std::fs::rename(&old, exe);
            })
        });
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result
}

fn old_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_owned();
    name.push(".old");
    exe.with_file_name(name)
}

/// Removes the executable an earlier update moved aside; it may still run
/// right after a restart, then the next start removes it.
pub(crate) fn remove_replaced(exe: &Path) {
    let _ = std::fs::remove_file(old_path(exe));
}
