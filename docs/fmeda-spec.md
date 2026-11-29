# FMEDA specification (Phase 4)

Sources (every formula below was checked against these documents; nothing
in this spec is recalled from memory):

- ISO 26262-5:2011 — Annex C (equations C.5, C.6, p.37-38), Tables 4/5
  (p.16), Table 6 (p.19).
- ISO 26262-10:2012 — §8.3.3 (p.35-36), PMHF exposure-duration formulas.
- A reference FMEDA workbook used as the validation target (row model and
  formulas read from its cells; not distributed).

## 1. Row model (per failure-mode entry)

Each FMEDA entry is one cause of the FMEA tree (component failure mode)
carrying its computed λ (FIT, from the FIDES engine × failure-mode share),
plus the analyst's safety classification:

| Field | Meaning |
|---|---|
| `classification` | `SU` safe-undetected, `SD` safe-detected, `DD` dangerous-detected, `DU` dangerous-undetected |
| `coverage` | Fault coverage O ∈ [0,1] of the detection mechanism (required for `SD`/`DD`) |
| `mechanism` | Free-text name of the detection/safety mechanism |

Per-entry rates:

```text
du        = λ·[P=DU] + λ·(1−O)·[P=DD]     (single-point + residual, ISO λ_SPF+λ_RF)
dd        = λ·O·[P=DD]                     (dangerous detected)
su_latent = λ·[P=SU] + λ·(1−O)·[P=SD]     (latent, ISO λ_MPF,latent)
sd_det    = λ·O·[P=SD]                     (safe detected; not used by any metric)
```

Note on naming: legacy FMEDA workbooks often label Σdu "single point fault
rate (spf)" and Σdd "residual fault rate (rf)". In ISO 26262 terms Σdu is
exactly λ_SPF+λ_RF and Σdd is the *detected* dangerous rate. The engine
uses the unambiguous field names above.

## 2. Item failure rate and scope

`λ_item` = Σ λ_total of the components **in FMEDA scope** = the components
referenced by at least one classified cause. The classified causes of a
component should cover its full λ (shares summing to 1, every component
listing all its modes); any uncovered remainder is reported as
`unclassified_fit` with a warning — it is never silently classified.

## 3. Metrics

```text
rhf              = Σdu + Σdd                                  ("random hardware fault metric")
spfm             = 1 − Σdu / λ_item                           (ISO 26262-5 Eq. C.5)
lfm_iso          = 1 − Σsu_latent / (λ_item − Σdu)            (ISO 26262-5 Eq. C.6)
lfm_simplified   = 1 − Σsu_latent / λ_item                    (legacy convention)
pmhf             = Σdu·10⁻⁹  +  Σ_pairs 0.5·λ_m,DPF·λ_sm,DPF,latent·T_lifetime·10⁻¹⁸   [1/h]
```

SPFM is identical under both readings. LFM differs only in the
denominator; **both** are computed and labeled, the ISO form is the
headline value, the simplified form exists for comparison with legacy
analyses.

PMHF follows ISO 26262-10 §8.3.3: the first term is the single-point +
residual rate; the optional second term is the simplified dual-point
formula ("if the conditional probability applies", 0.5 factor) for
mission/safety-mechanism pairs the analyst declares explicitly (λ in FIT,
T_lifetime in hours). The τ_SM term of the full formula is neglected per
the same clause (contribution ≤ 10⁻¹² 1/h for driving-cycle intervals).
With no declared pairs the reported PMHF is the first-order value and the
report says so.

## 4. Targets (informative, per ISO wording "possible source")

| ASIL | SPFM (Table 4) | LFM (Table 5) | PMHF (Table 6) |
|---|---|---|---|
| B | ≥ 90 % | ≥ 60 % | < 10⁻⁷ h⁻¹ |
| C | ≥ 97 % | ≥ 80 % | < 10⁻⁷ h⁻¹ |
| D | ≥ 99 % | ≥ 90 % | < 10⁻⁸ h⁻¹ |

When the FMEA definition declares an `asil`, the report compares each
metric against these targets (LFM compared using the ISO form).

## 5. Validation

The private validation suite replays all 216 component × failure-mode
rows of the reference workbook and reproduces its λ_item, Σdu, Σdd,
Σsu_latent, SPFM and simplified LFM at ≤1e-12 relative. The workbook
computes no ISO-form LFM; `lfm_iso` is covered by unit tests on Eq. C.6
directly. In this repository the metrics are exercised end to end by the
`phase4` and `example_ldo_led` tests.
