# Architecture

## Workspace

```
crates/
  model/       domain vocabulary: typed units (Celsius, DeltaT, Hours, Fit,
               Grms, RelativeHumidity), mission profile, component (BOM)
               description, FMEA tree (blocks/functions/modes/causes,
               provenance, FMEDA annotations), project metadata, and the
               serde-gated YAML wire schema. No computation.
  fides-core/  the FIDES 2009 engine. Pure functions, no I/O, no serde
               (model is consumed with default-features = false). Layout
               mirrors the Guide: stress.rs (the five acceleration blocks),
               process.rs (Pi_PM/Pi_Process), induced.rs, context.rs
               (validated per-phase precomputation), data/<family>.rs
               (constant tables, each row cited), families/<family>.rs
               (one module per Guide calculation sheet), engine.rs.
  fmea-core/   deterministic FMEA/FMEDA computations, same purity rules:
               derive.rs (lambda -> ppm-over-life -> Occurrence via the
               project's documented mapping; RPN), fmeda.rs (SU/SD/DU/DD
               rates, SPFM/LFM/PMHF per ISO 26262 with cited equations),
               catalogue.rs (failure-mode share reference data).
  storage/     SQLite persistence (rusqlite bundled). One project = one
               local .db; raw input documents stored verbatim
               (traceability), structured tables + computed results,
               user_version migrations (v1 core, v2 fmeda_result).
  harness/     AI advisory layer (suggestions only). NEVER a dependency of
               the calculation crates — CI enforces the isolation. Provider
               trait (Anthropic Messages API over raw HTTP / mock for
               tests), typed JSON contracts, confidentiality redaction at
               the boundary, human-approval merge with provenance.
  cli/         fmea-forge binary + library (bom.rs CSV parser, report.rs,
               fmea_cmd.rs project/FMEA pipelines, ai_cmd.rs advisory
               commands, xlsx.rs Excel export, ui.rs local web server).
               All string-to-model mapping lives here; numeric validation
               stays in the engines.
```

Phases 1-4 (prediction, FMEA, AI advisory, FMEDA) are implemented;
Phase 5 (additional prediction methodologies) plugs into the
`PredictionEngine` trait below.

## Determinism

Same input → same output, bit-for-bit: sequential left-to-right f64
summation, fixed iteration order (profile phases, then BOM order), no
parallelism in the numeric path, no fast-math flags. The property suite
asserts bit equality across repeated runs.

## The `PredictionEngine` trait (Phase-5 seam)

```rust
trait PredictionEngine {
    fn name(&self) -> &'static str;
    fn edition(&self) -> &'static str;
    fn predict(&self, profile: &MissionProfile, component: &ComponentInstance)
        -> Result<Prediction, EngineError>;
    fn predict_system(...) -> Result<SystemPrediction, EngineError>; // default impl
}
```

MIL-HDBK-217F and SN 29500 will be additional implementors. The trait
deliberately takes the same profile/component vocabulary; engine-specific
inputs extend `FamilySpec` variants or new input structs at that point.
`Prediction` carries the per-stress decomposition so every engine must be
explainable, not only FIDES.

## Validation architecture

Four independent legs, all anchored to the FIDES 2009 Guide:

1. **Transcription**: every formula and constant table is transcribed
   from the Guide and reviewed against the PDF, which stays
   authoritative; each data row carries its Guide reference.
2. **Cross-check**: constants matched against the data of the FIDES
   reference implementation.
3. **Golden cases**: 33 approved cases computed by the reference
   implementation; the Rust engine reproduces them at ~3e-16 relative,
   and a full 215-component board reproduces its system total through
   the CLI end-to-end. This suite and its data are licensed material and
   run privately (see `reference/README.md`).
4. **N-version**: two alternate implementations per top-3 formula chain in
   `crates/fides-core/tests/nversion/`, plus a fully independent
   prototype that reproduced the reference implementation at machine
   precision across 229 components and a branch-coverage run.

The public test suite (unit, property, n-version, snapshot and
end-to-end tests on fictional data) runs on every change.

Guide ambiguities are never resolved silently: `docs/discrepancies/`
records each one with the evidence and the reading adopted (001 humidity
in operating phases for connectors/PCB/relays/switches; 002 vibration
domain; 003 optocoupler thermal Ea; 004 relay/switch T′ cold branch).
