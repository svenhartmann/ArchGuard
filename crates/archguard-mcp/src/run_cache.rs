//! Bounded in-memory cache for repeated / paginated MCP `Run::at` calls,
//! validated via cheap `(mtime, len)` metadata stamps without reading sources.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use archguard_engine::LoadedConfig;

const MAX_CACHED_RUNS: usize = 8;

const ROOT_MANIFESTS: &[&str] = &[
    "archguard.toml",
    "Cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "composer.lock",
    "poetry.lock",
    "go.sum",
    "go.mod",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "tsconfig.json",
];

type CacheMap<T> = HashMap<(PathBuf, u8), (String, Arc<T>)>;

pub(crate) struct RunCache<T> {
    entries: Mutex<CacheMap<T>>,
}

impl<T> RunCache<T> {
    pub(crate) fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn get(&self, root: &Path, level_tag: u8, stamp: &str) -> Option<Arc<T>> {
        let guard = self.entries.lock().ok()?;
        let (cached_stamp, cached) = guard.get(&(root.to_path_buf(), level_tag))?;
        (cached_stamp == stamp).then(|| Arc::clone(cached))
    }

    pub(crate) fn put(&self, root: PathBuf, level_tag: u8, stamp: String, value: Arc<T>) {
        if let Ok(mut guard) = self.entries.lock() {
            let key = (root, level_tag);
            if guard.len() >= MAX_CACHED_RUNS && !guard.contains_key(&key) {
                guard.clear();
            }
            guard.insert(key, (stamp, value));
        }
    }
}

/// Cheap metadata-only stamp covering configured sources, effective config,
/// `.archguard/` evidence files and root manifests (no full source reads).
pub(crate) fn stamp(root: &Path, loaded: &LoadedConfig) -> Option<String> {
    let source = archguard_engine::source_stamp(root, &loaded.config).ok()?;
    let cfg = serde_json::to_string(&loaded.config).ok()?;
    let mut out = String::with_capacity(source.len() + cfg.len() + 256);
    let _ = write!(out, "{source}|{cfg}|");
    let mut extras = collect_extra_stamps(root);
    extras.sort();
    for (name, secs, nanos, len) in extras {
        let _ = write!(out, "{name}:{secs}.{nanos}:{len};");
    }
    Some(out)
}

fn collect_extra_stamps(root: &Path) -> Vec<(String, u64, u32, u64)> {
    let mut extras = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join(".archguard")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == "cache.json" || name.ends_with(".tmp") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                let (secs, nanos) = mtime_parts(&meta);
                extras.push((format!(".archguard/{name}"), secs, nanos, meta.len()));
            }
        }
    }
    for name in ROOT_MANIFESTS {
        if let Ok(meta) = std::fs::metadata(root.join(name)) {
            let (secs, nanos) = mtime_parts(&meta);
            extras.push(((*name).to_string(), secs, nanos, meta.len()));
        }
    }
    extras
}

fn mtime_parts(meta: &std::fs::Metadata) -> (u64, u32) {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| (d.as_secs(), d.subsec_nanos()))
        .unwrap_or((0, 0))
}
