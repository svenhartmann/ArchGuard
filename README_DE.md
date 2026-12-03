# ArchGuard

[English](README.md)

**Architekturanalyse für Code, Services und Agents — lokal, deterministisch, Open Source.**

ArchGuard analysiert Abhängigkeiten, Service-Topologien, UI-Flows und Domänenmodelle direkt aus Quellcode und Projektkonfiguration. Es kommt als **native Rust-Desktop-App**, **CLI für CI-Gates** und **lokaler MCP-Server für Coding-Agents** — startklar ohne Konfigurationsdatei, 100 % lokal und ohne Telemetrie.

Verfügbar unter [MIT](LICENSE-MIT) ODER [Apache-2.0](LICENSE-APACHE) (auch kommerzielle Nutzung erlaubt).

![ArchGuard World View mit Paketabhängigkeiten und Zyklen in Apache Commons Collections](site/assets/world.png)

## Installation (Desktop-App + CLI)

Ein Befehl installiert **beides** — die CLI (`archguard`) und die native Desktop-App (`ArchGuard.app` unter macOS, AppImage unter Linux, `archguard-desktop.exe` unter Windows), geprüft gegen die `SHA256SUMS` des Releases:

**macOS / Linux / Git Bash:**
```sh
curl -fsSL https://raw.githubusercontent.com/svenhartmann/ArchGuard/main/scripts/install/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/svenhartmann/ArchGuard/main/scripts/install/install.ps1 | iex
```

Updates jederzeit per `archguard update`. Mit `ARCHGUARD_DESKTOP=0` wird die Desktop-App übersprungen, `ARCHGUARD_VERSION` pinnt eine Version und `ARCHGUARD_INSTALL_DIR` ändert das Zielverzeichnis.

**Aus dem Quellcode bauen (Rust-Toolchain):**
```sh
cargo install --path crates/archguard-cli --locked
cargo run --release -p archguard-desktop -- /pfad/zum/projekt
```

*(Optional `--features db` für LadybugDB-Graphabfragen; benötigt CMake und eine C++-Toolchain. Unter Linux benötigt `archguard-desktop` `libfontconfig1-dev`. Details in [RELEASES.md](RELEASES.md).)*

## Schnellstart

```sh
# Beliebiges Repository in der Desktop-App öffnen (ohne Konfiguration)
open ~/Applications/ArchGuard.app       # macOS (danach Datei → Projekt öffnen…)
archguard-desktop /pfad/zum/projekt     # Linux / Windows

# Architekturregeln prüfen oder Diagramme im Terminal zeichnen
archguard check .
archguard diagram .
archguard init .                        # optional: .archguard/archguard.toml anlegen
```

## Funktionsumfang

- **Code- & Modulgraphen:** Paket-/Datei-Abhängigkeiten, Zyklusgruppen (SCCs), Schichtregeln, Kopplungs- und Komplexitätsmetriken, Git-Hotspots, Co-Change, CODEOWNERS und eingebaute Duplikat-Suche (`archguard duplicates . --scan`).
- **Visueller Workspace & Simulation:** Isometrische World View, Baumgraphen, Abhängigkeitsmatrix, Klassen-Heatmaps und schreibgeschützte **virtuelle Refactoring-Simulationen** (Schnitte/Moves vor der Code-Änderung testen; [ADR 0011](docs/adr/0011-desktop-simulation.md)).
- **Services, Infrastruktur & Datastores:** Statische Topologie über Docker Compose, Kubernetes, optionales Helm-/Kustomize-Rendering (`ARCHGUARD_RENDER_MANIFESTS=1`) und Terraform ([ADR 0015](docs/adr/0015-terraform-deployment-evidence.md)); Erkennung gemeinsamer Server, Datenbanken und Tabellen aus ORM/SQL ([ADR 0012](docs/adr/0012-datastore-tables.md)); Elasticsearch-/OpenSearch-Index- & Analyzer-Diagramme ([ADR 0023](docs/adr/0023-elasticsearch-artifacts.md)); Multi-Repo-Projektsets ([ADR 0024](docs/adr/0024-project-sets.md)).
- **UI-Flows, Berechtigungen & Domänenmodelle:** Frontend-Screens, Navigation, Rollen-/Berechtigungsmatrizen, Frontend-/Backend-Abweichungen, Entitäten, Zustandsautomaten und serviceübergreifende Event-Ketten ([ADR 0021](docs/adr/0021-ui-flow-and-permission-simulator.md), [ADR 0022](docs/adr/0022-domain-view.md)).
- **Lebende Dokumentation:** Automatisch aktualisierte arc42-Kapitel bei Erhalt eigener Texte; Export nach Markdown, AsciiDoc, Word (`.docx`), Structurizr/C4 DSL ([ADR 0013](docs/adr/0013-structurizr-and-asciidoc-export.md)) sowie Terminal-Diagramme ([ADR 0006](docs/adr/0006-arc42-diagram-catalogue.md)).
- **Verträge, Laufzeit & Lieferkette:** OpenAPI- & GraphQL-Breaking-Change-Prüfung ([ADR 0014](docs/adr/0014-graphql-contracts.md)), OpenTelemetry-Traces & Laufzeitdaten ([ADR 0004](docs/adr/0004-runtime-probes.md)), Coverage-/Qualitätsimporte, Offline-CycloneDX-1.6-SBOMs und SPDX-Lizenzregeln ([ADR 0016](docs/adr/0016-sbom-and-licence-policy.md)).

![ArchGuard Service-Karte mit hergeleitetem Event-Zyklus in Microsoft eShop](site/assets/eshop-world.png)

## Unterstützte Sprachen (12)

Import-Graphen funktionieren in allen 12 Sprachgruppen sofort. Optionale Compiler liefern tiefere Aufruf- und Klassenmetriken, ohne Projekt-Builds auszuführen oder Pakete herunterzuladen ([ADR 0007](docs/adr/0007-compiler-sandbox.md)):

| Sprache | Erweiterte Quellanalyse | Optionale Werkzeuge |
| --- | --- | --- |
| **Java** | Typen, Methoden, Aufrufe, Klassenmetriken | JDK 17+ & Classpath |
| **C#** | Typen, Methoden, Aufrufe, Klassenmetriken (Roslyn) | .NET SDK 8+ & wiederhergestellte Pakete |
| **TypeScript / JavaScript** | Typen, Aufrufe, Metriken (`allowJs` für JS) | Node.js, TypeScript (`ARCHGUARD_TRUST_PROJECT_COMPILER=1` für Repo-Compiler) |
| **Go** | Pakete, Structs, Interfaces, Methoden, Metriken | Go SDK (`go` auf `PATH` oder `ARCHGUARD_GO`) |
| **Rust** | Syntaxmetriken & Traits; Aufrufe/Typen via `rust-analyzer scip` | Keine für Syntax; `rust-analyzer` + Opt-in für Aufrufe |
| **Python** | Isoliertes `ast` (`-I -S`): Klassen, Funktionen, Metriken, statische Aufrufe | Python 3.9+ (Imports ohne Interpreter) |
| **PHP** | Token-Scanner: Klassen, Traits, Metriken, statische Aufrufe | Keine |
| **Kotlin** | Token-Scanner + Java-Interop, Metriken, statische Aufrufe, Gradle-KTS-Subprojekte | Keine (JDK für Java-Ziele) |
| **C / C++** | `#include` via `compile_commands.json`/CMake, Typen, Syntaxmetriken ([ADR 0017](docs/adr/0017-c-cpp-support.md)) | Keine |
| **Swift** | SwiftPM-Targets, Typen, Extensions, Metriken, statische Aufrufe ([ADR 0018](docs/adr/0018-swift-support.md)) | Keine |
| **Ruby** | `require`/`require_relative`/Rails-Zeitwerk, Module, Metriken ([ADR 0019](docs/adr/0019-ruby-support.md)) | Keine |
| **Scala** | Scala 2 & 3 mit Java-/Kotlin-Imports, Traits, Defs, Metriken ([ADR 0020](docs/adr/0020-scala-support.md)) | Keine |

## Häufige CLI-Befehle

| Aufgabe | Befehl |
| --- | --- |
| Regeln & CI-Gates prüfen (Exit `0` ok, `1` Verstoß) | `archguard check . [--baseline]` |
| Delta gegen Git-Branch / PR-Kommentar | `archguard review . --base main [--format pr-comment]` |
| Zyklen oder Hotspots untersuchen | `archguard cycles .` / `archguard hotspots .` |
| Services, Datastores & Elasticsearch prüfen | `archguard services . --format json` |
| UI-Flows, Rollen oder Domänenketten | `archguard ui-flow . --role Admin` / `archguard domain . --chain` |
| Virtuelles Refactoring simulieren | `archguard simulate . --ops operations.json` |
| arc42 erzeugen/prüfen oder Structurizr C4 exportieren | `archguard doc . --arc42 [--check \| --format docx]` / `archguard graph . --format structurizr` |
| Offline-CycloneDX-SBOM oder API-Verträge | `archguard sbom . --format cyclonedx` / `archguard contracts .` |

Mit `archguard --help` und `archguard <befehl> --help` erhältst du alle Optionen.

## MCP-Server für Coding-Agents

Versorge Claude Code, Cursor, Codex oder andere MCP-Clients mit begrenztem, paginiertem Architekturkontext statt blindem Durchsuchen des gesamten Repos:

```json
{
  "mcpServers": {
    "archguard": {
      "command": "archguard",
      "args": ["mcp", "--root", "/absoluter/pfad/zum/projekt"]
    }
  }
}
```

Typische Fragen an deinen Agent:
- *„Führe `change_context` für diese Dateien aus und prüfe vor dem Edit auf Zyklus- oder Schichtrisiken.“*
- *„Zeig mir die Quellzeilen hinter dem größten Paketzyklus und simuliere einen Schnitt.“*
- *„Vergleiche meinen Branch mit `main` und melde neue Architekturbefunde.“*

## CI-Gate & GitHub Action

Das Repository enthält eine fertige Composite GitHub Action ([action.yml](action.yml)), die ArchGuard prüfsummengesichert installiert, `archguard check` als SARIF ausführt und per `github.token` einen sticky PR-Review-Kommentar aktualisiert:

```yaml
name: ArchGuard
on: pull_request
permissions:
  contents: read
  pull-requests: write    # sticky PR-Review-Kommentar
  security-events: write  # SARIF-Upload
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

Mit `archguard baseline write .` übernimmst du bestehende Befunde einmalig, sodass CI nur noch **neue** Verstöße blockiert. Exit-Codes: `0` ok, `1` Gate-Verstoß, `2` Aufruffehler, `3` Analyse-/Konfigurationsfehler.

## Prinzip: Ehrliche Evidenz

**Fehlende Evidenz ist keine Null.** ArchGuard trennt statische Code-Imports, Deployment-Konfiguration, deklarierte Zielarchitektur, importierte Laufzeit-Traces und virtuelle Simulationen strikt voneinander. Unaufgelöste Referenzen, dynamische Aufrufe, fehlende Compiler oder nicht importierte Coverage-/Laufzeitdaten werden explizit als Lücke ausgewiesen — niemals stillschweigend als `0`.

## Weiterführende Dokumentation & Entwicklung

- [Architektur- & Konfigurationsreferenz](ARCHITECTURE_DE.md) ([English](ARCHITECTURE.md))
- [Architecture Decision Records](docs/adr/) (detaillierte Spezifikationen zu allen Analyzern, Exporten und Ansichten)
- [Reproduzierbare Beispiele](examples/README.md) · [Service-Shop-Demo](examples/service-shop/README.md) · [Kafka](examples/kafka.md) · [Jellyfin](examples/jellyfin.md)
- [Native Releases & Verifikation](RELEASES.md) · [Sicherheitsrichtlinie](SECURITY.md)

**Entwicklungs-Checks:**
```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Lizenziert unter [MIT](LICENSE-MIT) ODER [Apache-2.0](LICENSE-APACHE). Drittprojekte behalten ihre eigenen Lizenzen.
