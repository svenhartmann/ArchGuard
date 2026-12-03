# ArchGuard

[Deutsch](README_DE.md)

**Architecture analysis for code, services, and agents — local, deterministic, open source.**

ArchGuard analyzes software dependencies, service topologies, UI flows, and domain models straight from source code and project configuration. It ships as a **native Rust desktop app**, a **CLI for CI gates**, and a **local MCP server for coding agents** — with zero config to start, 100% local, and no telemetry.

Available under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE) (commercial use permitted).

![ArchGuard World View showing package dependencies and cycles in Apache Commons Collections](site/assets/world.png)

## Install (Desktop App + CLI)

One command installs **both** the CLI (`archguard`) and the native desktop app (`ArchGuard.app` on macOS, AppImage on Linux, `archguard-desktop.exe` on Windows), verified against release `SHA256SUMS`:

**macOS / Linux / Git Bash:**
```sh
curl -fsSL https://raw.githubusercontent.com/svenhartmann/ArchGuard/main/scripts/install/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/svenhartmann/ArchGuard/main/scripts/install/install.ps1 | iex
```

Update anytime with `archguard update`. Set `ARCHGUARD_DESKTOP=0` to skip the desktop app, `ARCHGUARD_VERSION` to pin a version, or `ARCHGUARD_INSTALL_DIR` to change the target.

**Build from source (Rust toolchain):**
```sh
cargo install --path crates/archguard-cli --locked
cargo run --release -p archguard-desktop -- /path/to/project
```

*(Add `--features db` for optional LadybugDB graph queries; requires CMake and a C++ toolchain. On Linux, `archguard-desktop` needs `libfontconfig1-dev`. See [RELEASES.md](RELEASES.md).)*

## Quickstart

```sh
# Open any repository in the desktop app (zero config)
open ~/Applications/ArchGuard.app       # macOS (then File → Open project…)
archguard-desktop /path/to/project      # Linux / Windows

# Check architecture rules or draw diagrams in the terminal
archguard check .
archguard diagram .
archguard init .                        # optional: generate .archguard/archguard.toml
```

## What ArchGuard covers

- **Code & module graphs:** Package/file dependency graphs, cycle groups (SCCs), layer rules, coupling/complexity metrics, Git hotspots, co-change, CODEOWNERS, and built-in duplicate detection (`archguard duplicates . --scan`).
- **Visual workspace & simulation:** Isometric World View, tree graphs, dependency structure matrix, class heatmaps, and read-only **virtual refactoring simulations** (test cuts/moves/merges before editing code; [ADR 0011](docs/adr/0011-desktop-simulation.md)).
- **Services, infrastructure & datastores:** Static topology across Docker Compose, Kubernetes, opt-in Helm/Kustomize rendering (`ARCHGUARD_RENDER_MANIFESTS=1`), and Terraform ([ADR 0015](docs/adr/0015-terraform-deployment-evidence.md)); shared server vs. shared database vs. shared table detection from ORM/SQL ([ADR 0012](docs/adr/0012-datastore-tables.md)); Elasticsearch/OpenSearch index & analyzer diagrams ([ADR 0023](docs/adr/0023-elasticsearch-artifacts.md)); multi-repo project sets ([ADR 0024](docs/adr/0024-project-sets.md)).
- **UI flows, permissions & domain models:** Frontend screens, navigation, role/permission matrices, frontend/backend access mismatches, entities, state machines, and cross-service event chains ([ADR 0021](docs/adr/0021-ui-flow-and-permission-simulator.md), [ADR 0022](docs/adr/0022-domain-view.md)).
- **Living documentation:** Auto-updated arc42 chapters preserving hand-written prose; export to Markdown, AsciiDoc, Word (`.docx`), Structurizr/C4 DSL ([ADR 0013](docs/adr/0013-structurizr-and-asciidoc-export.md)), and terminal ASCII/Unicode diagrams ([ADR 0006](docs/adr/0006-arc42-diagram-catalogue.md)).
- **Contracts, runtime & supply chain:** OpenAPI & GraphQL breaking-change checks ([ADR 0014](docs/adr/0014-graphql-contracts.md)), OpenTelemetry trace & runtime imports ([ADR 0004](docs/adr/0004-runtime-probes.md)), coverage/quality imports, offline CycloneDX 1.6 SBOMs, and SPDX licence gates ([ADR 0016](docs/adr/0016-sbom-and-licence-policy.md)).

![ArchGuard Service Map showing inferred event cycle in Microsoft eShop](site/assets/eshop-world.png)

## Supported languages (12)

Import graphs work out of the box across all 12 language groups. Optional compilers unlock deeper call and class metrics without executing project builds or downloading packages ([ADR 0007](docs/adr/0007-compiler-sandbox.md)):

| Language | Deeper source analysis | Optional tools |
| --- | --- | --- |
| **Java** | Types, methods, calls, class metrics | JDK 17+ & classpath |
| **C#** | Types, methods, calls, class metrics (Roslyn) | .NET SDK 8+ & restored packages |
| **TypeScript / JavaScript** | Types, calls, metrics (`allowJs` for JS) | Node.js, TypeScript (`ARCHGUARD_TRUST_PROJECT_COMPILER=1` for repo compiler) |
| **Go** | Packages, structs, interfaces, methods, metrics | Go SDK (`go` on `PATH` or `ARCHGUARD_GO`) |
| **Rust** | Syntax metrics & traits; calls/types via `rust-analyzer scip` | None for syntax; `rust-analyzer` + opt-in for calls |
| **Python** | Isolated `ast` (`-I -S`) classes, functions, metrics, static calls | Python 3.9+ (imports need none) |
| **PHP** | Token scanner: classes, traits, metrics, static calls | None |
| **Kotlin** | Token scanner + Java interop, metrics, static calls, Gradle KTS subprojects | None (JDK for Java targets) |
| **C / C++** | `#include` via `compile_commands.json`/CMake, types, syntax metrics ([ADR 0017](docs/adr/0017-c-cpp-support.md)) | None |
| **Swift** | SwiftPM targets, types, extensions, metrics, static calls ([ADR 0018](docs/adr/0018-swift-support.md)) | None |
| **Ruby** | `require`/`require_relative`/Rails Zeitwerk, modules, metrics ([ADR 0019](docs/adr/0019-ruby-support.md)) | None |
| **Scala** | Scala 2 & 3 with Java/Kotlin imports, traits, defs, metrics ([ADR 0020](docs/adr/0020-scala-support.md)) | None |

## Common CLI commands

| Task | Command |
| --- | --- |
| Check rules & CI gates (exit `0` ok, `1` violation) | `archguard check . [--baseline]` |
| Review delta against a Git branch / PR comment | `archguard review . --base main [--format pr-comment]` |
| Inspect dependency cycles or hotspots | `archguard cycles .` / `archguard hotspots .` |
| Inspect services, datastores & Elasticsearch | `archguard services . --format json` |
| Inspect UI flows, roles or domain chains | `archguard ui-flow . --role Admin` / `archguard domain . --chain` |
| Simulate a virtual refactoring | `archguard simulate . --ops operations.json` |
| Generate/check arc42 or export Structurizr C4 | `archguard doc . --arc42 [--check \| --format docx]` / `archguard graph . --format structurizr` |
| Offline CycloneDX SBOM or API contracts | `archguard sbom . --format cyclonedx` / `archguard contracts .` |

Run `archguard --help` or `archguard <command> --help` for full flags.

## MCP server for coding agents

Give Claude Code, Cursor, Codex, or other MCP clients bounded, paginated architecture context instead of grepping the whole repo:

```json
{
  "mcpServers": {
    "archguard": {
      "command": "archguard",
      "args": ["mcp", "--root", "/absolute/path/to/project"]
    }
  }
}
```

Try asking your agent:
- *"Run `change_context` on these files and flag any cycle or layer risk before editing."*
- *"Show the source lines establishing the largest package cycle, then simulate a cut."*
- *"Compare my branch against `main` and check for new architecture findings."*

## CI gate & GitHub Action

The repository ships a composite GitHub Action ([action.yml](action.yml)) that installs ArchGuard (checksum-verified), runs `archguard check` with SARIF output, and posts one sticky PR review comment via `github.token`:

```yaml
name: ArchGuard
on: pull_request
permissions:
  contents: read
  pull-requests: write    # sticky PR review comment
  security-events: write  # SARIF upload
jobs:
  archguard:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - id: archguard
        uses: svenhartmann/ArchGuard@main
        with:
          version: latest
      - if: success() || failure()
        uses: github/codeql-action/upload-sarif@v4
        with:
          sarif_file: ${{ steps.archguard.outputs.sarif-file }}
          category: archguard
```

Use `archguard baseline write .` once to accept existing findings so CI only blocks **new** violations. Exit codes: `0` pass, `1` gate violation, `2` usage error, `3` analysis/config error.

## Honest evidence principle

**Missing evidence is not a zero.** ArchGuard keeps static code imports, deployment configuration, declared intent, imported runtime traces, and virtual simulations strictly separate. Unresolved references, dynamic dispatch, missing compilers, or absent coverage/runtime reports are reported as explicit gaps — never silently turned into `0`.

## Further documentation & development

- [Architecture & configuration reference](ARCHITECTURE.md) ([Deutsch](ARCHITECTURE_DE.md))
- [Architecture Decision Records](docs/adr/) (detailed specs for every analyzer, export, and view)
- [Reproducible examples](examples/README.md) · [Service Shop demo](examples/service-shop/README.md) · [Kafka](examples/kafka.md) · [Jellyfin](examples/jellyfin.md)
- [Native releases & verification](RELEASES.md) · [Security policy](SECURITY.md)

**Development checks:**
```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). Third-party projects retain their own licenses.
