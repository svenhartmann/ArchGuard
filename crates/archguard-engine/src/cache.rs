//! Optional graph cache (T23): a fingerprint over the walked file set
//! lets a second run skip the expensive extract+build half of the
//! pipeline. The cached [`Graph`] and the fingerprint it was built for
//! form a single JSON document `.archguard/cache.json` under the
//! analysed root — one entry committed by atomic replacement, so an
//! interrupted or concurrent write can never pair an old fingerprint
//! with a new graph (F03).
//!
//! Every component of the cache path below the root is repository
//! state, so access is descriptor-relative and no-follow (F03): on
//! unix, `mkdirat`/`openat`/`renameat` via `rustix` create and replace
//! `.archguard`, the entry and the temporary files through opened
//! directory descriptors with `O_NOFOLLOW`, never through pathnames a
//! concurrent actor could swap for symlinks mid-flight. A symlinked
//! `.archguard` (or a non-regular entry) is refused, not followed:
//! saving returns `Err`, which [`analyze_cached`](crate::effective::analyze_cached) downgrades to
//! a warning — analysis stays correct without a cache, and a load of
//! anything non-regular is a cache miss, never trusted content. On
//! non-unix platforms there is no no-follow syscall; there a symlinked
//! `.archguard` or entry is refused by checking each component, and the
//! entry still goes through a unique temporary file plus one atomic rename.
//!
//! Superseded T23 layout: `graph.json` + `fingerprint`. Those names
//! are ignored on load and never deleted on save (the CLI `scan`
//! writes its default output as `.archguard/graph.json`, a user
//! artifact), so a stale two-file cache is simply rebuilt once.
//!
//! The analyses themselves (SCCs, cycles, cuts, layers, metrics) are
//! cheap and always rerun on a hit, so a changed `archguard.toml` never
//! requires cache invalidation.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use archguard_core::{ArchguardError, Config, Graph};
use archguard_extract::SourceFile;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::kpi_payload::FileScans;
use crate::pipeline::{self, SourceNames};

/// Cache directory under the analysed root (hidden, hence never walked).
/// Also the anchor of the T41 snapshot history (see [`crate::snapshot`]).
pub(crate) const CACHE_DIR: &str = archguard_flow_common::project_files::PROJECT_DIR;
/// The single cache entry inside [`CACHE_DIR`]: [`CacheEntry`] as JSON.
pub(crate) const CACHE_FILE: &str = "cache.json";
// Increment when extractor semantics or the cache contract change.
const CACHE_SCHEMA: u32 = 9;

/// On-disk shape of [`CACHE_FILE`]: graph and fingerprint are
/// serialised as one unit and committed via one atomic replacement,
/// so no observer ever sees a generation half written.
#[derive(Serialize)]
struct CacheEntryRef<'a> {
    schema_version: u32,
    fingerprint: &'a str,
    graph: &'a Graph,
    source_names: &'a SourceNames,
    warnings: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    file_scans: Option<&'a FileScans>,
}

/// Owned [`CacheEntryRef`] for deserialisation.
#[derive(Deserialize)]
pub(crate) struct CacheEntry {
    schema_version: u32,
    pub(crate) fingerprint: String,
    graph: Graph,
    source_names: SourceNames,
    warnings: Vec<String>,
    #[serde(default)]
    file_scans: Option<FileScans>,
}

/// SHA-256 over the canonical byte stream of `(project, content_hash, rel_path, mtime, len)`
/// per file, files sorted by `rel_path` — independent of walker order. A file
/// whose metadata or bytes cannot be read (e.g. vanished between walk and
/// hashing) is hashed as a distinct sentinel state, never as a panic.
pub fn fingerprint(files: &[SourceFile]) -> String {
    let mut sources: Vec<&SourceFile> = files.iter().collect();
    sources.sort_unstable_by_key(|file| file.rel_path.as_str());

    let chunks = archguard_flow_common::parallel::map_chunks(&sources, 16, |chunk| {
        let mut buf = [0u8; 64 * 1024];
        chunk
            .iter()
            .map(|file| FileStamp::hash_file(&file.path, &mut buf))
            .collect::<Vec<_>>()
    });
    let mut hasher = Sha256::new();
    for (file, (stamp, content)) in sources.iter().zip(chunks.into_iter().flatten()) {
        // A new or moved build manifest renames the project's files (ADR 0010).
        hasher.update(file.project.as_bytes());
        hasher.update(b"\0");
        match content {
            Some((len, digest)) => {
                hasher.update([1]);
                hasher.update(len.to_le_bytes());
                hasher.update(digest);
            }
            None => hasher.update([0]),
        }
        hasher.update(file.rel_path.as_bytes());
        hasher.update(b"\0");
        match stamp {
            FileStamp::Missing => hasher.update(b"-"),
            FileStamp::Stamped { secs, nanos, len } => {
                hasher.update(secs.to_le_bytes());
                hasher.update(nanos.to_le_bytes());
                hasher.update(len.to_le_bytes());
            }
        }
        hasher.update(b"\n");
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Content identity of the configured source set, without extraction or analysis.
pub fn source_fingerprint(root: &Path, config: &Config) -> Result<String, ArchguardError> {
    let files = pipeline::walk_files(root, config)?;
    Ok(source_fingerprint_for(root, &files))
}

/// [`source_fingerprint`] over an already-walked file slice.
pub(crate) fn source_fingerprint_for(root: &Path, files: &[SourceFile]) -> String {
    let mut hash = Sha256::new();
    hash.update(fingerprint(files));
    pipeline::hash_manifests(
        root,
        files
            .iter()
            .filter(|file| file.lang == archguard_extract::Lang::Rust)
            .map(|file| file.rel_path.as_str()),
        &mut hash,
    );
    format!("{:x}", hash.finalize())
}

/// Cheap change detector for polling: hash of `(rel_path, mtime, len)` of
/// the configured source set, no file reads. Unequal stamps only mean
/// "look closer" ([`source_content_fingerprint`]); equal stamps mean unchanged.
pub fn source_stamp(root: &Path, config: &Config) -> Result<String, ArchguardError> {
    let mut files = pipeline::walk_files(root, config)?;
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    let mut hash = Sha256::new();
    for file in &files {
        hash.update(file.rel_path.as_bytes());
        hash.update(b"\0");
        hash.update(file.project.as_bytes());
        hash.update(b"\0");
        match FileStamp::of_path(&file.path) {
            FileStamp::Missing => hash.update(b"-"),
            FileStamp::Stamped { secs, nanos, len } => {
                hash.update(secs.to_le_bytes());
                hash.update(nanos.to_le_bytes());
                hash.update(len.to_le_bytes());
            }
        }
        hash.update(b"\n");
    }
    // A few small Cargo.toml reads: edits to them must change the stamp too.
    pipeline::hash_manifests(
        root,
        files
            .iter()
            .filter(|file| file.lang == archguard_extract::Lang::Rust)
            .map(|file| file.rel_path.as_str()),
        &mut hash,
    );
    Ok(format!("{:x}", hash.finalize()))
}

/// Hash of the configured source set's paths, projects and bytes, without
/// mtimes: a touch keeps it, an edit changes it. Not the cache key.
pub fn source_content_fingerprint(root: &Path, config: &Config) -> Result<String, ArchguardError> {
    let mut files = pipeline::walk_files(root, config)?;
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    let chunks = archguard_flow_common::parallel::map_chunks(&files, 16, |chunk| {
        let mut buf = [0u8; 64 * 1024];
        chunk
            .iter()
            .map(|file| FileStamp::hash_file(&file.path, &mut buf).1)
            .collect::<Vec<_>>()
    });
    let mut hash = Sha256::new();
    for (file, content) in files.iter().zip(chunks.into_iter().flatten()) {
        hash.update(file.rel_path.as_bytes());
        hash.update(b"\0");
        hash.update(file.project.as_bytes());
        hash.update(b"\0");
        match content {
            Some((len, digest)) => {
                hash.update([1]);
                hash.update(len.to_le_bytes());
                hash.update(digest);
            }
            None => hash.update([0]),
        }
    }
    pipeline::hash_manifests(
        root,
        files
            .iter()
            .filter(|file| file.lang == archguard_extract::Lang::Rust)
            .map(|file| file.rel_path.as_str()),
        &mut hash,
    );
    Ok(format!("{:x}", hash.finalize()))
}

/// The hashed state of one file, or a sentinel when it cannot be stat'ed.
enum FileStamp {
    Missing,
    Stamped { secs: i64, nanos: u32, len: u64 },
}

impl FileStamp {
    /// Single-open `fstat` + streaming SHA-256 of one file into a caller-owned
    /// buffer, avoiding extra `stat` syscalls and per-file heap allocations.
    fn hash_file(path: &Path, buf: &mut [u8]) -> (Self, Option<(u64, [u8; 32])>) {
        use std::io::Read;
        let Ok(mut file) = fs::File::open(path) else {
            return (Self::Missing, None);
        };
        let stamp = file
            .metadata()
            .ok()
            .map(|m| Self::from_metadata(&m))
            .unwrap_or(Self::Missing);
        let mut hasher = Sha256::new();
        let mut total = 0u64;
        loop {
            match file.read(buf) {
                Ok(0) => return (stamp, Some((total, hasher.finalize().into()))),
                Ok(n) => {
                    total += n as u64;
                    hasher.update(&buf[..n]);
                }
                Err(_) => return (stamp, None),
            }
        }
    }

    fn from_metadata(metadata: &fs::Metadata) -> Self {
        let Ok(modified) = metadata.modified() else {
            return Self::Missing;
        };
        let Ok(since_epoch) = modified.duration_since(UNIX_EPOCH) else {
            return Self::Missing;
        };
        Self::Stamped {
            secs: since_epoch.as_secs() as i64,
            nanos: since_epoch.subsec_nanos(),
            len: metadata.len(),
        }
    }

    fn of_path(path: &Path) -> Self {
        fs::metadata(path)
            .ok()
            .map(|m| Self::from_metadata(&m))
            .unwrap_or(Self::Missing)
    }
}

/// Commit `graph` plus `fp` as one entry at `<dir>/.archguard/cache.json`,
/// creating the cache directory as a real directory. Any
/// repository-controlled symlink on the way (`O_NOFOLLOW` violations,
/// non-directory `.archguard`) returns `Err` instead of following it;
/// [`crate::effective::analyze_cached`] turns that into a warning, so analysis
/// never depends on the cache being writable.
#[tracing::instrument(skip_all)]
pub fn save_graph(dir: &Path, graph: &Graph, fp: &str) -> Result<(), ArchguardError> {
    save_entry(dir, graph, &SourceNames::new(), fp, &[], None)
}

#[tracing::instrument(skip_all)]
fn save_entry(
    dir: &Path,
    graph: &Graph,
    source_names: &SourceNames,
    fp: &str,
    warnings: &[String],
    file_scans: Option<&FileScans>,
) -> Result<(), ArchguardError> {
    let json = serde_json::to_vec(&CacheEntryRef {
        schema_version: CACHE_SCHEMA,
        fingerprint: fp,
        graph,
        source_names,
        warnings,
        file_scans,
    })
    .map_err(|e| ArchguardError::Analysis(e.to_string()))?;
    safe::save(dir, &json).map_err(ArchguardError::Io)
}

/// Load the cached graph iff the entry at `<dir>/.archguard/cache.json`
/// is a regular file that parses and carries `fp`; `None` on any
/// mismatch, missing file, symlink, non-file or parse error.
#[tracing::instrument(skip_all)]
pub fn load_graph_if_fresh(dir: &Path, fp: &str) -> Option<Graph> {
    load_entry(dir, fp).map(|entry| entry.graph)
}

#[tracing::instrument(skip_all)]
fn load_entry(dir: &Path, fp: &str) -> Option<CacheEntry> {
    let raw = safe::load_matching(dir, CACHE_SCHEMA, fp)?;
    let entry: CacheEntry = serde_json::from_str(&raw).ok()?;
    (entry.schema_version == CACHE_SCHEMA && entry.fingerprint == fp && valid_graph(&entry.graph))
        .then_some(entry)
}

/// Fast-reject compact cache entries whose leading `schema_version` or
/// `fingerprint` does not match, avoiding full I/O and JSON deserialisation
/// on misses. Returns `false` for non-compact layouts so `serde_json` decides.
fn header_mismatch(prefix: &[u8], schema: u32, fp: &str) -> bool {
    let Some(rest) = prefix.strip_prefix(b"{\"schema_version\":") else {
        return false;
    };
    let Some(comma) = rest.iter().position(|&b| b == b',') else {
        return false;
    };
    let Ok(s) = std::str::from_utf8(&rest[..comma]) else {
        return false;
    };
    let Ok(parsed_schema) = s.parse::<u32>() else {
        return false;
    };
    if parsed_schema != schema {
        return true;
    }
    let Some(fp_rest) = rest[comma..].strip_prefix(b",\"fingerprint\":\"") else {
        return false;
    };
    let Some(end) = fp_rest.iter().position(|&b| b == b'"') else {
        return false;
    };
    &fp_rest[..end] != fp.as_bytes()
}

/// Only canonical hierarchical extraction graphs are trusted as cache input.
fn valid_graph(graph: &Graph) -> bool {
    use archguard_core::NodeKind;
    if graph.schema_version != 1 {
        return false;
    }
    let len = graph.nodes.len();
    let mut names = HashSet::with_capacity(len);
    for (index, node) in graph.nodes.iter().enumerate() {
        if node.id.0 as usize != index || !names.insert(node.name.as_str()) {
            return false;
        }
    }
    if !valid_parent_chains(graph) {
        return false;
    }
    let mut pairs = HashSet::with_capacity(graph.edges.len());
    graph.edges.iter().all(|edge| {
        edge.from != edge.to
            && pairs.insert((edge.from, edge.to))
            && [edge.from, edge.to].iter().all(|id| {
                graph
                    .nodes
                    .get(id.0 as usize)
                    .is_some_and(|node| node.kind == NodeKind::File)
            })
            && edge
                .count
                .is_some_and(|count| count >= edge.refs.len() as u64)
    })
}

/// O(V) memoised check that every node's parent chain is acyclic and all modules.
fn valid_parent_chains(graph: &Graph) -> bool {
    use archguard_core::NodeKind;
    // 0 = unvisited, 1 = on current path, 2 = verified module chain.
    let mut state = vec![0u8; graph.nodes.len()];
    let mut chain = Vec::new();
    for (index, node) in graph.nodes.iter().enumerate() {
        if state[index] == 2 {
            continue;
        }
        let is_mod = node.kind == NodeKind::Module;
        if is_mod {
            state[index] = 1;
        }
        if !walk_parent_chain(graph, node.parent, &mut state, &mut chain) {
            return false;
        }
        if is_mod {
            state[index] = 2;
        }
        for idx in chain.drain(..) {
            state[idx] = 2;
        }
    }
    true
}

fn walk_parent_chain(
    graph: &Graph,
    mut parent: Option<archguard_core::NodeId>,
    state: &mut [u8],
    chain: &mut Vec<usize>,
) -> bool {
    while let Some(id) = parent {
        let idx = id.0 as usize;
        let Some(ancestor) = graph.nodes.get(idx) else {
            return false;
        };
        if ancestor.kind != archguard_core::NodeKind::Module || state[idx] == 1 {
            return false;
        }
        if state[idx] == 2 {
            break;
        }
        state[idx] = 1;
        chain.push(idx);
        parent = ancestor.parent;
    }
    true
}

/// [`extraction_key`] of this release; reads the C/C++ include directories itself.
#[cfg(test)]
pub(crate) fn extraction_fingerprint(
    root: &Path,
    files: &[SourceFile],
    config: &Config,
) -> Result<String, ArchguardError> {
    let cpp_dirs = pipeline::cpp_include_dirs(root, files);
    extraction_key(root, files, config, build_identity(), &cpp_dirs)
}

/// The running archguard build: release plus a hash of the executable's
/// bytes. The same binary gives the same identity wherever it lies (CI
/// downloads it fresh each run); any rebuild that changes code changes it.
fn build_identity() -> &'static str {
    static ID: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let version = env!("CARGO_PKG_VERSION");
        let debug = cfg!(debug_assertions);
        match std::env::current_exe().and_then(|exe| exe_identity(&exe, debug)) {
            Ok(hash) => format!("{version} {hash:016x}"),
            // Unknown build: never match another run's entry.
            Err(_) => format!("{version} {:?}", std::time::SystemTime::now()),
        }
    });
    &ID
}

/// The identity of the executable at `path`. A debug build stamps it by
/// size and modification time instead of hashing ~100 MB at every start:
/// each rebuild writes a new file, and debug builds are never shared.
fn exe_identity(path: &Path, debug: bool) -> std::io::Result<u64> {
    if !debug {
        return file_identity(path);
    }
    let FileStamp::Stamped { secs, nanos, len } = FileStamp::of_path(path) else {
        return Err(std::io::Error::other("executable cannot be stat'ed"));
    };
    let mut hasher = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&(secs, nanos, len), &mut hasher);
    Ok(std::hash::Hasher::finish(&hasher))
}

/// Streaming hash of a file's bytes. `DefaultHasher::new` has fixed keys, so
/// it is stable for one binary, which is all a build identity needs.
fn file_identity(path: &Path) -> std::io::Result<u64> {
    use std::hash::Hasher;
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let mut hasher = std::hash::DefaultHasher::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        match file.read(&mut buf)? {
            0 => return Ok(hasher.finish()),
            n => hasher.write(&buf[..n]),
        }
    }
}

/// The cache key of one extraction. `version` is [`build_identity`], so a
/// parser fix takes effect on an unchanged repo, released or not.
/// `cpp_dirs` comes from [`pipeline::cpp_include_dirs`].
#[tracing::instrument(skip_all)]
fn extraction_key(
    root: &Path,
    files: &[SourceFile],
    config: &Config,
    version: &str,
    cpp_dirs: &BTreeSet<String>,
) -> Result<String, ArchguardError> {
    let mut hash = Sha256::new();
    hash.update(CACHE_SCHEMA.to_le_bytes());
    hash.update(version.len().to_le_bytes());
    hash.update(version);
    hash.update(fingerprint(files));
    hash.update(crate::go_sources::fingerprint(root, files));
    hash.update(serde_json::to_vec(&config.project).expect("project config serializes"));
    // Cargo manifests decide which `use` statements link workspace crates.
    crate::pipeline::hash_manifests(
        root,
        files
            .iter()
            .filter(|file| file.lang == archguard_extract::Lang::Rust)
            .map(|file| file.rel_path.as_str()),
        &mut hash,
    );
    // C/C++ include directories from compile_commands.json and CMakeLists.txt.
    if files
        .iter()
        .any(|file| file.lang == archguard_extract::Lang::Cpp)
    {
        hash.update(serde_json::to_vec(cpp_dirs).expect("include dirs serialize"));
    }
    // PSR-4 mappings participate in resolution even for declared source roots.
    match fs::read(root.join("composer.json")) {
        Ok(bytes) => {
            hash.update([1]);
            hash.update(bytes);
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => hash.update([0]),
        Err(error) => return Err(error.into()),
    }
    Ok(format!("{:x}", hash.finalize()))
}

/// Platform-safe cache storage: descriptor-relative no-follow access
/// on unix, at minimum unique-temp-file + atomic rename elsewhere.
#[cfg(unix)]
pub(crate) mod safe {
    use std::fs::File;
    use std::io::Read;
    use std::path::Path;

    use rustix::fs::{Mode, OFlags, openat};

    use super::{CACHE_DIR, CACHE_FILE};
    use archguard_flow_common::project_files::safe::{
        dir_flags, open_project_directory, write_atomic,
    };

    pub fn save(dir: &Path, json: &[u8]) -> std::io::Result<()> {
        let cache = open_project_directory(dir)?;
        write_atomic(&cache, Path::new(CACHE_FILE), json, true)
    }

    #[cfg(test)]
    pub fn load(dir: &Path) -> Option<String> {
        let mut file = open_cache_file(dir)?;
        let mut raw = String::new();
        file.read_to_string(&mut raw).ok()?;
        Some(raw)
    }

    pub fn load_matching(dir: &Path, schema: u32, fp: &str) -> Option<String> {
        let mut file = open_cache_file(dir)?;
        let mut head = [0u8; 256];
        let mut filled = 0;
        while filled < head.len() {
            match file.read(&mut head[filled..]).ok()? {
                0 => break,
                n => filled += n,
            }
        }
        if super::header_mismatch(&head[..filled], schema, fp) {
            return None;
        }
        let cap = file.metadata().map(|m| m.len() as usize).unwrap_or(filled);
        let mut buf = Vec::with_capacity(cap.max(filled));
        buf.extend_from_slice(&head[..filled]);
        file.read_to_end(&mut buf).ok()?;
        String::from_utf8(buf).ok()
    }

    fn open_cache_file(dir: &Path) -> Option<File> {
        let root = openat(rustix::fs::CWD, dir, dir_flags(true), Mode::empty()).ok()?;
        let cache = openat(&root, CACHE_DIR, dir_flags(false), Mode::empty()).ok()?;
        let entry = openat(
            &cache,
            CACHE_FILE,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .ok()?;
        Some(File::from(entry))
    }
}

#[cfg(not(unix))]
mod safe {
    use std::path::Path;

    use super::{CACHE_DIR, CACHE_FILE};
    use archguard_flow_common::project_files::{read_repo_file, write_project_file};

    /// Without a no-follow syscall (Windows has none) the shared project
    /// writer refuses a symlinked `.archguard` or `cache.json` and publishes
    /// through a unique temporary file plus one atomic rename.
    pub fn save(dir: &Path, json: &[u8]) -> std::io::Result<()> {
        write_project_file(dir, Path::new(CACHE_FILE), json, true).map(drop)
    }

    pub fn load(dir: &Path) -> Option<String> {
        // No size bound, like the unix load.
        let bytes = read_repo_file(dir, &Path::new(CACHE_DIR).join(CACHE_FILE), u64::MAX - 1);
        String::from_utf8(bytes.ok()?).ok()
    }

    pub fn load_matching(dir: &Path, schema: u32, fp: &str) -> Option<String> {
        let raw = load(dir)?;
        (!super::header_mismatch(raw.as_bytes(), schema, fp)).then_some(raw)
    }
}

/// The extraction of `files`: graph, [`SourceNames`], warnings, optional
/// cached [`FileScans`] and whether the cache served them.
pub(crate) type Extracted = (Graph, SourceNames, Vec<String>, Option<FileScans>, bool);

/// [`extract_cached`] when `cached`, else a plain build that leaves the cache alone.
pub(crate) fn extract(
    root: &Path,
    files: &[SourceFile],
    config: &Config,
    cached: bool,
) -> Result<Extracted, ArchguardError> {
    if cached {
        return extract_cached(root, files, config);
    }
    let (graph, names, warnings) = pipeline::build_graph_named(root, files, config)?;
    Ok((graph, names, warnings, None, false))
}

pub(crate) fn extract_cached(
    root: &Path,
    files: &[SourceFile],
    config: &Config,
) -> Result<Extracted, ArchguardError> {
    // Read once: key, graph and the recheck below all use the same directories.
    let cpp_dirs = pipeline::cpp_include_dirs(root, files);
    let key = || extraction_key(root, files, config, build_identity(), &cpp_dirs);
    let fp = key()?;
    if let Some(entry) = load_entry(root, &fp) {
        return Ok((
            entry.graph,
            entry.source_names,
            entry.warnings,
            entry.file_scans,
            true,
        ));
    }
    let (full, names, mut warnings) =
        pipeline::build_graph_included(root, files, config, cpp_dirs.clone())?;
    let scans = FileScans::collect(files, &config.project.source_roots);
    // A source changing during extraction must not be saved under an old key.
    if key()? != fp {
        warnings.insert(
            0,
            "sources changed during extraction; cache was not written".into(),
        );
        return Ok((full, names, warnings, Some(scans), false));
    }
    if let Err(e) = save_entry(root, &full, &names, &fp, &warnings, Some(&scans)) {
        warnings.insert(
            0,
            format!(
                "graph cache {} not written ({e}); analysis is unaffected",
                root.join(CACHE_DIR).display()
            ),
        );
    }
    Ok((full, names, warnings, Some(scans), false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use archguard_extract::Lang;
    use std::fs::File;
    use std::time::SystemTime;

    /// Write `files` (path, content) into a fresh temp dir, mirroring
    /// the T22 integration fixture: a → b → c → a cycle under `src`.
    fn fixture(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("temp dir");
        for (rel, content) in files {
            let path = dir.path().join(rel);
            fs::create_dir_all(path.parent().expect("parent dir")).expect("create dirs");
            fs::write(path, content).expect("write file");
        }
        dir
    }

    #[test]
    fn stamp_follows_size_and_mtime_content_fingerprint_ignores_touch() {
        let dir = fixture(&[("src/a.py", "x = 1\n")]);
        let mut config = Config::default();
        config.project.source_roots = vec!["src".into()];
        let path = dir.path().join("src/a.py");
        let stamp = || source_stamp(dir.path(), &config).unwrap();
        let content = || source_content_fingerprint(dir.path(), &config).unwrap();
        let (s0, c0) = (stamp(), content());
        assert_eq!(stamp(), s0, "stable");

        let later = SystemTime::now() + std::time::Duration::from_secs(60);
        let set_mtime = || {
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(later)
                .unwrap();
        };
        set_mtime();
        assert_ne!(stamp(), s0, "mtime change");
        assert_eq!(content(), c0, "touch keeps content hash");

        let s1 = stamp();
        fs::write(&path, "x = 12\n").unwrap();
        set_mtime();
        assert_ne!(stamp(), s1, "size change with same mtime");
        assert_ne!(content(), c0, "edit changes content hash");
    }

    #[test]
    fn stamp_follows_cargo_manifests_and_project_assignment() {
        let dir = fixture(&[
            ("src/lib.rs", "pub fn a() {}\n"),
            ("Cargo.toml", "[package]\nname = \"a\"\n"),
        ]);
        let mut config = Config::default();
        config.project.source_roots = vec!["src".into()];
        let stamp = |c: &Config| source_stamp(dir.path(), c).unwrap();
        let s0 = stamp(&config);
        fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"b\"\n").unwrap();
        let s1 = stamp(&config);
        assert_ne!(s1, s0, "manifest edit");

        // A new build file only renames the project of a source file.
        let dir = fixture(&[("svc/src/main/scala/A.scala", "class A\n")]);
        let mut config = Config::default();
        config.project.source_roots = vec!["svc".into()];
        let before = source_stamp(dir.path(), &config).unwrap();
        fs::write(dir.path().join("svc/build.sbt"), "name := \"svc\"\n").unwrap();
        assert_ne!(
            source_stamp(dir.path(), &config).unwrap(),
            before,
            "project"
        );
    }

    #[test]
    fn schema_two_csharp_cache_is_rebuilt_with_block_namespaces() {
        let dir = fixture(&[(
            "src/Elsewhere/Widget.cs",
            "namespace Acme.Domain\n{\n    public class Widget {}\n}\n",
        )]);
        let mut config = Config::default();
        config.project.source_roots = vec!["src".into()];
        config.project.languages = vec!["cs".into()];
        let files = pipeline::walk_files(dir.path(), &config).unwrap();

        // Schema 2 used the same source/config fingerprint but missed block
        // namespaces whose opening brace was on the following line. Recreate
        // that valid old cache without modifying any source bytes or stamps.
        let mut old_hash = Sha256::new();
        old_hash.update(2_u32.to_le_bytes());
        old_hash.update(fingerprint(&files));
        old_hash.update(serde_json::to_vec(&config.project).unwrap());
        old_hash.update([0]); // no composer.json in this C# fixture
        let old_fingerprint = format!("{:x}", old_hash.finalize());
        let mut builder = archguard_core::GraphBuilder::new();
        builder.ensure_path("Elsewhere/Widget.cs", Some("cs"));
        let old_graph = builder.build(dir.path().to_string_lossy().into_owned());
        assert!(valid_graph(&old_graph));
        fs::create_dir(dir.path().join(CACHE_DIR)).unwrap();
        fs::write(
            dir.path().join(CACHE_DIR).join(CACHE_FILE),
            serde_json::to_vec(&CacheEntryRef {
                schema_version: 2,
                fingerprint: &old_fingerprint,
                graph: &old_graph,
                source_names: &SourceNames::new(),
                warnings: &[],
                file_scans: None,
            })
            .unwrap(),
        )
        .unwrap();

        let (graph, _, _, _, hit) = extract_cached(dir.path(), &files, &config).unwrap();
        assert!(
            !hit,
            "old extractor results must not survive a semantic change"
        );
        assert!(
            graph
                .nodes
                .iter()
                .any(|node| node.name == "Acme/Domain/Widget.cs")
        );
        assert!(
            !graph
                .nodes
                .iter()
                .any(|node| node.name == "Elsewhere/Widget.cs")
        );
        let (warm, _, _, scans, hit) = extract_cached(dir.path(), &files, &config).unwrap();
        assert!(hit, "the rebuilt current-version cache is reusable");
        assert!(scans.is_some(), "warm hit carries cached FileScans");
        assert_eq!(warm, graph);
    }

    #[test]
    fn schema_five_php_cache_is_rebuilt_with_qualified_names() {
        let dir = fixture(&[
            (
                "src/A/User.php",
                "<?php\nnamespace A;\nclass User { function f() { return new \\B\\Repo(); } }\n",
            ),
            ("src/B/Repo.php", "<?php\nnamespace B;\nclass Repo {}\n"),
        ]);
        let mut config = Config::default();
        config.project.source_roots = vec!["src".into()];
        config.project.languages = vec!["php".into()];
        let files = pipeline::walk_files(dir.path(), &config).unwrap();

        // Schema 5 ignored fully-qualified names in code: the same sources
        // produced no edge. Its entry must not be served after the fix.
        let mut builder = archguard_core::GraphBuilder::new();
        builder.ensure_path("A/User.php", Some("php"));
        builder.ensure_path("B/Repo.php", Some("php"));
        let old_graph = builder.build(dir.path().to_string_lossy().into_owned());
        fs::create_dir(dir.path().join(CACHE_DIR)).unwrap();
        fs::write(
            dir.path().join(CACHE_DIR).join(CACHE_FILE),
            serde_json::to_vec(&CacheEntryRef {
                schema_version: 5,
                fingerprint: &extraction_fingerprint(dir.path(), &files, &config).unwrap(),
                graph: &old_graph,
                source_names: &SourceNames::new(),
                warnings: &[],
                file_scans: None,
            })
            .unwrap(),
        )
        .unwrap();

        let (graph, _, _, _, hit) = extract_cached(dir.path(), &files, &config).unwrap();
        assert!(!hit, "schema 5 results lack qualified-name edges");
        assert_eq!(graph.edges.len(), 1);
    }

    #[test]
    fn schema_six_java_cache_is_rebuilt_with_qualified_names() {
        let dir = fixture(&[
            (
                "src/a/User.java",
                "package a;\nclass User { b.Repo repo = new b.Repo(); }\n",
            ),
            ("src/b/Repo.java", "package b;\npublic class Repo {}\n"),
        ]);
        let mut config = Config::default();
        config.project.source_roots = vec!["src".into()];
        config.project.languages = vec!["java".into()];
        let files = pipeline::walk_files(dir.path(), &config).unwrap();

        // Schema 6 ignored qualified Java/C# names in code: the same sources
        // produced no edge. Its entry must not be served after the fix.
        let mut builder = archguard_core::GraphBuilder::new();
        builder.ensure_path("a/User.java", Some("java"));
        builder.ensure_path("b/Repo.java", Some("java"));
        let old_graph = builder.build(dir.path().to_string_lossy().into_owned());
        fs::create_dir(dir.path().join(CACHE_DIR)).unwrap();
        fs::write(
            dir.path().join(CACHE_DIR).join(CACHE_FILE),
            serde_json::to_vec(&CacheEntryRef {
                schema_version: 6,
                fingerprint: &extraction_fingerprint(dir.path(), &files, &config).unwrap(),
                graph: &old_graph,
                source_names: &SourceNames::new(),
                warnings: &[],
                file_scans: None,
            })
            .unwrap(),
        )
        .unwrap();

        let (graph, _, _, _, hit) = extract_cached(dir.path(), &files, &config).unwrap();
        assert!(!hit, "schema 6 results lack Java qualified-name edges");
        assert_eq!(graph.edges.len(), 1);
    }

    #[test]
    fn another_archguard_version_gives_another_extraction_key() {
        let dir = fixture(&[("src/a.ts", "export const a = 1;\n")]);
        let files = pipeline::walk_files(dir.path(), &Config::default()).unwrap();
        let none = BTreeSet::new();
        let key = |version| extraction_key(dir.path(), &files, &Config::default(), version, &none);
        assert_eq!(key("0.2.1").unwrap(), key("0.2.1").unwrap());
        assert_ne!(key("0.2.1").unwrap(), key("0.2.2").unwrap());
    }

    #[test]
    fn a_copied_binary_keeps_its_identity_and_a_changed_one_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            dir.path().join("a"),
            dir.path().join("b"),
            dir.path().join("c"),
        );
        // Longer than one read chunk, so the streaming loop runs more than once.
        let bytes: Vec<u8> = (0..200_000_u32).map(|i| i as u8).collect();
        fs::write(&a, &bytes).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&b, &bytes).unwrap();
        let mut changed = bytes.clone();
        changed[150_000] ^= 1;
        fs::write(&c, &changed).unwrap();
        assert_eq!(file_identity(&a).unwrap(), file_identity(&b).unwrap());
        assert_ne!(file_identity(&a).unwrap(), file_identity(&c).unwrap());
    }

    /// Debug builds skip hashing their ~100 MB binary: every rebuild writes
    /// a new file, so size and modification time tell builds apart.
    #[test]
    fn a_debug_build_is_told_apart_by_its_stamp() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("archguard");
        fs::write(&exe, b"build one").unwrap();
        let first = exe_identity(&exe, true).unwrap();
        assert_eq!(exe_identity(&exe, true).unwrap(), first, "same file");
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&exe, b"build one").unwrap();
        assert_ne!(exe_identity(&exe, true).unwrap(), first, "relinked");
        // A release build hashes the bytes: the rewrite keeps its identity.
        assert_eq!(
            exe_identity(&exe, false).unwrap(),
            file_identity(&exe).unwrap()
        );
    }

    #[test]
    fn a_cache_of_another_build_of_the_same_version_is_not_used() {
        let dir = fixture(&[("src/a.ts", "export const a = 1;\n")]);
        let config = Config::default();
        let files = pipeline::walk_files(dir.path(), &config).unwrap();
        // An older binary of this release wrote an empty graph under its key.
        let none = BTreeSet::new();
        let old = extraction_key(
            dir.path(),
            &files,
            &config,
            env!("CARGO_PKG_VERSION"),
            &none,
        );
        let stale = archguard_core::GraphBuilder::new().build("stale".into());
        save_graph(dir.path(), &stale, &old.unwrap()).unwrap();

        let (graph, _, _, _, hit) = extract_cached(dir.path(), &files, &config).unwrap();
        assert!(!hit, "a result of another build must not be served");
        assert_ne!(graph, stale);
        let (warm, _, _, _, hit) = extract_cached(dir.path(), &files, &config).unwrap();
        assert!(hit, "the same build reuses its own entry");
        assert_eq!(warm, graph);
    }

    #[test]
    fn fingerprint_is_order_independent_and_sensitive_to_len_and_mtime() {
        let dir = fixture(&[
            ("x.ts", "export const x = 1;\n"),
            ("y.ts", "export const y = 2;\n"),
        ]);
        let source = |rel: &str| SourceFile {
            path: dir.path().join(rel),
            rel_path: rel.to_string(),
            lang: Lang::Ts,
            project: String::new(),
        };
        let forward = vec![source("x.ts"), source("y.ts")];
        let backward = vec![source("y.ts"), source("x.ts")];
        assert_eq!(
            fingerprint(&forward),
            fingerprint(&backward),
            "order must not matter"
        );
        assert_eq!(fingerprint(&[]), fingerprint(&[]));

        // Same rel_path and len, changed mtime → different fingerprint.
        let before = fingerprint(&forward);
        let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        File::options()
            .write(true)
            .open(dir.path().join("x.ts"))
            .expect("open")
            .set_modified(time)
            .expect("set mtime");
        assert_ne!(before, fingerprint(&forward), "mtime change must matter");

        // Changed length → different fingerprint.
        let before = fingerprint(&forward);
        fs::write(dir.path().join("y.ts"), "export const y = 222;\n").expect("grow");
        assert_ne!(before, fingerprint(&forward), "length change must matter");

        // A vanished file cannot panic and yields yet another value.
        fs::remove_file(dir.path().join("x.ts")).expect("remove");
        assert_ne!(before, fingerprint(&forward), "missing file must differ");
    }

    #[test]
    fn load_graph_if_fresh_is_none_without_a_valid_pair() {
        let dir = fixture(&[("x.ts", "export const x = 1;\n")]);
        let graph = Graph {
            semantic: None,
            review_kpis: None,
            schema_version: 1,
            root: "proj".to_string(),
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        // Nothing cached yet.
        assert!(load_graph_if_fresh(dir.path(), "abc").is_none());

        save_graph(dir.path(), &graph, "abc").expect("save");
        assert_eq!(
            load_graph_if_fresh(dir.path(), "abc").as_ref(),
            Some(&graph)
        );
        assert!(
            load_graph_if_fresh(dir.path(), "abd").is_none(),
            "fingerprint mismatch"
        );

        // Corrupt graph: no panic, just no graph.
        fs::write(dir.path().join(".archguard").join(CACHE_FILE), "{ not json").expect("corrupt");
        assert!(
            load_graph_if_fresh(dir.path(), "abc").is_none(),
            "parse error tolerated"
        );
    }

    fn symlink_dir(target: &Path, link: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).expect("symlink");
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(target, link).expect("symlink");
    }

    #[test]
    fn a_symlinked_archguard_directory_is_neither_written_nor_read() {
        let root = tempfile::tempdir().expect("root");
        let outside = tempfile::tempdir().expect("outside");
        symlink_dir(outside.path(), &root.path().join(CACHE_DIR));
        assert!(safe::save(root.path(), b"{}").is_err());
        assert_eq!(fs::read_dir(outside.path()).expect("list").count(), 0);
        fs::write(outside.path().join(CACHE_FILE), "{}").expect("plant");
        assert!(safe::load(root.path()).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn a_symlinked_cache_file_is_not_written_through() {
        let root = tempfile::tempdir().expect("root");
        let outside = tempfile::tempdir().expect("outside");
        let target = outside.path().join("victim");
        fs::write(&target, "keep").expect("victim");
        fs::create_dir(root.path().join(CACHE_DIR)).expect("dir");
        std::os::windows::fs::symlink_file(&target, root.path().join(CACHE_DIR).join(CACHE_FILE))
            .expect("symlink");
        let _ = safe::save(root.path(), b"{}");
        assert_eq!(fs::read_to_string(&target).expect("victim"), "keep");
        assert!(safe::load(root.path()).is_none());
    }

    #[test]
    fn header_mismatch_fast_rejects_compact_and_defers_non_compact() {
        let compact = br#"{"schema_version":9,"fingerprint":"deadbeef","graph":{}}"#;
        assert!(!header_mismatch(compact, 9, "deadbeef"));
        assert!(header_mismatch(compact, 8, "deadbeef"));
        assert!(header_mismatch(compact, 9, "cafebabe"));
        // Pretty-printed or reordered JSON defers to full serde_json parse.
        let pretty = b"{\n  \"schema_version\": 9,\n  \"fingerprint\": \"deadbeef\"\n}";
        assert!(!header_mismatch(pretty, 9, "other"));
    }

    #[test]
    fn valid_graph_rejects_parent_cycles_and_file_parents() {
        use archguard_core::{Node, NodeId, NodeKind};
        let mk = |id, name: &str, kind, parent: Option<u32>| Node {
            id: NodeId(id),
            name: name.into(),
            kind,
            parent: parent.map(NodeId),
            lang: None,
        };
        let base = |nodes| Graph {
            semantic: None,
            review_kpis: None,
            schema_version: 1,
            root: "r".into(),
            nodes,
            edges: Vec::new(),
        };
        // Valid: m0 <- m1 <- f2
        assert!(valid_graph(&base(vec![
            mk(0, "a", NodeKind::Module, None),
            mk(1, "a/b", NodeKind::Module, Some(0)),
            mk(2, "a/b/c.rs", NodeKind::File, Some(1)),
        ])));
        // Cycle: m0 <-> m1
        assert!(!valid_graph(&base(vec![
            mk(0, "a", NodeKind::Module, Some(1)),
            mk(1, "b", NodeKind::Module, Some(0)),
        ])));
        // Self-loop on module
        assert!(!valid_graph(&base(vec![mk(
            0,
            "a",
            NodeKind::Module,
            Some(0)
        )])));
        // File as parent
        assert!(!valid_graph(&base(vec![
            mk(0, "a.rs", NodeKind::File, None),
            mk(1, "b.rs", NodeKind::File, Some(0)),
        ])));
    }
}
