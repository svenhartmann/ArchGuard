# ADR 0035: Deep static analysis and declarative graph constraints

- **Status:** accepted
- **Date:** 2026-12-08

## Context

ArchGuard already extracts file- and module-level dependency graphs, compiler-backed call and
type-use graphs (`archguard-semantic`), Git churn and ownership evidence (`archguard-analysis`,
`archguard-engine`), static service and datastore topologies (`archguard-services`), declarative
fitness rules (`[[rules.custom]]` and built-in rule packs), and a module-level graph mirror in
LadybugDB (`archguard-store`, behind `--features db`).

Six recurring architectural questions remain outside the current analyses even though the
underlying static evidence is already available or directly extractable within the existing
workspace crates:

1. **Multi-layer graph queries.** The LadybugDB mirror currently stores only `module` nodes,
   `depends_on` edges, `finding` rows, and `snapshot` records. Architects cannot query
   type hierarchies, inter-method call chains, service dependencies, and SQL table accesses in
   one unified graph.
2. **Project-specific graph constraints.** Declarative fitness rules cover common architectural
   patterns (`forbid_dependency`, `metric`, `forbid_shared_table`, etc.), but teams with bespoke
   structural invariants across methods, types, services, and tables need read-only openCypher
   constraints that plug directly into `archguard check`, baselines, SARIF, and PR comments.
3. **Interprocedural loop nesting and static N+1 risks.** Runtime profiling ([ADR 0004](0004-runtime-probes.md))
   detects repeated database statements from traces, yet many repositories lack production traces
   in CI. Detecting lexical loop nesting across call chains and correlating loop-reachable SQL,
   HTTP, and gRPC calls provides deterministic, trace-free N+1 screening.
4. **Call-graph dead-code screening.** File-level orphan detection flags isolated files, but
   unused methods and types inside active files remain invisible. Static call-graph screening can
   surface unreferenced internal symbols while cleanly separating exported API surfaces and
   known runtime entry points.
5. **Correlated 5D hotspot archetypes.** Review prioritization combines cycles, coupling, impact,
   and commit count, while knowledge metrics track bus factor separately. Correlating complexity,
   size (LOC), churn, bus-factor-50, and Git activity span (`first_commit_ts`, `last_commit_ts`,
   `active_days`) distinguishes distinct risk archetypes (`bus_factor_risk`, `chronic_hotspot`,
   `unstable_module`) with configurable severity tiers.
6. **Service self-calls, shared-library attribution, and shared-type coupling.** When a service
   calls itself over HTTP or gRPC, existing cycle detection focuses on multi-service SCCs.
   Conversely, when multiple services invoke an internal client inside a shared library, naive
   attribution can misreport false self-calls or hide cross-service coupling via shared DTOs and
   proxies.

## Decision

Extend ArchGuard deterministically across the existing acyclic crate DAG (`archguard-core`,
`archguard-store`, `archguard-semantic`, `archguard-analysis`, `archguard-services`,
`archguard-engine`, `archguard-cli`, `archguard-mcp`, `archguard-report`, `archguard-desktop`,
and `archguard-desktop-ui`) without adding new workspace crates and without changing default
configuration serialization or existing golden outputs.

### 1. Multi-layer graph mirror in LadybugDB (`db sync --rich`)

- Keep plain `archguard db sync` and its existing tables (`module`, `depends_on`, `finding`,
  `involves`, `snapshot`) unchanged and fast by default.
- Add opt-in rich synchronization via `archguard db sync --rich` or `[store] rich_sync = true`,
  populating additional node tables (`file`, `type`, `method`, `service`, `db_table`) and edge
  tables (`declares_type`, `declares_method`, `extends`, `implements`, `calls`, `calls_service`,
  `accesses_table`) with Git, complexity, and loop-depth properties.
- Rich sync runs idempotently and preserves `snapshot` history rows across runs.

### 2. Declarative openCypher constraints (`[[rules.cypher]]`)

- Introduce `[[rules.cypher]]` entries (`id`, `severity`, `message`, `query`, `rich_graph`,
  `on_unmeasured`) under `[rules]`.
- **Strict validation in every build:** `load_config` validates unique rule IDs (across
  `[[rules.custom]]`, active packs, and `[[rules.cypher]]`), non-empty queries, and the
  structural read-only allowlist via `archguard_store::sanitize_query` in both slim and
  `--features db` builds. Any mutation, administration, multi-statement, or unsupported query
  fails configuration loading with `ArchguardError::Config` (CLI exit code `3`).
- **Execution with `--features db`:** Synchronizes the mirror (using rich sync when any rule sets
  `rich_graph = true`), executes each sanitized query under the store's row limit and timeout,
  and emits one deterministic `FindingKind::FitnessRule` per returned row with a stable
  fingerprint `fitness:<rule_id>:<sha256>` that integrates with baseline ratchets, SARIF, PR
  comments, and MCP.
- **Honest slim-build contract (without `--features db`):** Cypher constraints are never silently
  skipped. Following the `on_unmeasured` contract:
  - `on_unmeasured = "report"` (default) emits a non-suppressible `Info` finding
    `fitness-unmeasured:<rule_id>` (exit code `0`).
  - `on_unmeasured = "fail"` emits an `Error` finding `fitness-unmeasured:<rule_id>` (exit code `1`).

### 3. Interprocedural loop depth and static N+1 candidates

- Extend `SemanticDetails` with optional, default-omitted `method_loops` (`MethodLoopDepth`) and
  `call_loops` (`CallLoopSite`).
- Extract lexical loop nesting depth in the six primary call analyzers (Java, C#, TypeScript/JS,
  Python, Go, Rust), ignoring loop keywords inside string literals and comments. Other languages
  remain explicitly `unmeasured` rather than reporting synthetic zeros.
- Compute `transitive_loop_depth` over the static call graph with SCC-safe traversal in
  `O(V + E)`, marking recursive loop cycles (`in_recursive_loop_cycle`) and retaining the deepest
  `file:line` call chain.
- Correlate loop-reachable methods (`transitive_loop_depth >= 1`) against static SQL table
  accesses and HTTP/gRPC service calls from `archguard-services` to produce `LoopDepthReport`
  with static `NPlusOneCandidate` records (`sql`, `http`, `grpc`).

### 4. Call-graph dead-code screening (`DeadCodeReport`)

- Screen methods and types with zero incoming static project `CALLS`, `SemanticTypeUse`, or
  `supertypes` references.
- Exclude known static entry points: configured `review.entry_points`, `main`/constructors/tests,
  methods implementing or overriding a known supertype/interface, HTTP/UI-flow route handlers,
  and domain event handlers.
- Separate `internal_unreferenced` from `exported_unreferenced`, report per-language status
  (`ready`/`partial`/`unmeasured`) and `unresolved_calls`, and include explicit caveats that
  reflection, dependency injection, and dynamic dispatch cannot be disproved statically.

### 5. Correlated 5D hotspot archetypes (`HotspotProfilesReport`)

- Extend `SourceEvidence` with optional, default-omitted Git activity span fields
  (`first_commit_ts`, `last_commit_ts`, `active_days`), collected in a single Git log pass.
- Add optional `[review.hotspot_thresholds]` (`critical`, `high`, `medium`, `low`,
  `min_complexity`, `min_lines`, `min_churn`, `min_active_days`, `max_bus_factor`) validated for
  finite non-negative values and monotonic tier ordering (`critical >= high >= medium >= low`).
- Deterministically classify modules into `bus_factor_risk`, `chronic_hotspot`, and
  `unstable_module` with `critical`/`high`/`medium`/`low` severities. Missing dimensions (such as
  unavailable Git history or unmeasured compiler complexity) remain `None` and are reported as
  `unmeasured_dimensions` rather than substituted with `0`.

### 6. Service self-calls, shared-library attribution, and shared-type coupling

- Add `ServiceSelfCall` (`service`, `kind`, `evidence`) to `ServiceTopology.self_calls` (omitted
  when empty) for explicit HTTP/gRPC calls where `from == to`, without altering existing
  multi-service cycle reports.
- Add `[services]` configuration (`shared_libraries` globs and `module_mappings` glob-to-service
  maps) validated at config load time. Outgoing service calls originating in configured shared
  libraries are attributed to their consuming services so shared clients do not trigger false
  self-calls.
- Add `FitnessRuleKind::ForbidServiceSelfCall` (`forbid_service_self_call`, supporting `scope`
  and `unless`) and `ServiceCouplingReport` tracking pairwise call counts, cross-service shared
  public types (`SharedTypeRef` with `file:line`), and per-service coupling metrics.

### 7. Honest evidence and backward compatibility

- Every new field on `Config`, `ReviewConfig`, `RulesConfig`, `StoreConfig`, `SourceEvidence`,
  `SemanticDetails`, and `ServiceTopology` uses `#[serde(default, skip_serializing_if = ...)]` so
  existing configurations and golden outputs stay byte-identical when the new features are unused.
- Every surface (CLI, MCP `compact` ≤ 10 KiB and paginated full tools, offline CSP-strict HTML
  report with zero `innerHTML`, and desktop UI with DE/EN translations) consumes the canonical
  `archguard-core` report schemas directly.

## Alternatives

- **Validate `[[rules.cypher]]` only when `--features db` is compiled.** Rejected: teams running
  the slim binary in local hooks or lightweight CI jobs would miss syntax errors or disallowed
  write statements until a full DB build runs. Because `archguard_store::sanitize_query` has no
  native DB dependency, running it in all builds guarantees identical validation everywhere.
- **Emit synthetic `0` values for unmeasured loop depths or missing Git/compiler dimensions.**
  Rejected: ArchGuard's evidence model treats missing measurements as unknown (`None` /
  `unmeasured`), never zero, so users can distinguish clean code from uninstrumented languages
  or shallow Git clones.
- **Create a separate workspace crate for deep analysis.** Rejected: all six capabilities map
  directly to existing layer responsibilities (`archguard-core`, `archguard-store`,
  `archguard-semantic`, `archguard-analysis`, `archguard-services`, `archguard-engine`). Keeping
  them inside existing crates preserves the crate DAG and avoids unnecessary build-graph overhead.
- **Enable rich graph sync by default in `archguard db sync`.** Rejected: rich sync requires
  semantic call/type extraction and service topology scans, which would slow down projects that
  only want fast module-level graph synchronization.

## Consequences

- Default `Config`, `SemanticDetails`, `SourceEvidence`, and `ServiceTopology` JSON/TOML outputs
  remain byte-identical, preserving all existing golden files and snapshots.
- Config-time validation catches malformed `[[rules.cypher]]`, `[review.hotspot_thresholds]`,
  `[services]`, and `forbid_service_self_call` rules uniformly with exit code `3` across slim and
  DB builds.
- Static N+1, dead-code, and service self-call results remain screening signals backed by
  explicit `file:line` evidence and coverage caveats, complementing rather than replacing runtime
  telemetry ([ADR 0004](0004-runtime-probes.md)).

## History

- **2026-12-08:** Accepted as the architectural baseline for deep static analysis and declarative
  openCypher graph constraints.
