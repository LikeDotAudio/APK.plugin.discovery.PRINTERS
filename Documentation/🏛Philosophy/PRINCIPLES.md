# Principles PLUGIN.PRINTERS keeps

Each rule is pointed at the code that keeps it; where the code bends one, it says so. Ecosystem
rules live in the root: [Refusal over fabrication](../../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Refusal%20over%20fabrication.md),
[Doctrine](../../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Doctrine.md).

← [Philosophy](INDEX.md) · [Repo README](../../README.md)

| Principle | Kept by |
|---|---|
| **One printer, one row.** The six Bonjour service types a printer answers on are merged by the TXT `UUID` into one record; the services become a `transports` column. | `PRINTER_SERVICES` in [`SRC/src/browse.rs`](../../SRC/src/browse.rs); `Fleet` keyed by UUID in [`SRC/src/merge.rs`](../../SRC/src/merge.rs); test `six_announcements_merge_into_one_printer`. |
| **Identity survives a DHCP change.** Presence and the device topic are keyed on the UUID (as the sighting's serial and `…/printers/Device/{uuid}`), never the address or the friendly name. | `.serial(&uuid)` in the sighting, `device_prefix`, `run_browse_agent`; test `same_model_printers_get_their_own_prefix`. |
| **Absent is not false.** A capability flag the printer did not advertise is `?`, never `No`. | `flag`, `SRC/src/publish.rs`; test `flags_distinguish_false_from_absent`. |
| **A generic service does not identify a printer.** A host seen only over `_http._tcp` (no `UUID` in TXT) is skipped. | the `let Some(uuid) = …` guard in `run_browse_agent`. |
| **Merge fills gaps, never blanks.** A thinner TXT record (`_pdl-datastream`) cannot strip what `_ipp` already reported. | the TXT merge (`entry(k).or_insert(v)`) in `run_browse_agent`. |
| **Nothing is kept; stopping is the retraction.** Every publish is QoS 0, retain clear, through the runner's `unkept::say`/`restate`; the whole picture is restated every 30 s for late subscribers. | `run_browse_agent`, `SRC/src/lib.rs`; `restate_s` in `config.ini`, read by `Settings::from_ini` ; test `nothing_this_agent_publishes_is_kept` (no `.publish(` in any file). |
| **Gone means unsaid.** When the last transport of a printer is removed it is said gone to presence and its topics leave the restate set. | `Fleet::apply` (`Change::Gone`) and `publish::forget`; tests `a_printer_leaves_with_its_last_transport`, `forget_drops_only_that_printers_fields`. |
| **Look, never touch.** It listens to mDNS and asks no printer anything; no job is submitted. | crate header, [`SRC/src/lib.rs`](../../SRC/src/lib.rs). |

| **The library stays at the edge.** Only `browse.rs` names the mDNS crate; the merge and the publisher are pure and tested without a network. | test `only_the_browse_adapter_names_the_mdns_crate`. |
| **The panel binds only what is said.** Every `device_state` and `${field}` in `gui/printers/printers.json` is a published leaf, and the runner's `panels::parse_template` accepts the file. | test `the_panel_parses_and_binds_only_published_leaves`, `SRC/src/publish.rs`. |
| **One base service, one volume declaration.** The compose `extends:` of `DISCOVERY.Engine/Docker/plugin-base.yml` is deliberate — the house plugin pattern (image, caps, broker env, healthcheck said once); the plugin is built in the engine's shared image. The shared volumes come from the engine's `plugin-volumes.yml` by `include:`. | [`Docker/docker-compose.yml`](../../Docker/docker-compose.yml). |

## Where the code bends a rule

* **Stall watchdog.** `run_browse_agent` calls `apk_plugin_runner::tick()` every turn (at least every
  `restate_s`, 30 s), so a wedged loop is an exit after `APK_PLUGIN_STALL_SECS`.
* **Unreachable is dead** holds only through mDNS: presence is departures-only
  (`presence_inactive_after_s = 0` in [`SRC/config.ini`](../../SRC/config.ini)), so a printer that drops
  off without a goodbye stays present until its records expire in mdns-sd.
