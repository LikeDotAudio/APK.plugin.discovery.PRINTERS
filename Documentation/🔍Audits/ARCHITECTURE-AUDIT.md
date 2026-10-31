# 🔍 Architecture audit — PLUGIN.PRINTERS (2026-10-30)

Audited against the APK.audio multi-repo architecture standard: coupling, boundaries, duplication, contracts.
← [Audits](INDEX.md) · Improvements: [🛣Roadmap/IMPROVEMENTS.md](../%F0%9F%9B%A3Roadmap/IMPROVEMENTS.md)

## Bounded context
Network printer discovery over mDNS (Bonjour Printing Spec: IPP, IPPS, IPP-TLS, LPD, raw 9100, HTTP), merged to one row per printer by TXT `UUID`, published to the bus with a device panel. Rust, ~900 lines (`browse.rs` mDNS adapter, pure `merge.rs` and `publish.rs`, `lib.rs` wiring, `self_test.rs`, 1-line bin) plus `gui/manifest.json` and `gui/printers/printers.json`. Whole repo read.

## Context map
| Talks to | How (topic / endpoint / file / import) | Relationship |
|---|---|---|
| APK.plugin.SDK | `apk-plugin-runner`, `apkaudio-contracts` at `sdk-v0.5`; `main!(token = "printers", …, panels = [printers])` | Customer of a versioned Shared Kernel |
| LIB.MAC_LOOKUP | `apkaudio-maclookup` pinned by `rev` | Customer |
| Bus | retained attributes under `APK.audio/System/Protocols/printers/Device/{uuid}/…` (`publish.rs` `device_prefix`) + presence document via `apk_plugin_runner::presence`; panel from `gui/` | Published Language |
| PROTOCOL.discovery.NMOS bridge | reads the presence document  | downstream Customer |
| DISCOVERY.Engine | compose `extends: ../../../DISCOVERY.Engine/Docker/plugin-base.yml`; built in the Engine image | Customer, by sibling path |

## Scorecard
| Category | Score (0–3) | Finding |
|---|---|---|
| Coupling & Cohesion | 3 | Code depends only on pinned crates; the compose `extends` and shared engine image are the house plugin pattern (kept by design); volumes by `include:`. |
| Boundary Integrity | 3 | The mDNS crate is confined to `browse.rs`; merge and publisher are pure; the bus is the runner's `Session` + `unkept`. |
| Duplication Control | 3 | No local MQTT block or publish helpers; contracts' `sanitize_segment`, `Sighting`, `presence`. |
| Testing & Contracts | 3 | 20 tests incl. the merge, the full topic set, `nothing_this_agent_publishes_is_kept`, and the panel contract test; SDK CI at `@sdk-v0.5`. |
| Change management | 2 | Deps pinned; the panel and attribute set carry no version of their own (the panel test holds them together). |
Score key: 3 meets the standard · 2 minor gaps · 1 significant gaps · 0 absent / violated.

## Findings
1. **Good — identity by UUID, not address.** Six announcements per printer are merged by the TXT `UUID` (`merge.rs` `Fleet`); DHCP changes do not create new devices.
2. **Good — absent is not false.** Capability flags decode to Yes/No/`?` (`flags_distinguish_false_from_absent`), so the bus never asserts an unknown.
3. **Good — panel on the bus per house rule.** `gui/manifest.json` + `gui/printers/printers.json` declared in `main!(… panels = [printers])`, held to the published leaves by `the_panel_parses_and_binds_only_published_leaves`.
4. **Good — adapter seam.** `browse.rs` → `merge.rs` → `publish.rs`, each tested on its own.
5. **Open — Needs owner: LIB.MAC_LOOKUP tag.** `apkaudio-maclookup` is pinned by `rev = 7ba39dd…`; repin to `tag = "maclookup-v0.2.0"` once the owner pushes LIB.MAC_LOOKUP and publishes the tag (W03 handoff).
