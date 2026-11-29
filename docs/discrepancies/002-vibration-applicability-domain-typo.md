# 002 — Vibration applicability domain: "G_RMS ≤ 40 G_RMS" self-referential typo

Status: RESOLVED (2026-08-24) — validity bound interpreted as 40 × G_RMS0 = 20 Grms.

Guide reference: FIDES 2009 Ed. A, §2.7.3, p.45.

## Observation

The Guide prints (embedded text layer, verbatim): "The theoretical validity range
is GRMS ≤ 40 GRMS." — the bound references itself, which is meaningless as
printed. This is a typo in the Guide itself, not a transcription error.

## Interpretation options

1. G_RMS ≤ 40 × G_RMS0 = 40 × 0.5 = **20 Grms** (reference amplitude from
   §2.7.2 — the most plausible intent).
2. G_RMS ≤ 40 Grms (reading "40 GRMS" as the unit).

## Impact

Only affects the engine's out-of-domain typed error threshold for vibration
(out-of-domain inputs must return a typed error). No validation case is
near either bound (the highest vibration level validated is 4 Grms).

## Resolution

The conservative bound 20 Grms (option 1) is used for the validity check,
cited as "Guide §2.7.3 p.45 (typo, interpreted as 40×G_RMS0)".
