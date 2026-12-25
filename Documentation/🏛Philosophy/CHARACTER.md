# The character of PLUGIN.PRINTERS

← [Philosophy](INDEX.md) · [Wiki home](../README.md) · [Repo README](../../README.md)

## What it cares about

It cares that one printer is one row. It cares that a table does not lie.

## Its voice

"They are one printer with six ways in" (`SRC/src/lib.rs:24`). The rule for flags is: absent is not the same as false, "and guessing would make the table lie" (`SRC/src/lib.rs:39`).

The log says only what changed: one line for each printer, even when it resolves on six services in a few milliseconds (`SRC/src/lib.rs:134`).

## Odd choices, and the scars behind them

- **UUID, not name.** Two printers of one model announce the same `ty`, so the topic uses the UUID (`SRC/src/publish.rs:71`).
- **A thin record never blanks a rich one.** `_pdl-datastream` carries less than `_ipp` (`SRC/src/merge.rs:86`).
- **The restate timer is the only reason a printer is on the bus.** mDNS resolves a settled printer again only when its record changes (`SRC/src/lib.rs:68`).
- **`application/octet-stream` is dropped** because every printer claims it (`SRC/src/publish.rs:95`).

*Part of APK.audio. MIT Licence.*
