# 001 — Connectors/PCB/relays/switches: is Π_RH suppressed during operating phases?

Status: RESOLVED (2026-08-24) — literal reading, confirmed numerically.

Guide references: FIDES 2009 Ed. A, p.157 (PCB), p.160 (connectors),
p.149 (relays), p.154 (switches).

## Observation

For the families with a humidity contribution and an explicit note (integrated
circuits p.116, discrete semiconductors p.124, resistors p.132, piezoelectric
p.145, LED p.127, optocouplers p.129, fuses p.134), the Guide states "In an
operating phase: Π_RH = 0" — humidity applies only to non-operating phases.

For connectors (p.160), the PCB (p.157), relays (p.149) and switches (p.154)
the Π_RH cell carries **no such note** — confirmed against the PDF's embedded
text layer for the connectors, and by visual reading for the others.

## Question

Should the engine apply the connector/PCB Π_RH term in ALL phases (literal
reading, no suppression note) or only in non-operating phases (consistency with
the other families)?

## Resolution

The literal reading: for connectors and the PCB, Π_RH applies in **all**
phases, operating included. An independent full-board recomputation
(215 components) reproduces the reference implementation to machine
precision (max rel. 3.7e-16) only with this reading; with the
suppressed-in-operation alternative the connectors and the PCB miss their
humidity contribution by ~43 %. The per-family "operating = 0" notes stay
for the families that carry them.
