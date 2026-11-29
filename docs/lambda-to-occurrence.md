# λ → Occurrence derivation

The Occurrence rating of every FMEA cause is
**derived from the computed failure rate**, never voted. The derivation is
deterministic, configured per project, and echoed in every export so an
auditor can reproduce each O from the numbers on the sheet.

## The chain

1. **λ of a cause** — the cause links one or more BOM components with a
   share of their failure rate (typically the failure-mode share from the
   reference catalogue, `fmea-forge fmea modes`):

   `λ_cause = Σ links λ_total(component) · share`   [FIT]

2. **Probability over the service life** — constant-failure-rate
   reliability over the configured service life T (hours):

   `P_life = 1 − e^(−λ_cause · 10⁻⁹ · T)` , reported as `ppm = P_life · 10⁶`.

   The exponential form is exact for a constant rate; for the usual small
   λ·T of electronics it coincides with the linear λ·T approximation.

3. **Occurrence class** — the project's threshold table maps ppm to the
   1..10 class: O is the highest class whose `min_ppm` is reached; class 1
   is the floor below every threshold.

4. **RPN** — `RPN = S × O × D` per cause, with Severity from the failure
   mode and Detection from the cause's controls (both analyst judgements).
   The failure-mode Occurrence uses the mode's total λ (a mode occurs when
   any of its causes occurs, so the rates add).

## Configuration, not hardcoded tables

The threshold table and the service life are **mandatory project
configuration** (`occurrence_mapping` in the FMEA definition YAML) with a
required `source` field naming the company rule they encode. This tool does
not ship a copyrighted handbook table (AIAG-VDA / SAE J1739 style) as a
built-in: encode your company's calibrated table and cite it in `source`.

The repository fixture (`crates/cli/tests/fixtures/small-fmea.yaml`) carries
an EXAMPLE calibration for demonstration — 15 calendar years (131,400 h) and
decade-style ppm bins — explicitly labeled as not a standards table.

### Choosing thresholds

A practical route to a company table: express your handbook's Occurrence
criteria (usually "incidents per 1000 items over design life") in ppm over
the same life, and enter those numbers. Example: "1 per 1000" → 1000 ppm.
Because step 2 converts λ to exactly that quantity, the mapping then matches
the handbook by construction.

## Properties (tested in `crates/fmea-core`)

- O is non-decreasing in λ (monotone thresholds are validated at load).
- The whole chain is deterministic bit-for-bit.
- Invalid mappings (wrong class set, non-monotone thresholds, non-positive
  service life) are typed errors, never a silently wrong O.

## Provenance

Rows whose Occurrence comes from this chain carry
`provenance: derived_from_lambda`-style marking at cause level, and every
export's Info sheet restates the mapping (source, service life, thresholds,
formula) next to the engine and guide-edition stamps.
