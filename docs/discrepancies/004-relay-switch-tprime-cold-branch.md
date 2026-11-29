# 004 — Relays/switches T′ cold branch: Guide prints 40 − (85/55)·t, the reference implementation uses 40 − t

Status: RESOLVED (2026-08-24) — follow the reference implementation
(T′ = 40 − t). The printed Guide formula stays documented in the engine
source next to the implemented one.

Guide references: FIDES 2009 Ed. A, p.149 (relays), p.154 (switches).

## Observation

For operating phases with `t_eff ≤ 0 °C` (relays: `t_eff = T_amb + ΔT_relay`;
switches: `t_eff = T_amb`), the Guide's embedded text layer prints, verbatim:

> `T'= 40-85/55 x (Tamb + ΔTrelay)` (p.149) / `T'= 40-85/55 x Tamb` (p.154)

Read as `T′ = 40 − (85/55)·t`, this maps the cold range [−55, 0] °C onto
[40, 125] °C (85 = 125 − 40, 55 = |−55|) — it looks intentional, not a
typo.

However, the FIDES reference implementation measurably uses
**T′ = 40 − t** (slope 1): a dedicated branch test with one operating
phase at −50 °C yields implied T′ values of exactly 45.0 (relay, t = −5)
and 90.0 (switches, t = −50). With slope 1 an independent prototype
reproduces the entire 224-component run at machine precision, while the
printed formula deviates by up to 0.9 % on the affected components'
totals (and ~2× on the cold-phase thermal term itself).

## Impact

Only operating phases at or below 0 °C effective temperature: switches
operating below 0 °C ambient (plausible in automotive), relays below
−45 °C ambient (rare, given ΔT_relay = 45 °C default).

## Options

1. **Follow the reference implementation (T′ = 40 − t)** — keeps exact
   agreement with the validation reference; deviates from the printed
   Guide formula.
2. **Follow the printed Guide (T′ = 40 − (85/55)·t)** — literal fidelity to
   the authority document; any cold-profile validation case would then
   fail by design and need a documented waiver.

## Decision

Option 1, because (a) the validation strategy anchors on cases computed
by the reference implementation, (b) the printed expression is
typographically ambiguous while the tool's behaviour is exact and
measured, (c) the reference implementation is maintained by the
methodology's own working group. The Guide reading remains available as a
documented source-code constant.
