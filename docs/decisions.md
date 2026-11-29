# Decisions (ADR-lite)

- **Local web UI before a desktop shell** (2026-08-24). `fmea-forge ui`
  serves an embedded single-file frontend on 127.0.0.1 only (tiny_http,
  no CDN, no external requests — verified by test). A Tauri desktop app
  remains the target shell and will reuse this frontend.

- **FMEDA formulas verified from the standards, never memory**
  (2026-08-24, Phase 4). Eq. C.5/C.6 and Tables 4/5/6 read from
  ISO 26262-5:2011; PMHF from ISO 26262-10:2012 §8.3.3; the row model
  validated against a reference FMEDA workbook's cell formulas.
  docs/fmeda-spec.md carries the citations.
- **Both LFM forms are computed and labeled** (2026-08-24). A widespread
  legacy convention uses LFM = 1 − lf/λ; ISO Eq. C.6 uses the reduced
  denominator (λ − λ_SPF − λ_RF). The ISO form is the headline value and
  the one checked against Table 5 targets; the simplified form is kept for
  comparison with legacy analyses. The legacy "spf"/"rf" naming (which
  swaps the ISO meaning of residual) is documented and not reused in the
  engine.
- **PMHF is first-order + declared dual-points only** (2026-08-24). The
  Σdu·1e-9 term plus the simplified 0.5·λm·λsm·T pairs the analyst
  declares; the τ_SM term is neglected per ISO 26262-10 §8.3.3. Reports
  state "(first-order)" when no pairs are declared.
- **Unclassified λ is reported, never classified silently** (2026-08-24).
  λ_item = Σ λ of components in FMEDA scope; the remainder not covered by
  classified causes appears as `unclassified` in results and exports.
- **FMEDA annotations live in the FMEA YAML document** (2026-08-24). The
  structured cause tables do not persist them (the YAML document is the
  single source of truth for recompute); the v2 schema adds only the
  fmeda_result metrics table.

- **AI harness is structurally outside the math path** (2026-08-24, Phase 3).
  `crates/harness` is not a dependency of fides-core/fmea-core and CI fails
  if that ever changes (`cargo tree` guard). Anthropic Messages API over raw
  HTTP (no official Rust SDK), structured outputs constrain every response
  to a JSON schema, refusals surface as typed errors. Tests use a mock
  provider only — the suite never touches the network.
- **Confidentiality enforced in `harness::redaction`, not the UI**
  (2026-08-24). Advisor code can only obtain project text through the
  Redactor: open = full data; restricted = per-category pseudonyms + free
  text dropped (and BOM classification refused outright, since descriptions
  are the signal); sealed = the Redactor cannot be constructed. The
  pseudonym map stays local and translates model answers back.
- **Human approval is a separate local command** (2026-08-24). `ai accept`
  takes explicit suggestion ids, merges into the FMEA definition with
  `Provenance::AiSuggestedAccepted`, and never calls the provider. Severity
  and detection hints are clamped and flagged for the analyst to re-judge.

- **λ→Occurrence mapping is project configuration, never a built-in table**
  (2026-08-24, Phase 2). λ converts to ppm-over-service-life via the exact
  exponential; the ppm→class thresholds come from the FMEA definition with a
  mandatory `source` note, echoed in every export. Shipping a memory-recited
  AIAG-VDA/J1739 table would violate the project's no-unverified-standards
  rule. docs/lambda-to-occurrence.md.
- **Mode Occurrence from the mode's summed λ; RPN per cause** (2026-08-24).
  A mode fires when any cause fires, so cause rates add; S×O×D acts at cause
  level where Detection lives, with the mode reporting its worst RPN.
- **A separate `fmea-core` crate** (2026-08-24). The deterministic core
  includes O derivation and RPN, but fides-core is the FIDES engine; a
  sibling pure crate keeps both single-purpose. The ISO 26262 metrics live
  there too.
- **Project DB stores raw input documents verbatim** (2026-08-24). Compute
  always re-parses the stored bytes, so every persisted number is traceable
  to the exact imported inputs; re-import replaces documents atomically.
- **AP (Action Priority) deferred** (2026-08-24). The AIAG-VDA AP table is a
  1000-cell copyrighted lookup that cannot be shipped or verified here;
  RPN ships now, AP becomes a configurable table supplied by the user.

- **FIDES 2009 before 2022** (2026-08-24). All validation material is
  2009; the 2022 edition arrives later behind `PredictionEngine`.
- **Subtype selection by catalogue code, not per-subtype enums**
  (2026-08-24). `SubtypeCode("ECRE_06")` + data-table lookup with a typed
  error keeps the input format aligned with the Guide appendix; units stay
  strongly typed where it prevents real bugs.
- **Kelvin offset 273 and constants 11604/1414 verbatim** (2026-08-24).
  The Guide and the reference implementation use them; 273.15 would break
  machine-precision reproduction.
- **Pi_ruggedising detailed method carries explicit weights** (2026-08-24).
  Sources list the 16 recommendations in different orders; positional
  weights caused a 0.9 % error on first contact. Ordering-independent by
  construction now.
- **Per-phase inputs as default + overrides (`PerPhase<T>`)** (2026-08-24).
  Mirrors how per-phase stress ratios are usually tabulated; CSV syntax
  `a;b;c` maps 1:1.
- **GNU toolchain with a user-scope winlibs MinGW** (2026-08-24). Installs
  without elevation; the math is identical, MSVC remains an option later.
- **Report validation_status stamped from the golden gate** (2026-08-24).
  The UNVALIDATED escalation schema exists in `model::project`; the
  Phase-1 engine ships Validated because the golden suite is green.
- **No validation-case data in the engine** (2026-08-24). The engine,
  model and CLI are fully generic: arbitrary phase counts, every family,
  nothing tied to any particular board or profile.
- **Line/branch coverage instrumentation deferred to an MSVC toolchain**
  (2026-08-24). `-C instrument-coverage` needs the profiler runtime, which
  rustup does not ship for `x86_64-pc-windows-gnu`. cargo-llvm-cov is
  wired in and the CI stage activates automatically once an MSVC toolchain
  exists. The underlying goal — no formula branch left unexercised — is
  met today by dedicated validation cases for the conditional branches
  (Π_El signal-diode both sides, QFN, hermetic λ_0RH = 0, m₁/m₂ > 1,
  manoeuvres > 1/h, T′ cold branch).
- **Linker pinned to winlibs gcc for deterministic libm** (2026-08-24).
  On `x86_64-pc-windows-gnu`, `pow`/`exp`/`ln` resolve at link time from the
  toolchain's libm. rustc's bundled self-contained MinGW (used silently when
  no `gcc` is on PATH) links a different libm build than the winlibs MinGW
  the results and insta snapshots were validated against — measured ~1 ULP
  drift on stress-factor results (e.g. `thermal_cycling` last digit).
  `.cargo/config.toml` pins `linker = "gcc"` so a missing/wrong toolchain
  is a loud build error, and `scripts/ci.ps1` verifies gcc is present and
  prints which one.
- **MTBF shown alongside λ, never as extra information** (2026-08-24).
  MTBF = 1e9/λ[FIT] hours is a unit change of the same constant-rate
  assumption, not a wear-out life claim; shown in the UI header, the
  Components tab, the CLI table footer and the xlsx Info sheet with the
  formula spelled out. COTS parts with a vendor-declared λ/MTBF as BOM
  input are backlog (needs the Guide's treatment of predefined items first).
