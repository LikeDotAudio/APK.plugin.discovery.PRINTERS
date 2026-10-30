# Principles PLUGIN.PRINTERS keeps

Each rule is pointed at the code that keeps it; where the code bends one, it says so. Ecosystem
rules live in the root: [Refusal over fabrication](../../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Refusal%20over%20fabrication.md),
[Doctrine](../../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Doctrine.md).

← [Philosophy](INDEX.md) · [Repo README](../../README.md)

| Principle | Kept by |
|---|---|
| **One printer, one row.** The six Bonjour service types a printer answers on are merged by the TXT `UUID` into one record; the services become a `transports` column. | `PRINTER_SERVICES`, [`SRC/src/lib.rs:54`](../../SRC/src/lib.rs); the `printers` map keyed by UUID in `run_browse_agent` (`:187`). |
| **Identity survives a DHCP change.** Presence is keyed on the UUID (as the sighting's serial), never the address. | `.serial(&uuid)` in the sighting, `run_browse_agent`. |
| **Absent is not false.** A capability flag the printer did not advertise is `?`, never `No`. | `flag`, `SRC/src/lib.rs:140`; test `flags_distinguish_false_from_absent`. |
| **A generic service does not identify a printer.** A host seen only over `_http._tcp` (no `UUID` in TXT) is skipped. | the `let Some(uuid) = …` guard in `run_browse_agent`. |
| **Merge fills gaps, never blanks.** A thinner TXT record (`_pdl-datastream`) cannot strip what `_ipp` already reported. | the TXT merge (`entry(k).or_insert(v)`) in `run_browse_agent`. |
| **Nothing is kept; stopping is the retraction.** Every publish is QoS 0, retain clear, through one helper; the whole picture is restated every 30 s for late subscribers. | `say`, `SRC/src/lib.rs:78`; `RESTATE` (`:72`); test `nothing_this_agent_publishes_is_kept`. |
| **Gone means unsaid.** When the last transport of a printer is removed it is said gone to presence and its topics leave the restate set. | `forget`, `SRC/src/lib.rs:88`; the `ServiceRemoved` branch; test `forget_drops_only_that_printers_fields`. |
| **Look, never touch.** It listens to mDNS and asks no printer anything; no job is submitted. | crate header, [`SRC/src/lib.rs`](../../SRC/src/lib.rs). |

## Where the code bends a rule

* **Topic key is the friendly name, not the identity.** The device topic is
  `…/printers/Device/{sanitized ty}`: two printers announcing the same `ty` share one topic, and
  forgetting one forgets that topic for both. Presence is keyed correctly (UUID).
* **Stall watchdog.** `run_browse_agent` does not call `apk_plugin_runner::tick()`; a wedged loop is
  not detected (only a return is an exit).
* **Unreachable is dead** holds only through mDNS: presence is departures-only
  (`presence_inactive_after_s = 0` in [`SRC/config.ini`](../../SRC/config.ini)), so a printer that drops
  off without a goodbye stays present until its records expire in mdns-sd.
