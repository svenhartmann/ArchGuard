# ADR 0026: Extract `archguard-services` and `archguard-semantic` from `archguard-engine`

- **Status:** accepted
- **Date:** 2026-12-02

## Context

When [ADR 0009](0009-desktop-ui-crate.md) evaluated splitting `archguard-engine` on
2026-11-10, the crate held about 52,800 lines in 73 modules and generated Slint code
dominated rebuild times. Extracting `archguard-desktop-ui` solved the desktop rebuild
bottleneck, and [ADR 0025](0025-search-crate.md) later extracted `archguard-search`
(~3,200 lines) out of the services pipeline.

Since then, `archguard-engine` has grown to **201 files and 89,584 LOC** (~25% of the
entire workspace) and aggregates:

- **17 workspace dependencies** (`core`, `extract`, `analysis`, `report`, `store`,
  `terraform`, `search`, and all 10 `flow-*` crates),
- **Heavy domain-specific external parsers and platform confinement crates** that are
  used by only one subsystem each: `sqlparser` (SQL/DDL table analysis), `scip` and
  `protobuf` (Rust SCIP semantic indexing), `hcl-edit` (Terraform deployments and
  Painless), `landlock` (Linux compiler sandbox), and `windows-sys` (Windows
  AppContainer confinement), plus the `archguard-confine` helper binary.

By contrast, `archguard-core` currently stands at 36 files / 13,064 LOC with zero
workspace dependencies and does not require a split.

Splitting the two largest, cleanest domain subsystems out of `archguard-engine` into
Layer 2 crates (`archguard-services` first, then `archguard-semantic`) gives:

1. **Compiler-enforced subsystem boundaries** instead of module conventions inside a
   200-file crate.
2. **Faster crate-local inner loops** (`cargo test -p archguard-services`,
   `cargo test -p archguard-semantic`, `cargo clippy -p ...`) without rebuilding the
   rest of the engine.
3. **Isolated heavy dependencies** (`sqlparser` in `archguard-services`;
   `scip`/`protobuf`/`landlock`/`windows-sys` in `archguard-semantic`).
4. **Lower merge contention** in `crates/archguard-engine/src/`.

## Preconditions

1. **Wait for `Cargo.lock` ownership to clear.** Every new workspace member updates
   `Cargo.lock` (required by `--locked` in `scripts/checks/check_architecture.py` and
   CI). Do not start Stage 1 while `coordinator session 54815940` (`slint-size` loop)
   holds `Cargo.lock` in `.git/agent-tasks.md`.
2. **Measure before and after (ADR 0009 rule).** Record baseline timings (median of
   three runs) for `cargo build -p archguard-engine`,
   `cargo test -p archguard-engine --no-run`, and incremental edits in
   `services.rs` and `semantic_calls.rs` before Stage 1 and after each stage.
3. **Byte-identical behaviour.** All CLI golden tests (`archguard-cli` `goldens::`),
   self-trace span names (`self_trace_cli::`), and `archguard check .` must stay
   unchanged across every step.

## Decision

Split `archguard-engine` iteratively in three small, independently verifiable stages:
a zero-new-crate substrate cleanup (Stage 0), followed by `archguard-services`
(Stage 1), followed by `archguard-semantic` (Stage 2).

### Stage 0: Shared substrate cleanup (no new crate, no `Cargo.lock` change)

Remove the four small cross-cutting links that would otherwise block clean L2 crate
boundaries:

1. **Subprocess runner (`go_calls::{execute, wait, Stop}`).** Already noted in
   [ADR 0009](0009-desktop-ui-crate.md) as the misplaced hub used by
   `manifest_render.rs`, `security.rs`, `change_context.rs`, and compiler call
   analyzers. Move it into `archguard-flow-common::process` (pure `std::process`, zero
   new external dependencies).
2. **Trace sequence builder (`trace_sequences.rs`, 145 LOC).** Depends only on
   `archguard-core` types and `std::collections::BTreeMap`, and is shared by
   `service_traces.rs` and `runtime_traces/span.rs`. Move it into
   `archguard-core::trace_sequences`.
3. **No-follow repo file readers (`project_files::{read_repo_file, read_manifest}`).**
   Promote the read-only no-follow helpers into `archguard-flow-common::repo_file`,
   which already owns `rustix` (`fs`) and `read_repo_file_optional` /
   `read_repo_file_capped`. `write_project_file` stays in `archguard-engine` (or is
   passed as a callback where needed).
4. **Line offset helper (`graphql_scan::line_starts`).** Replace its single semantic
   caller (`semantic_calls/painless_calls.rs`) with `archguard_flow_common::LineIndex`.

### Stage 1: Extract `archguard-services` (L2 — 55 files, ~23.7k LOC)

This is the cleanest boundary in `archguard-engine`: **53 service files (23,185 LOC)**
currently have only **one** incoming module (`services`) from six engine callers
(`arc42.rs`, `patterns.rs`, `review_session.rs`, `share_report.rs`, `structurizr.rs`,
`workspace.rs`) plus `lib.rs` re-exports.

1. **Crate contents.** Create `crates/archguard-services/` (Layer 2) containing:
   - `services.rs` and all 52 `service_*.rs` modules (projects, clients,
     communications, datastores, TNS, settings, tables, SQL/DDL, Liquibase, table
     access, deployments, Spring, flows, traces, Terraform),
   - `manifest_render.rs` and `manifest_render_tests.rs`,
   - `graphql_contracts.rs` (457 LOC; `archguard-engine::api_contracts` calls it via
     `archguard_services::graphql_contracts`),
   - `yaml_guarded.rs` (20 LOC; shared via `archguard_services::yaml_guarded` with
     `api_contracts` and `pattern_contracts`, keeping `serde_yaml_ng` out of
     `archguard-flow-common`).
2. **Workspace dependency allowlist (`scripts/checks/check_architecture.py` &
   `ARCHITECTURE.md` §3.2):**
   - Add `"services": {"core", "analysis", "flow-common", "terraform", "search"}`
     (`analysis` is used solely for `archguard_analysis::find_sccs` in `services.rs`).
   - Add `"services"` to `"engine"`. Drop `"terraform"` from `"engine"` (only
     `service_terraform.rs` calls `archguard-terraform`); drop `"search"` from
     `"engine"` if `lib.rs` re-exports the search helpers through `archguard-services`.
3. **External dependencies moved out of `archguard-engine`:**
   - `sqlparser` moves **100%** out of `archguard-engine` into `archguard-services`.
   - `archguard-services` declares `sqlparser`, `roxmltree`, `hcl-edit`,
     `serde_yaml_ng`, `serde`, `serde_json`, `ignore`, `toml`, `tracing`, and unix
     `rustix` (`fs`).
4. **Public API compatibility.** `archguard-engine/src/lib.rs` continues to re-export
   `analyze_services`, `analyze_services_with`, and all existing service/search types.
   `archguard-cli`, `archguard-mcp`, and `archguard-desktop` require zero import
   changes.
5. **Tests.** Module unit tests move with their source files. Pure service integration
   tests (`service_*.rs`, `sql_deep_chains.rs`, `graphql_contracts.rs`) move to
   `crates/archguard-services/tests/all.rs`. End-to-end tests that combine service
   topology with full engine pipelines stay in `crates/archguard-engine/tests/`.

### Stage 2: Extract `archguard-semantic` (L2 — ~37 files, ~15.3k LOC)

Isolate compiler-backed call/type extraction, SCIP indexing, performance metrics, and
compiler confinement from the core graph pipeline.

1. **Boundary decoupling before moving:**
   - Pass pre-walked file lists (`&[PathBuf]`) and `SourceNames` / `file_node_name`
     from `archguard-extract` (or a small shared `archguard-flow-common` helper)
     instead of calling `crate::pipeline::walk_files` and
     `crate::pipeline::file_node_name`.
   - Pass pre-collected `ReviewSources` into `performance::analyze` instead of calling
     `crate::review_sources::collect_review_sources`.
   - Keep `semantic_graph.rs` (pipeline integration) and `semantic_calls/memo.rs`
     (cache fingerprinting — or accept a `fingerprint` callback) in `archguard-engine`
     so `archguard-semantic` never depends on `pipeline` or `cache`.
   - Keep `rust_imports.rs` in `archguard-engine` (it feeds the core import graph;
     `syn` remains in `engine` while `proc-macro2`, `scip`, `protobuf`, `hcl-edit`,
     `landlock`, and `windows-sys` leave `engine`).
2. **Crate contents.** Create `crates/archguard-semantic/` (Layer 2) containing:
   - `semantic_calls.rs`, `semantic_calls/*` (Kotlin, Scala, C++, Ruby, Swift,
     Painless, Token calls),
   - `java_calls.rs`, `csharp_calls.rs`, `typescript_calls.rs`, `go_calls.rs`,
     `go_sources.rs`, `python_calls.rs`, `php_calls.rs`, `swift_sources.rs`,
     `rust_calls.rs`, `rust_scip.rs`, `rust_scip/*`, `rust_types.rs`,
   - `compiler_sandbox*`, `compiler_trust.rs`, `call_skips.rs`, `class_cohesion.rs`,
     `code_metrics.rs`, `performance.rs`.
3. **Confinement helper binary (`archguard-confine`).** Move the confinement
   implementation into `archguard_semantic::confine`, and keep a thin 5-line
   `crates/archguard-engine/src/bin/archguard-confine.rs` wrapper forwarding to
   `archguard_semantic::confine::main()` (or update CI/release scripts in one
   dedicated step). Keeping the thin binary wrapper avoids touching `.github/workflows`
   and release packaging scripts during the crate move.
4. **Workspace dependency allowlist (`scripts/checks/check_architecture.py` &
   `ARCHITECTURE.md` §3.2):**
   - Add `"semantic": {"core", "extract", "analysis", "flow-common"}` (prune
     `"analysis"` or `"extract"` if unused after decoupling).
   - Add `"semantic"` to `"engine"`.
5. **External dependencies moved out of `archguard-engine`:**
   - `scip`, `protobuf`, `proc-macro2`, `hcl-edit`, `landlock` (Linux), and
     `windows-sys` (Windows) move completely out of `archguard-engine`.

### Explicit non-goals for this ADR

- **Do not split `archguard-core`** (36 files / 13,064 LOC). Splitting core types
  creates trait-coherence friction across all 22 crates for minimal build gain.
- **Do not split `ui_flow`, `domain`, or `runtime_traces` yet** (~10.8k LOC combined).
  Re-evaluate only after measuring Stages 1 and 2.

## Phased execution plan (after `Cargo.lock` is released)

| Step | Scope | Touches `Cargo.lock`? | Verification gate |
|---|---|---|---|
| 0.1 | Move `go_calls::{execute, wait, Stop}` → `archguard-flow-common::process` | No | `cargo test -p archguard-flow-common -p archguard-engine` |
| 0.2 | Move `trace_sequences` → `archguard-core`, promote no-follow read helpers → `archguard-flow-common::repo_file`, replace `graphql_scan::line_starts` in `painless_calls` | No | `cargo test -p archguard-core -p archguard-flow-common -p archguard-engine` |
| 1.1 | Create `crates/archguard-services`, move 55 service/DDL/manifest/GraphQL files, re-export in `archguard-engine`, update `check_architecture.py` + `ARCHITECTURE.md` + `Cargo.lock` | Yes | `scripts/checks/gate.sh crate` + `archguard-cli` `goldens::` |
| 1.2 | Move pure service integration tests (`service_*.rs`, `sql_deep_chains.rs`, `graphql_contracts.rs`) into `crates/archguard-services/tests/all.rs` | No | `cargo test -p archguard-services -p archguard-engine` |
| 2.1 | Decouple `semantic_calls` / `performance` from `pipeline`, `cache`, and `review_sources` inside `archguard-engine` | No | `cargo test -p archguard-engine` |
| 2.2 | Create `crates/archguard-semantic`, move ~37 semantic/compiler/SCIP/sandbox files, drop `scip`/`protobuf`/`hcl-edit`/`landlock`/`windows-sys` from `archguard-engine`, update `check_architecture.py` + `ARCHITECTURE.md` + `Cargo.lock` | Yes | `scripts/checks/gate.sh full` + `archguard check .` + repeat ADR 0009 build timing measurements |

## Alternatives

- **Keep `archguard-engine` as one crate.** Rejected: at 89.6k LOC and 201 files,
  unrelated edits share one compilation unit and heavy dependencies (`sqlparser`,
  `scip`, `protobuf`, OS confinement) leak into every engine compile and test target.
- **Extract `archguard-semantic` before `archguard-services`.** Rejected:
  `services+tables` has only 1 incoming facade and 4 small helpers (23.2k LOC),
  making it a far lower-risk first cut than `semantic+compiler` (22 incoming engine
  references across `ui_flow`, `pipeline`, `cache`, and `review_sources`).
- **Introduce a new `archguard-io` crate for Stage 0 helpers.** Rejected:
  `archguard-flow-common` already serves as the L2 I/O and lexer substrate with
  `rustix`, `ignore`, and `toml`; adding another substrate crate is unnecessary.

## Consequences

- `archguard-engine` shrank from **89,584 LOC (201 `.rs` files)** to **47,503 LOC
  (101 `.rs` files)** across two reversible cuts, with **`archguard-services`** at
  26,087 LOC (62 `.rs` files) and **`archguard-semantic`** at 15,304 LOC (40 `.rs`
  files).
- `sqlparser`, `scip`, `protobuf`, `syn`, `quote`, `proc-macro2`, `hcl-edit` (from
  normal deps), `landlock`, `windows-sys` (from normal deps), and `archguard-terraform`
  are completely removed from `archguard-engine` and isolated to the crates that use
  them.
- Two additional workspace crates (`23 → 25`, `55 → 66` allowed edges) updated in
  `scripts/checks/check_architecture.py`, `ARCHITECTURE.md` §3.2/§4/§12, and
  `.archguard/archguard.toml`.

### Measured incremental build times (2026-12-02, dev profile, median of 3 runs)

| Target / edit | Before split (`archguard-engine`) | After split (target crate) | Change |
| --- | --- | --- | --- |
| `cargo build` after editing `services.rs` | 2.13 s | **0.95 s** (`archguard-services`) | **−55% (2.2× faster)** |
| `cargo test --no-run` after editing `services.rs` | 3.25 s | **1.14 s** (`archguard-services`) | **−65% (2.9× faster)** |
| `cargo build` after editing `semantic_calls.rs` | 2.05 s | **0.57 s** (`archguard-semantic`) | **−72% (3.6× faster)** |
| `cargo build` after editing `pipeline.rs` | 2.13 s | **1.70 s** (`archguard-engine`) | **−20%** |
| `cargo test --no-run` after editing `pipeline.rs` | 3.25 s | **2.62 s** (`archguard-engine`) | **−19%** |

## History

- **2026-12-02:** Proposed and accepted; Stages 0, 1, 1b, 2a, and 2b implemented and
  verified on `main` after confirming the stale `slint-size` lock entry had no active
  session.
