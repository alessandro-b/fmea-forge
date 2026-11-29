# Reference material

This directory ships only the example mission profile used by the test
suite ([`mission-profile-example.yaml`](mission-profile-example.yaml), a
fictional industrial monitoring gateway).

The material the engine was validated against — working copies of the
FIDES 2009 Guide, golden cases computed with the FIDES reference
implementation, and third-party worked examples — is licensed content
and is not part of this repository. The engine reproduces those golden
cases at machine precision (relative error ~3e-16, full-board totals
exact to the last digit); that validation suite is run privately.

To use the engine you need your own copy of the FIDES 2009 Guide: the
BOM columns and catalogue codes (`ECRE_06`, `ECIC_28`, …) follow its
appendices.
