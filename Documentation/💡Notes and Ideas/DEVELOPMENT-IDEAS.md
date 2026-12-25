# Development ideas in PLUGIN.PRINTERS

← [Notes and Ideas](INDEX.md) · [Wiki home](../README.md) · [Repo README](../../README.md)

These are directions that the code and its history show. This page holds no to-do list. Roadmap items live only in the monorepo `roadmap.htm`.

## Three pure pieces

The 2026-10-30 audit split the crate into an adapter (`browse`), a pure merge and a pure publisher. The merge and the publisher run in tests with no network.

## MAC from IPv6

The publisher expects a MAC from a SLAAC IPv6 address. The merge now keeps IPv4 addresses only, so the two halves do not meet (`src/merge.rs`, `src/publish.rs`). This is a fact in the code, recorded here for the next reader.

## Capabilities as columns

The `T`/`F` TXT flags become `Yes`, `No` or `?` columns, so a reader can filter printers without reading raw TXT.

*Part of APK.audio. MIT Licence.*
