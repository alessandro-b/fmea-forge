# 003 — Optocouplers: thermal exponent Ea = 0.4 (Guide prints 0.7)

Status: RESOLVED (2026-08-24).

Guide reference: FIDES 2009 Ed. A, p.128-129.

## Observation

The optocoupler chip table (p.128) lists "Activation energy 0.4 eV" for both
chip types, but the printed Π_Thermal formula (p.129) uses the fixed
coefficient 0.7 — the same value as the discrete-semiconductor sheet it was
apparently copied from.

## Resolution

The engine uses **Ea = 0.4** for the optocoupler thermal exponent:

- A phototransistor validation case (SOT23 case) recomputed with Ea = 0.4
  matches the reference implementation exactly on the thermal
  contribution; with 0.7 it would be 56 % higher.
- The reference implementation's own data stores 0.4 per chip type,
  consistent with the table, not with the printed formula.

The p.129 printed formula is treated as a Guide typo; the engine source
cites the chip-table Ea with a pointer to this note.
