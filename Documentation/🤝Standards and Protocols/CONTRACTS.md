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

## Published values

| Key | Value | Kept by |
|---|---|---|
| `printer`, `manufacturer`, `model` | TXT `ty` or service name; `usb_MFG` or `Unknown`; `usb_MDL`, `ty` or `Unknown` | `SRC/src/publish.rs:120`, `:125`, `:131` |
| `transports` | comma list of `ipp`, `ipps`, `ipp-tls`, `lpd`, `raw9100`, `http` | `SRC/src/browse.rs:20` |
| `languages` | `PDF`, `PostScript`, `PCL`, `AirPrint(URF)`, `PWG-raster`, `JPEG`, `PNG`, else `-` | `SRC/src/publish.rs:96` |
| `addresses`, `mac`, `vendor` | IPv4 only; MAC and vendor from the MAC lookup | `SRC/src/merge.rs:85`, `SRC/src/publish.rs:151` |
| `status`, `last_online` | `identified`; the shared online-now value | `SRC/src/publish.rs:155` |

The topic set is restated every `restate_s` (`SRC/src/lib.rs:148`). A printer is gone when its last service record is removed (`SRC/src/merge.rs:67`); the sighting is withdrawn, and the values are not cleared because they are not retained.

## Sighting

Source `printer`, key the first address, class `Printer`, maker and model, serial = TXT `UUID`, status `Identified`, `raw_idn` = the `pdl` string (`SRC/src/publish.rs:166`).

## Panel manifest

`gui/manifest.json`: family `printers`, `tab` `9_Printers`, `tree` `7_Device_Consoles`, `device_depth` 1, `bim.part` `protocol/printers`, `bim.models` maps a model slug to a BIM record.

## Container and build

| Item | Contract | Kept by |
|---|---|---|
| Compose | project `apk-audio`, service `printers`, container `Plugin-PRINTERS`, profile `discovery`, extends `plugin-host` | `Docker/docker-compose.yml` |
| Labels | `audio.apk.raise`, `audio.apk.serves`, `audio.apk.purpose` (with `.what`, `.why`), `audio.apk.endpoint.1` (`tcp://127.0.0.1:631`) | `Docker/docker-compose.yml` |
| From `plugin-host` | host network, all capabilities dropped, read-only root, `/tmp` tmpfs, volumes `apk-audio-logs` on `/logs` and `apk-audio-mac-lookup-cache` on `/var/lib/apkaudio/mac`, healthcheck `apk-plugin-health` | `DISCOVERY.Engine/Docker/plugin-base.yml` |
| Environment from `plugin-host` | `MQTT_HOST` (from `APK_BAREMETAL_MQTT_HOST`, default `127.0.0.1`), `MQTT_PORT` (from `APK_BAREMETAL_MQTT_PORT`, default `1883`), `APK_MQTT_USERNAME`, `APK_MQTT_PASSWORD`, `APK_NODE`, `APK_IMAGE_REV` | `DISCOVERY.Engine/Docker/plugin-base.yml` |
| CI | reusable workflow `APK.plugin.SDK/.github/workflows/plugin-ci.yml@sdk-v2.5` | `.github/workflows/ci.yml` |

## Self-test checks

Names in the report, kept by `SRC/src/self_test.rs`: `landing_spots_build`, `config_section_still_names_this_module`, `pdl_is_summarised`, `an_absent_flag_is_not_a_true_one`. The exported entry is `self_test_json(depth_word)`.

## Log lines and problem records (shared runner)

| Topic | Retained | Content | Kept by (engine tree) |
|---|---|---|---|
| `APK.audio/System/Log/printers/{level}` | no | contract `LogLine` | `DISCOVERY.Engine/SRC/RUNNER/src/report.rs:5`, `:273` |
| `APK.audio/System/Problems/printers/{key}` | yes, cleared when the fault ends | contract `ProblemRecord` | `DISCOVERY.Engine/SRC/RUNNER/src/report.rs:177`, `:185` |

## Audit coverage

Line-by-line contract audit. Blank lines, punctuation-only lines, comment lines, Rust `use` lines and `#[cfg(test)]` modules were filtered out before reading; their contents are not audited.

Read: `Docker/docker-compose.yml`, `.github/workflows/ci.yml`, `SRC/Cargo.toml`, `SRC/agent.toml`, `SRC/config.ini`, `SRC/gui/manifest.json`, `SRC/src/bin/apk-printers.rs`, `browse.rs`, `lib.rs`, `merge.rs`, `publish.rs`, `self_test.rs`.

Not read: the panel template `SRC/gui/printers/printers.json`, `README.md` and other `Documentation/` pages, lock files, pictures, `.gitignore`.

The runner line references under `DISCOVERY.Engine/SRC/RUNNER/` belong to another repository. Only those lines and their neighbours were checked, not that whole source.

*Part of APK.audio. MIT Licence.*
