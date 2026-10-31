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
| [`SRC/src/lib.rs`](../../SRC/src/lib.rs) | `run_browse_agent`, the TXT decoders `flag` and `summarise_pdl`, `say` / `restate` / `forget` |
| [`SRC/src/self_test.rs`](../../SRC/src/self_test.rs) | the self test the runner serves on `outgoing/selftest_run` |
| [`SRC/config.ini`](../../SRC/config.ini) | `[printers]`: `enabled` and the presence pair (`presence_protocols = printer`, departures only) |
| [`SRC/gui/`](../../SRC/gui/manifest.json) | the `printers` console family and its panel |

## Data flow

1. **Browse.** One mdns-sd `ServiceDaemon` browses the six `PRINTER_SERVICES`; a thread per type
   forwards `(transport, event)` into one channel.
2. **Merge.** A `ServiceResolved` with a TXT `UUID` is merged into the `Printer` for that UUID:
   transports and IPv4 addresses accumulate, TXT keys fill gaps. `announced` maps each instance's full
   name to its UUID so a removal (which carries only the name) can be traced back.
3. **Say.** The 18 `DEVICE_KEYS` are computed (manufacturer from `usb_MFG`, model from
   `usb_MDL`/`ty`, flags, `pdl` summary, MAC and vendor via `LIB.MAC_LOOKUP` from a SLAAC IPv6
   address) and each is published unretained; the values also go into `published`, keyed by topic.
   `apk_plugin_runner::presence::seen` keeps the retained presence document.
4. **Restate.** Every `restate_s` (30 s, `config.ini`, read by `Settings::from_ini`) the whole `published` map is said again, so a subscriber that
   arrives later sees every printer.
5. **Depart.** When the last instance of a UUID is removed, presence is told `gone`, and `forget`
   drops the printer's topics from `published`, so it is not restated again.

The runner owns the retained `config`, `incoming/state`, `incoming/api`, the self test and the
presence tracker.
