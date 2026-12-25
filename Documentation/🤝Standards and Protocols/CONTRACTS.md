# PLUGIN.PRINTERS contracts

← [Standards and Protocols](INDEX.md) · [Wiki home](../README.md) · [Repo README](../../README.md)

Every contract that this code keeps. The paths are under `SRC/`.

## MQTT topics

| Topic | Direction | Retained | Payload | Kept by |
|---|---|---|---|---|
| `APK.audio/System/Protocols/printers/Device/{uuid}/{key}` | publish | no (QoS 0) | one text value | `SRC/src/publish.rs:73` |

`key` is one of the 18 `DEVICE_KEYS`, from `printer` to `online_since` (`SRC/src/publish.rs:25`). Capability fields are `Yes`, `No` or `?` (`SRC/src/publish.rs:86`). Missing values are `-`.

The plugin subscribes to no topic of its own.

## Input contract: Bonjour printing

The plugin browses `_ipp._tcp`, `_ipps._tcp`, `_ipp-tls._tcp`, `_printer._tcp`, `_pdl-datastream._tcp` and `_http._tcp` (`SRC/src/browse.rs:20`). The merge key is the TXT `UUID`; an announcement without it is dropped (`SRC/src/merge.rs:77`). It reads TXT `ty`, `usb_MFG`, `usb_MDL`, `Color`, `Duplex`, `Scan`, `Fax`, `PaperMax`, `pdl` and `adminurl`.

## Configuration (`config.ini`, `[printers]`)

`raise` = `on-sighting`, `enabled`, `restate_s` 30 (whole seconds above zero, `SRC/src/lib.rs:81`), `presence_protocols` = `printer`, `presence_inactive_after_s` = 0, `panels_expire_after_s` = 120.

## Exported API

`apkaudio-printers` exports `run_browse_agent`, `Settings`, the modules `browse`, `merge`, `publish`, and `flag` and `summarise_pdl`.

## Panel

`gui/manifest.json` and `gui/printers/printers.json`. A test holds every binding of the panel to `DEVICE_KEYS` (`SRC/src/publish.rs:312`).

## Shared runner contracts

The binary is built on `apk-plugin-runner` (the `APK.plugin.SDK` repository). The runner keeps these contracts for this module. The file paths are those of the monorepo engine tree.

| Contract | Value | Kept by |
|---|---|---|
| Broker | `MQTT_HOST`, `MQTT_PORT`, `APK_MQTT_USERNAME`, `APK_MQTT_PASSWORD` | `DISCOVERY.Engine/SRC/RUNNER/src/lib.rs:338`, `DISCOVERY.Engine/SRC/RUNNER/src/session.rs:27` |
| Config, retained | `APK.audio/System/Protocols/printers/config` (`config.ini` as JSON), `/status` = `online`, `/host` on a broker that the bench owns | `DISCOVERY.Engine/SRC/RUNNER/src/wire.rs:181` |
| Last will, retained | `APK.audio/System/Protocols/printers/incoming/state` = `unavailable` | `DISCOVERY.Engine/SRC/RUNNER/src/wire.rs:36` |
| Tick | `APK.audio/System/Protocols/printers/incoming/telemetry` with `uptime_s`, `pid`, `last_tick_age_s` | `DISCOVERY.Engine/SRC/RUNNER/src/wire.rs:68` |
| API description, retained | `APK.audio/System/Protocols/printers/incoming/api`; `APK.audio/System/Protocols/printers/outgoing/api_get` asks for it again | `DISCOVERY.Engine/SRC/RUNNER/src/api.rs:5` |
| Self test | `APK.audio/System/Protocols/printers/outgoing/selftest` and `/outgoing/selftest_run`; the result comes back in `incoming/` | `DISCOVERY.Engine/SRC/RUNNER/src/wire.rs:337` |
| Config override | `APK_PLUGIN_CONFIG` = a `config.ini` file that replaces the compiled-in one | `DISCOVERY.Engine/SRC/RUNNER/src/group.rs:34` |
| Watchdog and stop | `APK_PLUGIN_STALL_SECS` (default 120), `APK_PLUGIN_DRAIN_SECS` (default 8), `APK_POD` | `DISCOVERY.Engine/SRC/RUNNER/src/lib.rs:370` |
| Command line | no argument runs the agent; `--help` and `--version` print and exit | `DISCOVERY.Engine/SRC/RUNNER/src/lib.rs:365` |
| Disable | `enabled = false`: the process idles and reports "disabled in config" | `DISCOVERY.Engine/SRC/RUNNER/src/lib.rs:434` |
| Loopback telemetry | `GET /status` and `GET /telemetry` on `127.0.0.1:8211`; `APK_TELEMETRY_PORT` moves it, `0` turns it off | `agent.toml` `[telemetry]`, `DISCOVERY.Engine/SRC/RUNNER/src/loopback.rs:53` |
| Presence, retained | `APK.audio/Discovery/…/{deviceId}`: the status of each device | `DISCOVERY.Engine/SRC/RUNNER/src/presence/mod.rs:3` |
| Device panels, retained | `APK.audio/System/Gui/Panels/<key>`, built from `gui/manifest.json` and its template | `DISCOVERY.Engine/SRC/RUNNER/src/panels.rs:92` |

*Part of APK.audio. MIT Licence.*
