# PLUGIN.PRINTERS architecture

How to use it, and how it works inside. Every topic key is listed in the [repo README](../../README.md).

← [Manual and Artifacts](INDEX.md)

## Use

```sh
# from PODS/POD.THICK/DISCOVERY.Engine/SRC (the cargo workspace)
cargo test -p apkaudio-printers
COMPOSE_PROFILES=discovery docker compose -f PODS/POD.THICK/PLUGINS/PLUGIN.PRINTERS/Docker/docker-compose.yml up -d --build
```

`apk-printers` takes no arguments; the broker is `MQTT_HOST` / `MQTT_PORT`. Read printers at
`APK.audio/System/Protocols/printers/Device/+/+` (within 30 s of subscribing) and their liveness at
`APK.audio/Discovery/printer/+`.

## Entry points

| File | What |
|---|---|
| [`SRC/src/bin/apk-printers.rs`](../../SRC/src/bin/apk-printers.rs) | `apk_plugin_runner::main!(token = "printers", run = [run_browse_agent])` |
| [`SRC/src/browse.rs`](../../SRC/src/browse.rs) | **the mDNS adapter** — the only file naming the mDNS crate; `PRINTER_SERVICES`, one browse per type, plain `Announcement`s on one channel |
| [`SRC/src/merge.rs`](../../SRC/src/merge.rs) | **pure merge** — `Fleet`/`Printer`: announcements joined on TXT `UUID`, departures when the last transport goes; tested without a network |
| [`SRC/src/publish.rs`](../../SRC/src/publish.rs) | **pure publisher** — `DEVICE_KEYS`, `device_prefix`, `fields` (Printer → topic/value), `sighting`, `forget`, the TXT decoders `flag` and `summarise_pdl`; the panel contract test |
| [`SRC/src/lib.rs`](../../SRC/src/lib.rs) | `run_browse_agent` — wiring: the runner's `Session`, `unkept::{say, restate}`, presence, the restate clock |
| [`SRC/src/self_test.rs`](../../SRC/src/self_test.rs) | the self test the runner serves on `outgoing/selftest_run` |
| [`SRC/config.ini`](../../SRC/config.ini) | `[printers]`: `enabled`, `restate_s`, the presence pair (`presence_protocols = printer`, departures only) and `panels_expire_after_s` |
| [`SRC/gui/`](../../SRC/gui/manifest.json) | the `printers` console family and its panel |

## Data flow

1. **Browse** (`browse.rs`). One mDNS daemon browses the six `PRINTER_SERVICES`; a thread per type
   translates each event into a plain `Announcement` on one channel.
2. **Merge** (`merge.rs`). A resolved announcement with a TXT `UUID` is merged into the `Printer` for that UUID:
   transports and IPv4 addresses accumulate, TXT keys fill gaps. `announced` maps each instance's full
   name to its UUID so a removal (which carries only the name) can be traced back.
3. **Say** (`publish.rs` → `lib.rs`). The 18 `DEVICE_KEYS` are computed by `publish::fields` (manufacturer from `usb_MFG`, model from
   `usb_MDL`/`ty`, flags, `pdl` summary, MAC and vendor via `LIB.MAC_LOOKUP` from a SLAAC IPv6
   address; the merge keeps IPv4 addresses only, so both fields are `-` today) and each is said unretained through `unkept::say`; the values also go into `published`, keyed by topic.
   `apk_plugin_runner::presence::seen` keeps the retained presence document.
4. **Restate.** Every `restate_s` (30 s, `config.ini`, read by `Settings::from_ini`) the whole `published` map is said again, so a subscriber that
   arrives later sees every printer.
5. **Depart.** When the last instance of a UUID is removed, presence is told `gone`, and `forget`
   drops the printer's topics from `published`, so it is not restated again.

The runner owns the retained `config`, `incoming/state`, `incoming/api`, the self test and the
presence tracker.
