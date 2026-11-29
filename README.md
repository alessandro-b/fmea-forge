# fmea-forge

A fully local reliability-engineering workbench in Rust: FIDES 2009
failure-rate prediction (λ in FIT) from a BOM and a mission profile,
driving an FMEA with **derived** Occurrence, RPN ranking, and an
ISO 26262 FMEDA (SPFM / LFM / PMHF against the ASIL targets) — with a
guided single-page web UI and Excel export. No cloud, no telemetry: the
math is pure Rust, the UI server binds to 127.0.0.1 only, and the page
makes zero external requests.

## Highlights

- **FIDES 2009 Edition A engine** — all 16 Electronic Components
  families (resistors, capacitors ceramic/aluminium/tantalum, discretes,
  LEDs, optocouplers, ICs, ASICs, magnetics, piezo, fuses, relays,
  switches, PCB, connectors), per-phase mission profiles with the full
  Π_application / Π_ruggedising / Π_process treatment (imposed values or
  the Guide's detailed grids).
- **Deterministic by construction** — typed units, fixed summation
  order, no fast-math, and the linker pinned so the libm bit pattern
  never drifts. The engine reproduces golden cases computed with the
  FIDES reference implementation at machine precision (~3e-16 relative;
  full-board totals exact to the last printed digit). That validation
  material is third-party licensed content and is not part of this
  repository — see [`reference/README.md`](reference/README.md).
- **FMEA with derived Occurrence** — the cause's λ becomes a probability
  over the declared service life and a project-declared threshold table
  (with a mandatory `source` citation) maps it to the O class. Occurrence
  is computed, never voted; the tool deliberately ships no standards
  table. See [`docs/lambda-to-occurrence.md`](docs/lambda-to-occurrence.md).
- **FMEDA / ISO 26262** — per-cause SU/SD/DD/DU classification with
  coverage, SPFM (Eq. C.5), LFM (Eq. C.6 + simplified form), PMHF with
  declared dual-point pairs (ISO 26262-10 §8.3.3), pass/fail against the
  ASIL B/C/D targets. See [`docs/fmeda-spec.md`](docs/fmeda-spec.md).
- **Guided web UI** — a wizard, not a dashboard: Project → Mission
  profile → BOM → FMEA structure → Causes → Compute & results → FMEDA,
  one *Save & continue* per step, everything editable in the browser
  (only the BOM needs a file). Tooltips on every field, plain-language
  analogies for every metric, whole-project export/open as a single JSON
  bundle, 4-sheet Excel export.
- **AI strictly outside the math** — an optional advisory harness
  (suggestions with human sign-off and permanent provenance marks) is
  structurally isolated from the calculation crates; CI enforces the
  dependency boundary. It is disabled without an API key and never
  touches a number.

## Quick start

```
cargo run --release -- ui --db demo.db
```

then open the printed `http://127.0.0.1:…` address and press **Load demo
project** — a fictional 3.3 V LDO regulator with a power-OK LED and an
error LED, fully computed (λ system, FMEA with 9 causes, FMEDA classified
for ASIL B), so every step has something to show. The same example lives
in [`examples/ldo-led/`](examples/ldo-led/) with a walkthrough README.

CLI without the UI:

```
fmea-forge predict --bom bom.csv --profile profile.yaml
fmea-forge project init --db board.db --name "My board"
fmea-forge project import --db board.db --profile p.yaml --bom b.csv --fmea f.yaml
fmea-forge fmea compute --db board.db
fmea-forge fmea export --db board.db --out fmea.xlsx
fmea-forge validate --bom b.csv --profile p.yaml   # every problem in one pass
```

## Input formats

- **Mission profile** (`mission-profile/v1` YAML, or built in the UI):
  the product's typical year in phases — ON/OFF, hours (must total
  8760), ambient temperature, thermal cycling (ΔT, duration, cycles,
  T max), humidity, vibration, pollution, protection — plus the three
  FIDES process factors. See
  [`reference/mission-profile-example.yaml`](reference/mission-profile-example.yaml).
- **BOM** (CSV): one row per component with FIDES catalogue codes
  (family, subtype, appendix), placement, quantity, quality grades and
  per-phase stress ratios (scalar or `;`-separated per phase).
- **FMEA** (`fmea/v1` YAML, or built in the UI): blocks → functions →
  failure modes (Severity) → causes (component links with failure-mode
  shares, Detection, controls), the λ→Occurrence mapping with its
  mandatory source, and the optional FMEDA section.

## Build & test

Rust stable. On `x86_64-pc-windows-gnu` the linker is pinned to `gcc`
(`.cargo/config.toml`) because the linked libm decides the last bit of
pow/exp — keep a MinGW `bin` directory on PATH.

```
cargo build --release
cargo test
scripts\ci.ps1     # ordered gauntlet: fmt, clippy -D warnings, unit,
                   # property, n-version, snapshot and end-to-end suites
```

## Repository layout

- `crates/model` — typed domain model (units, components, profiles,
  FMEA schema)
- `crates/fides-core` — the pure FIDES 2009 engine (no I/O, no deps on
  anything above it)
- `crates/fmea-core` — λ→Occurrence derivation, RPN, FMEDA metrics
- `crates/storage` — SQLite project database (documents stored verbatim
  for traceability)
- `crates/cli` — CLI, Excel export, embedded single-file web UI
- `crates/harness` — optional AI advisory layer (never a dependency of
  the calculation crates)
- `examples/ldo-led` — the fictional worked example, locked by CI
- `docs/` — architecture, decision log, FMEDA spec, λ→O rationale and the
  documented readings of ambiguous Guide passages (`docs/discrepancies/`)

## Disclaimer

fmea-forge is an engineering aid, not a certified tool. Its results do
not replace the analyst's judgement or a qualified safety assessment;
check every number that a decision depends on. FIDES is a methodology
published by its own working group; this project is independent and not
affiliated with or endorsed by it. The FIDES Guide itself is not
distributed here.

## License

Copyright © 2026 Alessandro Berruti.

fmea-forge is free software: you can redistribute it and/or modify it
under the terms of the GNU Affero General Public License as published by
the Free Software Foundation, either version 3 of the License, or (at
your option) any later version. See [`LICENSE`](LICENSE).

This program is distributed in the hope that it will be useful, but
WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.
