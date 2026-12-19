# ADR 0036: Calibrate `hub_gini` to unweighted module-edge fan-in degree

- **Status:** accepted
- **Date:** 2026-12-13

## Context

In `archguard-analysis::tangles::hub_gini`, fan-in inequality was originally computed over `edge.weight()` — the raw sum of source import references (`use` / `import` lines) aggregated into each module-level edge.

Dogfooding ArchGuard on its own 26–30 module Rust workspace (`soft-arch`, 0 cycles, 0 layer violations, 1 SDP violation) exposed a severe scale distortion:

- `archguard-desktop/src → archguard-engine/src` carries **718** `use` references on a single module edge, while `archguard-engine/src → archguard-flow-rust/src` carries **2** — a **359× weight spread** between two single module dependencies.
- Three intentional shared/facade crates (`archguard-engine`, `archguard-core`, `archguard-flow-common`) accumulated **86.5 %** of raw reference weight, pushing `hub_gini` to **`0.871`** (`hubs` part = `0.129`) and pulling the composite `HealthIndex` down to **`70.5 %` ("Fair")** despite 100 % cycle-free structure and 98.5 % SDP compliance.
- Meanwhile, `compute_metrics`, `instability`, `sdp_violations`, and the desktop KPI copy (*"top-5 hubs take {} of all edges"*) all measure **distinct module edges** (unweighted `fan_in` degree), not raw import line counts.

Simulating unweighted module-edge `fan_in` across all 8 CLI golden fixtures plus `soft-arch` showed:

| Project / Fixture | Ref-Gini | Ref-Health | Level | Degree-Gini | Degree-Health | Level | Delta |
|---|---:|---:|---|---:|---:|---|---:|
| `cs-namespaces` | `0.7222` | 53.7 % | yellow | `0.7222` | 53.7 % | yellow | `0.0` |
| `java-packages` | `0.5667` | 63.3 % | yellow | `0.5667` | 63.3 % | yellow | `0.0` |
| `php-psr4` | `0.5833` | 61.1 % | yellow | `0.5833` | 61.1 % | yellow | `0.0` |
| `py-layers` | `0.4688` | 84.4 % | green | `0.4688` | 84.4 % | green | `0.0` |
| `review-kpis` | `0.5273` | 73.0 % | yellow | `0.5273` | 73.0 % | yellow | `0.0` |
| `rs-clean` | `0.3000` | 90.0 % | green | `0.3095` | 89.7 % | green | `-0.3` |
| `ts-cyclic` | `0.2639` | 63.0 % | yellow | `0.2639` | 63.0 % | yellow | `0.0` |
| `ts-derive` | `0.4821` | 83.9 % | green | `0.4821` | 83.9 % | green | `0.0` |
| `soft-arch` (30 mods) | `0.8708` | 70.5 % | yellow | `0.6404` | 78.1 % | yellow | `+7.6` |
| `soft-arch` (26 mods, excl. `build.rs`) | `0.8510` | 71.1 % | yellow | `0.5851` | 80.0 % | green | `+8.9` |

Seven of eight golden fixtures are byte-identical (`0.0` delta), and no cyclic or flawed fixture is softened.

## Decision

Compute `hub_gini` (`gini` and `top_share`) over **unweighted module-edge fan-in degree** — counting each distinct `(from, to)` directed edge (ignoring self-loops and unknown target ids) as `1.0`, matching `compute_metrics` and `sdp_violations`. Keep all nodes in the module view (including zero-fan-in entry points) in the Gini denominator so entry points remain visible and degenerate single-hub graphs retain `Gini = (n - 1) / n`.

## Alternatives

- **Keep reference-weighted `edge.weight()`:** Rejected. It confounds import verbosity (`use` count per file) with architectural hub concentration and makes realistic multi-crate layered workspaces unable to reach "Good" (`≥ 80 %`) without distorting `[review.health_weights]`.
- **Exclude `fan_in == 0` entry points from the Gini population:** Rejected. It breaks the canonical single-hub invariant (`(n - 1) / n`) and hides the presence of unreferenced/leaf modules; degree-based Gini over all view nodes already resolves the distortion cleanly.
- **Lower `hubs` weight in `soft-arch`'s `.archguard/archguard.toml`:** Rejected. Tuning local weights would mask a real metric calibration flaw that affects every large codebase ArchGuard analyzes.

## Consequences

- `hub_gini` measures architectural fan-in concentration consistently with `metrics` (`fan_in`) and `sdp_violations`, independent of import statement verbosity.
- Existing `ts-cyclic`, `cs-namespaces`, `java-packages`, `php-psr4`, `py-layers`, `ts-derive`, and `review-kpis` goldens remain unchanged; `rs-clean.json` shifts from `0.3000` (`90.0 %`) to `0.3095` (`89.7 %`, still `green`).
- Historical snapshots computed before this change carried reference-weighted `hub_gini`; retroactive history runs (`archguard history`) recompute deterministically under the new definition.

## History

- **2026-12-13:** Proposed and accepted following dogfooding analysis and full 8-fixture golden comparison.
- **2026-12-15:** Refined naming and `HealthIndex` inclusion following review of the empirical basis (Vasa, Lumpe, Branch & Nierstrasz, ICSM 2009, *"Comparative Analysis of Evolving Software Systems Using the Gini Coefficient"*):
  - **Naming:** Present the metric in UI and reports as **Fan-in Gini** / **Fan-in concentration (Gini)** (German: **Fan-in-Gini** / **Fan-in-Konzentration (Gini)**) rather than the internal shorthand "Hub Gini", while retaining the `hub_gini` JSON key and `hubs` config key for backward compatibility.
  - **`HealthIndex` scoring:** Vasa et al. show that healthy layered software systems naturally sit around a fan-in Gini of **0.45–0.75** because entry points have `fan_in = 0` and stable cores attract incoming dependencies (as required by Martin's SDP). Using `1.0 - gini` as an equally weighted `HealthIndex` part simultaneously penalized valid layering and rewarded cyclic rings (`ts-cyclic`, Gini `0.264`). A banded `1.0` bonus for `gini <= 0.60` would likewise inflate cyclic graphs (`java-packages` and `php-psr4` at 33 % tangledness jumped above 80 % / `green`).
  - **Decision update:** Exclude `hubs` from `HealthIndex` by default so the composite score aggregates strictly monotonic health dimensions (`tangledness`, `sdp`, and measured `coverage`). Keep **Fan-in Gini** as a first-class diagnostic and trend KPI (`0.45–0.75` typical; `> 0.75` warns of hub concentration). If a project explicitly configures `[review.health_weights] hubs = <w>`, compute its part with a Vasa-calibrated excess band (`1.0` for `gini <= 0.75`, ramping linearly to `0.0` at `gini >= 0.95`).
