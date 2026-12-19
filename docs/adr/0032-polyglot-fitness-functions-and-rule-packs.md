# ADR 0032: Polyglot fitness functions (custom rules) and built-in rule packs

- **Status:** proposed
- **Date:** 2026-12-08

## Context

ArchGuard already enforces several fixed structural policies in `archguard check`:
cycle denial (`[rules] deny_cycles`, `max_scc_size`), declared layer stacks
(`[[layers]]`), file-glob prohibitions (`[[dependency_rules]]`), CODEOWNERS pair
prohibitions (`[[ownership_rules]]`), target component models
(`[architecture.model]`), license policies (`[licenses]`, [ADR 0016](0016-sbom-and-licence-policy.md)),
UI/domain conventions (`[views] conventions`, [ADR 0021](0021-ui-flow-and-permission-simulator.md)
and [ADR 0022](0022-domain-view.md)), and Elasticsearch definition quality
(`[search_quality]`, [ADR 0023](0023-elasticsearch-artifacts.md)).

Four gaps prevent teams from expressing their architecture fitness functions
uniformly across polyglot repositories:

1. **Fragmented, narrow rule vocabulary.** `[[dependency_rules]]` can only forbid
   file-path globs; it cannot express allow-lists (`allow_only_dependencies`),
   exceptions (`unless`), cross-domain selectors (`layer:`, `owner:`, `service:`),
   per-scope class/file metric thresholds (`max_lcom4`, `max_cbo`, `max_wmc`,
   `max_fan_in`, `max_fan_out`, `max_file_lines`), modular-monolith barrel/facade
   boundaries (`only_depend_on_public_api`), or service/datastore invariants
   (shared tables, SQL in controllers, synchronous calls inside event handlers,
   mandatory CODEOWNERS coverage).
2. **No reusable architecture presets.** Every new repository must author layer
   and dependency rules from scratch for well-known architectural styles (Clean
   Architecture, Hexagonal Architecture, Modular Monolith, Microservice Autonomy,
   DDD Bounded Contexts) — even though the structural constraints are standard
   and only directory conventions vary per project.
3. **No uniform governance lifecycle.** Custom rules need the same ratchet
   workflow as cycles and conventions: deterministic finding fingerprints in
   `.archguard/baseline.json`, SARIF code-scanning output, PR-comment diffs, and
   explicit risk acceptance in `.archguard/reviews.json` backed by an ADR link.
4. **External tools are single-language or heavy.** ArchUnit (JVM), NetArchTest
   (.NET), dependency-cruiser (JS/TS), and import-linter (Python) each cover one
   ecosystem and require language-specific test runners, while Cypher/graph-DB
   fitness tools add runtime database or CMake/native build requirements.

## Decision

Introduce **declarative polyglot fitness functions (`[[rules.custom]]`)** and
**built-in, versioned rule packs (`[rules] packs = [...]`)** directly in
`archguard.toml`, evaluated in-memory over ArchGuard's existing polyglot graphs,
metrics, ownership, service topology, and data-contract models.

### 1. Declarative, deterministic, bounded, byte-identical when absent

- **No scripting language, no external graph DB, no CMake/runtime dependency.**
  Rules are declarative TOML tables compiled to `globset::GlobSet` automata and
  typed predicates — never a Turing-complete DSL, regex backtracking engine, or
  external query runtime. This eliminates scripting DoS/ReDoS risks and keeps
  evaluation strictly bounded.
- **Linear complexity $O(V + E)$ per run.** Node attributes (path, assigned
  layer, CODEOWNERS tokens, owning service, module root) are indexed once per
  run; compiled `GlobSet`s classify nodes in a single pass rather than scanning
  the graph or source files per match.
- **Deterministic output.** Every finding carries a stable ID derived from the
  rule ID and length-prefixed SHA-256 over its canonical subject keys, sorted by
  `(severity, id)`. Ordering of files, edges, or rules in `archguard.toml` never
  changes finding identity.
- **Lazy domain evaluation & byte-identical default.** When neither
  `[rules] packs` nor `[[rules.custom]]` is configured, no fitness evaluation
  runs, no extra scanners (services, ownership, semantic compiler helpers) are
  invoked, empty config/baseline fields are omitted from serialization, and all
  CLI, MCP, SARIF, PR-comment, and golden outputs remain byte-identical.
- **Full backward compatibility.** Existing `[[dependency_rules]]`,
  `[[ownership_rules]]`, `[[layers]]`, and `[architecture.model]` keep their
  exact behavior and schemas.

### 2. TOML schema and selectors

All new fields live under the existing `[rules]` section (`RulesConfig` in
`archguard-core`), omitted when empty via `skip_serializing_if`:

```toml
[rules]
packs = ["clean-architecture@1", "modular-monolith"]

[rules.pack_mapping]
domain = ["src/core/domain/**"]
adapters = ["src/infra/**"]
modules = ["src/modules/*"]

[rules.pack_mapping.modular-monolith]
public_api = ["index.ts", "api/**"]

[rules.pack_overrides]
disabled = ["clean-architecture/domain-cohesion"]
warn = ["modular-monolith/public-api-only"]
error = ["clean-architecture/ui-no-adapters"]

[[rules.custom]]
id = "domain-no-infra"
kind = "forbid_dependency"
from = ["layer:domain"]
to = ["layer:infra", "service:payments"]
unless = ["domain/legacy/** -> **"]
severity = "error"
message = "Domain must not depend on infrastructure or external services."

[[rules.custom]]
id = "domain-cohesion"
kind = "metric"
scope = "domain/**"
max_lcom4 = 2
max_cbo = 12
max_file_lines = 400
on_unmeasured = "report"
severity = "warn"
```

- **Ergonomic `StringOrList`:** `from`, `to`, `scope`, `unless`, `modules`,
  `public_api`, `must_match`, and `must_not_match` accept either a single TOML
  string (`scope = "domain/**"`) or a string array (`scope = ["domain/**", "core/**"]`).
- **Severity:** `severity = "error" | "warn"` (default `"error"`; `"warning"` is
  accepted as an alias for `"warn"` and maps to `Severity::Warning`). `Severity::Error`
  fails `archguard check` (exit 1); `Severity::Warning` reports without failing.
- **Unified selectors:**
  - Bare glob or `path:<glob>` — matches normalized source-root-relative node
    paths (always evaluated on original file edges, never a collapsed module
    view, matching `check_dependency_rules`).
  - `layer:<name>` — matches nodes assigned to declared or derived layer `<name>`
    using `archguard_analysis::layer_assignment`.
  - `owner:<@token>` — matches files owned by exact CODEOWNERS token `<@token>`
    (e.g. `owner:@org/billing`).
  - `service:<glob>` — matches files belonging to a service (by deepest
    `Service.build_context` or `ServiceProject.path`) or services directly in
    service-level rules.
  - `table:<glob>` — matches normalized table names in datastore rules.
  - `slot:<name>` — reserved for built-in pack templates, resolved through
    `[rules.pack_mapping]` before evaluation.
  - Any unknown `<prefix>:` is a configuration error (exit 3), never silently
    treated as a path glob.
- **Unambiguous `unless` exceptions:**
  - On edge rules (`forbid_dependency`, `allow_only_dependencies`,
    `only_depend_on_public_api`, `forbid_sync_call_from_event_handler`): each
    entry uses `"<from-selector> -> <to-selector>"` (e.g. `"** -> shared/types/**"`,
    `"domain/legacy/** -> **"`). Bare selectors without `->` are rejected at
    config validation time to prevent source-vs-target ambiguity.
  - On subject rules (`metric`, `require_owner`, `forbid_direct_table_access`,
    `naming_convention`): each entry is a selector exempting matching subjects.
  - On `forbid_shared_table`: `table:<glob>` or `"<service-glob> -> table:<glob>"`,
    plus `unless_contracted = true` for ODCS integration.

### 3. Supported rule kinds across ArchGuard domains

Nine rule kinds cover all four architectural domains:

| Domain | `kind` | Core parameters | Data source |
| --- | --- | --- | --- |
| Dependency | `forbid_dependency` | `from`, `to`, `unless?`, `on_unmeasured?` | File `Graph`, layers, CODEOWNERS, services |
| Dependency | `allow_only_dependencies` | `from`, `to` (may be `[]`), `unless?`, `on_unmeasured?` | File `Graph` (same-`from` internal edges allowed) |
| Metrics | `metric` | `scope`, `unless?`, `level?`, `max_lcom4?`, `max_cbo?`, `max_wmc?`, `max_fan_in?`, `max_fan_out?`, `max_file_lines?`, `on_unmeasured?` | `FileScans`/line count, `Report.metrics`, lazy `archguard_semantic::code_metrics` |
| Service / Data | `forbid_shared_table` | `scope?`, `unless?`, `unless_contracted?`, `access_mode?` (`any`\|`write`) | `ServiceTopology.datastores.shared` + ADR 0027 ODCS contracts |
| Service / Data | `forbid_direct_table_access` | `scope`, `unless?`, `access_mode?` (`any`\|`write`) | `ServiceTopology.datastores.accesses` & `tables` (ADR 0012) |
| Service / Data | `forbid_sync_call_from_event_handler` | `scope?`, `unless?` | `ServiceTopology.routes` (`method == "EVENT"` with non-`EVENT` steps) |
| Ownership | `require_owner` | `scope?`, `unless?`, `on_unmeasured?` | `analyze_ownership` (CODEOWNERS) |
| Encapsulation | `only_depend_on_public_api` | `modules`, `public_api?`, `unless?` | File `Graph` (deepest module root + relative barrel/facade globs) |
| Naming | `naming_convention` | `scope`, `must_match?`, `must_not_match?`, `unless?` | File `Graph` node paths |

Key behavioral details:

- **`allow_only_dependencies`:** `to = []` is valid and expresses a pure core
  (files in `from` may depend on other files in `from`, never outside `from`).
  Omitting `to` entirely is a configuration error.
- **`metric` granularity:** `max_file_lines` is evaluated per file; `max_fan_in`
  and `max_fan_out` default to `level = "module"` (`Report.metrics`, matching
  `[modules].depth`) and can be set to `level = "file"`; `max_lcom4`,
  `max_cbo`, and `max_wmc` are evaluated per class from
  `archguard_semantic::code_metrics`.
- **`forbid_shared_table` with `unless_contracted = true`:** Integrates with
  [ADR 0027](0027-data-contracts-and-semantic-models.md) (ODCS). A shared table
  is exempted only when an `active` ODCS `DataContract` matches `(schema, table)`
  (using ADR 0012's schema-matching rule) and, under `access_mode = "write"`, no
  undeclared writer exists outside the contract's owning service or producer
  roles. When no ODCS contracts exist, `unless_contracted = true` exempts nothing
  (never silently clears shared tables).
- **`only_depend_on_public_api` defaults:** When `public_api` is omitted,
  polyglot defaults apply: `["index.*", "mod.rs", "lib.rs", "__init__.py", "api/**", "public/**"]`.
  Any edge `from -> to` where `to` lies in module $M$, `from` does not lie in $M$,
  and `to`'s path relative to $M$ does not match `public_api` yields a finding
  with the exact import/call evidence.

### 4. Honest `unmeasured` evidence policy

ArchGuard never fabricates zeroes or silently treats unmeasured code as passing.
Rules that depend on external evidence — semantic class metrics (`max_lcom4`,
`max_cbo`, `max_wmc` requiring compiler helpers or ready analyzers) and
CODEOWNERS (`require_owner`, `owner:` selectors) — share `on_unmeasured`:

- **`on_unmeasured = "report"` (default):** When any file in `scope` cannot be
  measured (missing compiler, analyzer `status != "ready"`, `CountMetric.value`
  is `None`, or `OwnershipStatus::Unavailable`), emit an explicit `Severity::Info`
  finding with ID `fitness-unmeasured:<rule-id>:<subject>` naming the affected
  language/source, file count, sample files, and remediation hint. CI stays
  green while making the coverage gap visible across text, JSON, SARIF, MCP,
  and Desktop.
- **`on_unmeasured = "fail"`:** Emits the same `fitness-unmeasured:<rule-id>:<subject>`
  finding with `Severity::Error`, failing `archguard check` (exit 1).
- **Non-suppressible:** `fitness-unmeasured:*` findings are excluded from
  `baseline write` and cannot be suppressed by `.archguard/baseline.json` or
  `accept-risk` notes (mirroring `view-conventions:` unreadable views in
  `check_gate.rs`).
- **Empty scope diagnostic:** If a rule's `scope` / `from` / `modules` matches
  zero nodes in the repository (e.g., due to a glob typo or unmapped pack slot),
  emit a `Severity::Info` diagnostic (`fitness-empty-scope:<rule-id>`) so silent
  no-op rules are surfaced clearly.

### 5. Built-in, versioned rule packs and CLI inspection

Five built-in packs ship embedded in the binary (versioned `@1`; zero network
access; unpinned `"clean-architecture"` resolves to `"clean-architecture@1"`):

1. **`clean-architecture@1`** — slots `domain`, `application`, `adapters`, `ui`.
   Enforces domain isolation (`allow_only_dependencies` to `[]`), application
   independence from adapters/UI, UI→adapter warning, no direct SQL in UI, and
   domain LCOM4 cohesion (`warn`, `on_unmeasured = "report"`).
2. **`hexagonal@1`** — slots `core`, `ports`, `inbound_adapters`,
   `outbound_adapters`. Enforces core/ports independence from adapters,
   separation of driving vs. driven adapters, and no direct SQL in driving
   adapters.
3. **`modular-monolith@1`** — slots `modules`, `public_api`, `shared`. Enforces
   barrel/facade encapsulation (`only_depend_on_public_api`), no back-edges from
   shared kernel to modules, and CODEOWNERS coverage per module (`warn`).
4. **`microservice-autonomy@1`** — slots `services`, `controllers`. Enforces
   `forbid_shared_table` (`unless_contracted = true`),
   `forbid_sync_call_from_event_handler`, no direct SQL in controllers (`warn`),
   and CODEOWNERS coverage (`warn`).
5. **`ddd-boundaries@1`** — slots `contexts`, `public_api`, `domain_model`,
   `shared_kernel`, `infrastructure`. Enforces bounded-context public APIs,
   infrastructure-free domain models, pure shared kernel, and domain LCOM4/WMC
   limits (`warn`).

Customization and inspection:

- **Slot mappings (`[rules.pack_mapping]`):** Global slot overrides apply to
  every pack declaring that slot; pack-scoped sub-tables
  (`[rules.pack_mapping.<pack>]`) take precedence over global mappings. Unknown
  slot names or unknown pack names fail config validation (exit 3).
- **Per-rule overrides (`[rules.pack_overrides]`):** `disabled = [...]`,
  `warn = [...]`, `error = [...]` accept canonical pack rule IDs
  (`<pack>/<rule-slug>`). Listing the same rule in conflicting buckets or naming
  an unknown rule ID fails validation (exit 3).
- **Uniform IR:** Packs expand deterministically into the exact same `CustomRule`
  representation before evaluation, so custom rules and pack rules share one
  evaluator, one finding format, one baseline, and one SARIF/MCP/Desktop path.
- **CLI discovery commands:**
  - `archguard rules list [--format text|json]` — lists built-in packs (name,
    version, rule count, slots) and, when run in a project, active pack/custom
    rules with effective severities.
  - `archguard rules explain <pack|rule> [--format text|json]` — prints full
    rationale, rule definitions, default vs. effective slot mappings, and
    example `archguard.toml` snippets.

### 6. Integration across ArchGuard surfaces

- **Finding vocabulary (`archguard-core`):** Add `FindingKind::FitnessRule`
  (serialized as `"fitness_rule"`). Finding IDs follow
  `fitness:<rule_id>:<sha256>` (length-prefixed SHA-256 over rule ID, kind, and
  canonical subject keys), with `fitness-unmeasured:<rule_id>:<subject>` and
  `fitness-empty-scope:<rule_id>` for coverage diagnostics.
- **`archguard check`:** Evaluates fitness rules in `check_gate_findings_in`
  (extended to receive `&Graph`) using the original file graph. Any unaccepted
  `Severity::Error` fitness finding sets `Status::Fail` (exit 1).
- **Baseline (`.archguard/baseline.json`):** Extend `Baseline` (keeping
  `schema_version = 1`) with
  `#[serde(default, skip_serializing_if = "BTreeSet::is_empty")] pub fitness_rules: BTreeSet<String>`.
  `archguard baseline write` records active `fitness:*` IDs (excluding
  `fitness-unmeasured:*` and `fitness-empty-scope:*`). `archguard check --baseline`
  suppresses baselined fitness findings and emits a `Severity::Info` note for
  each baselined violation that has been fixed. `archguard baseline diff`
  includes added/removed fitness fingerprints when present.
- **Review decision register (`accept-risk` with mandatory ADR):** Decisions in
  `.archguard/reviews.json` targeting `fitness:*` are loaded whenever fitness
  rules or packs are active. Unlike general findings where
  `adr_required_on_accept_risk` is opt-in, an `accept-risk` decision for a
  fitness rule **always requires a non-empty `adr_link`** — enforced both when
  recording decisions (`review_register::check_adr_gate`) and when evaluating
  gate suppression (`check_gate::accepted_by_note`), so a hand-edited register
  without an ADR link cannot silence a fitness gate. Expired `expires_on` dates
  automatically re-arm the gate.
- **SARIF 2.1.0 (`archguard check --format sarif`):** Maps
  `FindingKind::FitnessRule` to `ruleId = "archguard/fitness/<rule_id>"` with
  driver rule descriptions, physical locations from `finding.evidence` resolved
  through `source_paths`, logical locations from `finding.nodes`, and SARIF
  `suppressions` (`kind: "external"`) for ADR-backed `accept-risk` notes.
- **PR comment (`archguard review --format pr-comment` & MCP `pr_comment`):**
  Appends a deterministic `### Fitness-Functions` section listing new and
  resolved custom/pack rule violations plus accepted risks with ADR links
  (omitted completely when no fitness rules are configured).
- **MCP (`archguard-mcp`):** `check` surfaces `fitness_rule` counts, findings,
  baseline/note annotations, and `unmeasured` diagnostics within the 4-KiB
  budget. `config_view` includes `packs`, resolved `pack_mapping`,
  `pack_overrides`, and `custom` rule summaries (omitted when empty).
- **Desktop (`archguard-desktop` & `archguard-desktop-ui`):**
  - **Config Editor (`settings_view`):** Registers `rules.packs`,
    `rules.pack_mapping`, `rules.pack_overrides`, and `rules.custom` in
    `config_editor/catalogue.rs` (keeping the `deny_unknown_fields` completeness
    test green), with pack toggles, slot mapping editor, custom-rule table
    editor, and live `preview::run` check impact.
  - **Findings List (`review_findings`):** Displays `fitness_rule` findings with
    pack/rule badge, click-to-source evidence, and `accept-risk` workflow
    requiring an ADR link.

### 7. Strict validation at config load (exit code 3)

`archguard_engine::config::validate_config` rejects every malformed rule or pack
configuration before extraction begins, returning `ArchguardError::Config` (CLI
exit code `3`, never silent ignoring):

- Unknown pack name or unsupported `@<version>` tag.
- Unknown slot name in `pack_mapping` or unknown/conflicting rule ID in
  `pack_overrides`.
- Empty, duplicate, or invalid `id` (must match `[a-z0-9][a-z0-9_-]*`, no `:`,
  no control characters; must not collide with an active pack rule ID).
- Missing required fields or disallowed fields for a rule's `kind` (e.g.,
  `metric` without any threshold, `max_lcom4 = 0`, `forbid_dependency` with
  empty `from` or `to`, `only_depend_on_public_api` with empty `modules`).
- Invalid `globset::Glob` syntax, unknown `<prefix>:` selector, or missing `->`
  in an edge rule's `unless`.
- Safety ceilings against accidental/malicious config bloat: at most 500 custom
  rules, 100 patterns per selector list, and 1 024 bytes per pattern.

### 8. Crate placement

No new workspace crate and no new Cargo dependencies are introduced;
`scripts/checks/check_architecture.py` remains unchanged:

- **`archguard-core` (L0):** Config types (`CustomRule`, `FitnessRuleKind`,
  `FitnessSeverity`, `OnUnmeasured`, `PackMappingConfig`, `PackOverridesConfig`,
  `StringOrList`), `FindingKind::FitnessRule`, and static built-in pack
  catalogue definitions.
- **`archguard-analysis` (L1):** Pure graph/encapsulation/naming evaluators
  (`fitness_deps.rs`, `fitness_encapsulation.rs`) and `Baseline.fitness_rules`.
- **`archguard-engine` (L2):** Pack expansion (`fitness_packs.rs`), metric
  evaluator (`fitness_metrics.rs`), service/datastore/ownership evaluators
  (`fitness_services.rs`, `fitness_ownership.rs`), orchestrator (`fitness.rs`),
  config validation (`config.rs`), gate/note wiring (`check_gate.rs`,
  `review_register.rs`, `review_session.rs`).
- **`archguard-report` (L1):** Text rendering (`text.rs`) and optional
  PR-comment section (`pr_comment.rs`).
- **`archguard-cli`, `archguard-mcp`, `archguard-desktop`, `archguard-desktop-ui` (L3):**
  `archguard rules list|explain`, `check`/`baseline`/`sarif`, MCP `check`/
  `config_view`, and Desktop settings/findings views.

If future phases add external community pack loading (signed local/git pack
files) or grow the fitness subsystem beyond ~2 500 LOC, it can be extracted into
a dedicated Layer 2 crate `archguard-fitness` following [ADR 0025](0025-search-crate.md)
and [ADR 0026](0026-engine-domain-crates.md).

## Alternatives

- **Embedded scripting language (Lua, Rhai, Starlark, WASM) or Cypher/SQLite
  graph queries.** Rejected: violates zero-CMake/no-DB-required simplicity,
  introduces non-termination / CPU-DoS attack surfaces on untrusted repositories,
  complicates deterministic fingerprinting, and prevents static config validation
  with helpful Desktop editor forms.
- **Extend `[[dependency_rules]]` in place instead of adding `[[rules.custom]]`.**
  Rejected: `[[dependency_rules]]` is a flat top-level table array specific to
  file-pair prohibitions; overloading it with metric thresholds, datastore rules,
  and barrel encapsulation would break clarity and risk regressions in existing
  configs. Keeping `[[dependency_rules]]` intact alongside `[[rules.custom]]`
  preserves 100 % backward compatibility.
- **Auto-download community rule packs from a remote registry or Git URL.**
  Rejected: conflicts with ArchGuard's offline-first, deterministic, zero-network
  analysis principle and introduces supply-chain trust boundaries. Built-in
  versioned packs (`@1`) cover the standard architectural styles safely offline;
  file-based shared org packs (`include = [...]`) can be considered separately
  with explicit symlink/root confinement rules.
- **Default `on_unmeasured = "fail"` for semantic metric rules.** Rejected: in
  polyglot repos or lightweight CI containers where `javac`, `.NET`, or `tsc` is
  absent, failing by default would make built-in packs unusable out of the box.
  Defaulting to `"report"` guarantees honesty (never silent pass, explicit gap)
  while letting strict CI pipelines opt into `on_unmeasured = "fail"`.
- **Allow `accept-risk` without an ADR link for fitness rules when
  `[review] adr_required_on_accept_risk` is false.** Rejected: fitness functions
  encode explicit architectural invariants; waiving one without an architectural
  decision record erodes governance. Requiring `adr_link` specifically for
  `fitness:*` waivers aligns with ADR-driven architecture without breaking
  existing review workflows for cycles or legacy findings.

## Consequences

- Teams can express cross-language dependency, metric, datastore, event,
  ownership, encapsulation, and naming invariants in one version-controlled
  `archguard.toml` and adopt standard architectural styles in one line
  (`packs = ["clean-architecture"]`).
- Repositories that do not configure `packs` or `custom` incur zero runtime
  cost and observe byte-identical CLI, MCP, baseline, SARIF, PR-comment, and
  golden outputs.
- Enabling a pack whose semantic metric rule (`max_lcom4`, `max_wmc`) runs in an
  environment without compiler helpers invokes lazy semantic analysis once and
  honestly reports unmeasured files as `Info` rather than blocking CI or faking
  zero violations.
- Every new field added to `RulesConfig` must be tracked in
  `crates/archguard-desktop/src/config_editor/catalogue.rs` so the Desktop
  config editor completeness test stays green.
- `forbid_shared_table` with `unless_contracted = true` composes cleanly with
  [ADR 0027](0027-data-contracts-and-semantic-models.md): before ODCS extraction
  is active on a repository, shared tables are not exempted; once ODCS contracts
  are present, contracted tables are recognized automatically.

## Open points

- Whether a follow-up phase should support repository-local shared rule files
  (e.g. `[rules] extends = [".archguard/org-rules.toml"]`, strictly confined to
  project root without symlinks) for multi-repo organizations.
- Whether `archguard init` should suggest matching rule packs automatically when
  directory structure clearly matches Clean/Hexagonal/Modular-Monolith layouts
  (as commented-out proposals, never active by default).
- Whether `archguard rules explain` should also be exposed as a dedicated MCP
  tool (`rules_explain`) beyond `config_view` once agents actively author rules.

## History

- **2026-12-08:** Proposed as ADR 0032 covering declarative polyglot fitness
  functions (`[[rules.custom]]`) and five built-in versioned rule packs.
