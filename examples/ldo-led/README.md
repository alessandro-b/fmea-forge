# LDO + status LEDs — minimal worked example

The smallest end-to-end walkthrough of the tool: a 3.3 V LDO regulator
with a green "power OK" LED and a red "error" LED.

```
        +--------+          3.3 V
 5V in--| U1 LDO |--+---------+-------- to the load
   |    +--------+  |         |
  C1               C2        R1      R2 (error signal)
   |                |         |       |
  GND              GND       D1      D2
                            green    red
```

| Ref | Part | FIDES coding |
|-----|------|--------------|
| U1  | LDO regulator, SOIC-8 | `ECIC` / case `ECIC_28` / die `ECIC_58` (analogue), 15 °C rise |
| C1, C2 | Ceramic capacitors | `ECCC_03`, v_ratio 0.25 / 0.33 |
| R1, R2 | LED series resistors | `ECRE_06`, p_ratio 0.10 |
| D1, D2 | SMD chip LEDs | `ECLE_03` / colour die `ECLE_16` |

The mission profile (`profile.yaml`) is two phases — 6000 h operating at
40 °C in a cabinet, 2760 h dormant — with imposed Π_application and
Π_ruggedising. The FMEA (`fmea.yaml`) has two blocks (Regulation,
Indication), three functions, four failure modes and nine causes whose
shares come from the reference catalogue (`fmea-forge fmea modes`).
Severities and detections are example judgments, not company rules.

## Run it

```
fmea-forge project init   --db ldo.db --name "LDO + status LEDs demo"
fmea-forge project import --db ldo.db --profile examples/ldo-led/profile.yaml ^
                          --bom examples/ldo-led/bom.csv --fmea examples/ldo-led/fmea.yaml
fmea-forge fmea compute   --db ldo.db
fmea-forge ui             --db ldo.db
```

Expected output (bit-for-bit with the pinned toolchain):

```
λ computed for 7 components; λ system = 49.081066 FIT
FMEA: 2 blocks, 3 functions, 4 failure modes, 9 causes
highest RPN 180 on cause 'REG.F1.M2.C1' (λ 24.7164 FIT → O 5)
FMEDA: λ_item 49.0811 FIT (9 entries, unclassified 5.6921 FIT)
SPFM 90.28% | LFM 96.63% (ISO C.6; simplified 96.96%) | PMHF 4.770e-9 /h
ASIL B targets: SPFM ≥90% PASS | LFM ≥60% PASS | PMHF <1e-7/h PASS
```

## What the example is built to show

- The LDO dominates the board (λ ≈ 32 FIT of 49, almost all thermal —
  it is the only part that runs hot). Its improper-output cause carries
  the highest RPN.
- The red error LED is the classic **latent** indication problem: its
  causes get detection 8 because a dead error LED is invisible until an
  error actually occurs — the FMEA makes the case for a power-on lamp
  test. Compare with the green LED's identical hardware at detection 2
  (the operator notices immediately), so the same λ produces a very
  different RPN.
- Same-family parts under different stress: C2 (v_ratio 0.33) computes a
  higher λ than C1 (v_ratio 0.25) from the same subtype code.
- The FMEDA story (safety goal: "the rail shall not leave its window
  undetected", ASIL B): rail loss is safe-detected (de-energised safe
  state), the rail-window supervisor that lights the error LED covers 90%
  of the LDO drift — and the remaining 10% alone puts SPFM at **90.28%**,
  a hair above the ASIL B target of 90%. The error-LED chain appears
  again as the latent (SU) contribution to LFM, and the declared dual
  point pairs exactly those two: the drift fault against the 0.6707 FIT
  of indication chain that would hide it. The "unclassified 5.69 FIT" line
  is the component share not sliced into any cause (e.g. 51% of C1) —
  the tool reports it instead of silently dropping it.

The whole thing can also be rebuilt from scratch in the browser: start
`fmea-forge ui --db new.db`, enter the profile in the **Profile** tab,
upload/paste the BOM in **Inputs**, then use the **Builder** tab to add
the blocks/functions/modes and generate the LED and capacitor causes from
the catalogue shares.
