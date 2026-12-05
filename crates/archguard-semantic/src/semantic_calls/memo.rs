//! The last call analysis per project root, reused while the configuration and
//! the source set are unchanged. The desktop app, the MCP server and `serve`
//! ask for it several times per project (pipeline, Start, arc42, patterns,
//! performance); each run re-parses every source and may start compiler
//! tools. Kept in memory and on disk (`disk.rs`); an unavailable result is never kept, as a
//! missing tool or a timeout may be transient.
use archguard_core::{CallAnalysis, Config};
use archguard_extract::SourceFile;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Roots kept; the oldest goes first.
const MAX_ROOTS: usize = 8;

type Entry = (String, CallAnalysis);
/// Roots in insertion order (oldest first) and their kept results.
type Kept = (Vec<PathBuf>, HashMap<PathBuf, Entry>);
static MEMO: OnceLock<Mutex<Kept>> = OnceLock::new();

/// Identity of what the analysis reads: the source set (contents and Rust
/// manifests), the build contexts of the compiler scanners (pom.xml,
/// .csproj, tsconfig, go.mod), the settings the call scanners read (`project`, `semantic`)
/// whether project compiler tooling is trusted (ADR 0007) and how many
/// background rust-analyzer runs finished for the root. Layers,
/// rules and module depth are not read, so the loaded and the derived
/// configuration share one result. `None` when the sources cannot be listed.
fn key(
    root: &Path,
    files: Option<&[SourceFile]>,
    config: &Config,
    contexts: &str,
) -> Option<String> {
    let sources = match files {
        Some(files) => crate::source_fingerprint::source_fingerprint_for(root, files),
        None => crate::source_fingerprint::source_fingerprint(root, config).ok()?,
    };
    let project = serde_json::to_string(&config.project).ok()?;
    let semantic = serde_json::to_string(&config.semantic).ok()?;
    let trusted = crate::compiler_trust::trusted();
    let index = crate::rust_scip::background::generation(root);
    Some(format!(
        "{sources}\n{contexts}\n{project}\n{semantic}\n{trusted}\n{index}"
    ))
}

/// `compute` for `root`, or the kept result of an unchanged project.
#[cfg(test)]
pub(super) fn cached(
    root: &Path,
    config: &Config,
    contexts: &str,
    compute: impl FnOnce() -> CallAnalysis,
) -> CallAnalysis {
    cached_for(root, None, config, contexts, compute)
}

/// [`cached`] reusing an already-walked file list when available.
pub(super) fn cached_for(
    root: &Path,
    files: Option<&[SourceFile]>,
    config: &Config,
    contexts: &str,
    compute: impl FnOnce() -> CallAnalysis,
) -> CallAnalysis {
    let Some(key) = key(root, files, config, contexts) else {
        return compute();
    };
    let memo = MEMO.get_or_init(Mutex::default);
    let root = root.to_path_buf();
    {
        let guard = memo.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((kept, calls)) = guard.1.get(&root)
            && *kept == key
        {
            return calls.clone();
        }
    }
    let disk_key = super::disk::key(&root, &key);
    if let Some(calls) = super::disk::load(&root, &disk_key) {
        keep(memo, root, key, &calls);
        return calls;
    }
    let calls = compute();
    if calls.status != "unavailable" {
        if super::disk::keepable(&calls) {
            super::disk::store(&root, &disk_key, &calls);
        }
        keep(memo, root, key, &calls);
    }
    calls
}

fn keep(memo: &Mutex<Kept>, root: PathBuf, key: String, calls: &CallAnalysis) {
    let mut guard = memo.lock().unwrap_or_else(|e| e.into_inner());
    let (order, entries) = &mut *guard;
    order.retain(|r| *r != root);
    order.push(root.clone());
    if order.len() > MAX_ROOTS {
        let oldest = order.remove(0);
        entries.remove(&oldest);
    }
    entries.insert(root, (key, calls.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/a.py"), "def f():\n    return 1\n").unwrap();
        dir
    }

    fn analysis(status: &str) -> CallAnalysis {
        CallAnalysis {
            status: status.into(),
            ..Default::default()
        }
    }

    #[test]
    fn an_unchanged_project_is_analysed_once() {
        let dir = project();
        let config = Config::default();
        let runs = Cell::new(0);
        let compute = || {
            runs.set(runs.get() + 1);
            analysis("complete")
        };
        cached(dir.path(), &config, "", compute);
        cached(dir.path(), &config, "", compute);
        assert_eq!(runs.get(), 1);
        std::fs::write(dir.path().join("src/a.py"), "def f():\n    return 2\n").unwrap();
        cached(dir.path(), &config, "", compute);
        assert_eq!(runs.get(), 2, "a changed source runs the analysis again");
    }

    /// The pipeline passes the loaded configuration, the desktop tabs the
    /// derived one (layers, depth): both describe the same call analysis.
    #[test]
    fn settings_the_analysis_does_not_read_share_one_result() {
        let dir = project();
        let loaded = Config::default();
        let mut derived = loaded.clone();
        derived.modules.depth += 1;
        derived.derive_layers = !derived.derive_layers;
        let runs = Cell::new(0);
        let compute = || {
            runs.set(runs.get() + 1);
            analysis("complete")
        };
        cached(dir.path(), &loaded, "", compute);
        cached(dir.path(), &derived, "", compute);
        assert_eq!(runs.get(), 1);
        let mut other = loaded.clone();
        other.semantic.typescript.project = Some("tsconfig.app.json".into());
        cached(dir.path(), &other, "", compute);
        assert_eq!(runs.get(), 2, "semantic settings are part of the key");
    }

    #[test]
    fn unavailable_results_are_not_kept() {
        let dir = project();
        let config = Config::default();
        let runs = Cell::new(0);
        let compute = || {
            runs.set(runs.get() + 1);
            analysis("unavailable")
        };
        cached(dir.path(), &config, "", compute);
        cached(dir.path(), &config, "", compute);
        assert_eq!(runs.get(), 2);
    }
}
