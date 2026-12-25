# APK:plugin:PRINTERS

**Documentation:** [Manual](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/MANUAL.md) · [Contracts](Documentation/%F0%9F%A4%9DStandards%20and%20Protocols/CONTRACTS.md) · [Character](Documentation/%F0%9F%8F%9BPhilosophy/CHARACTER.md) · [Development ideas](Documentation/%F0%9F%92%A1Notes%20and%20Ideas/DEVELOPMENT-IDEAS.md)

Printer discovery, one container.

**Wiki:** [Documentation/README.md](Documentation/README.md) — principles, architecture and delivery, each checked against the code.

| | |
|---|---|
| **Recipe** | `Docker/docker-compose.yml` — no Dockerfile: it runs a binary from the shared plugin image built by `PODS/POD.THICK/DISCOVERY.Engine/Docker/Dockerfile`, extending `plugin-host` in `DISCOVERY.Engine/Docker/plugin-base.yml` |
| **Source** | `SRC/` (this repository — https://github.com/LikeDotAudio/APK.plugin.discovery.PRINTERS.git) — crate `apkaudio-printers`, a member of the `DISCOVERY.Engine/SRC` workspace; bin `apk-printers` (`apk_plugin_runner::main!(token = "printers", run = [run_browse_agent])`) |
| **Container** | `Plugin-PRINTERS`, command `apk-printers` |
| **Profile** | `discovery` |
| **Network** | host — mDNS does not cross a bridge |
| **Talks to** | the broker only; it listens to mDNS and asks no printer anything |
| **Bus token** | `printers` |

Was a thread in `workers/discovery.rs`. Moved into its own container by PLAN-3316.01.

## What it does

`run_browse_agent` (`src/lib.rs`) browses the six service types a
Bonjour-Printing printer advertises — `_ipp`, `_ipps`, `_ipp-tls`, `_printer`
(LPD), `_pdl-datastream` (raw 9100) and `_http` — and merges them into **one
row per printer, keyed by the TXT `UUID`**, with the services as a
`transports` column. A host seen only over `_http` is never published. The TXT
schema is decoded into columns; capability flags become `Yes` / `No`, or `?`
when the printer did not say. `mac` and `vendor` come from a SLAAC IPv6 address
through `LIB.MAC_LOOKUP`. **Discovery only**: no job is submitted and no printer
state is changed.

```
APK.audio/System/Protocols/printers/Device/{uuid}/{key}          ← QoS 0, retain clear
  key ∈ printer manufacturer model color duplex scan fax paper_max transports
        languages addresses mac vendor admin_url uuid status last_online online_since
```

## Nothing this agent publishes is kept

Every discovery topic goes out at **QoS 0 with the retain flag clear** — the one
combination MQTT offers that the broker neither stores on the topic, nor queues
for an absent subscriber, nor writes to its persistence file. A discovery
announcement describes what is on the network *now*; retained, it goes on
describing a printer that has been unplugged, and the agent that would correct it need not be running.

**Stopping is the retraction.** The empty-retained-payload deletes this agent
used to publish are gone — there is nothing left to delete.

### The restate timer is load-bearing

mdns-sd re-resolves a printer only when one of its records CHANGES, so a settled printer may produce no event for hours — this agent needs the timer more than most. Publishing only on that event would put the picture on the bus once
and leave it invisible to every subscriber that connected afterwards. So the
full set is restated every **30s** from values already in hand, and the dedupe
that used to skip unchanged attributes is gone: skipping a write is free only
while the broker is holding the last copy of it.

| | |
|---|---|
| A fresh subscriber | has the full picture within 30s |
| A device that leaves | its presence goes inactive and its rows stop within 30s — they leave the restate set (see below) |
| While the agent is down | the tree is **empty** |

Presence (`APK.audio/Discovery/printer/{id}` — protocol `printer`, singular) and the `config.ini` publication stay
retained: both belong to `apk-plugin-runner`, are shared with every plugin, and
presence is what says a device has *gone* rather than merely gone quiet.

`nothing_this_agent_publishes_is_kept` enforces this at the source — one publish
call in the crate, and it is `say`.

**A departed printer leaves the restate set.** When the last of its transports
is removed (`ServiceRemoved`), the agent calls `presence::gone` and `forget()`s
every topic under the printer's prefix from the `published` map that
`restate()` walks (`src/lib.rs`), so its rows stop being said. The prefix is
the printer's Bonjour UUID (`device_prefix`), so two printers of the same model
(same `ty`) get a row each, and a rename keeps the same prefix.

## Configuration

`SRC/config.ini`, `[printers]`: `enabled`, and the presence pair the runner
reads — `presence_protocols = printer`, `presence_inactive_after_s = 0`
(departures only: mdns-sd re-resolves a settled printer only when a record
changes). `service_type` and `domain` are not read by code. The broker is
`MQTT_HOST` / `MQTT_PORT` from the runner, which also publishes the retained
config at `APK.audio/System/Protocols/printers/config`, the `incoming/*` module
topics and the self test (`src/self_test.rs`). `SRC/gui/manifest.json` declares
the `printers` console family (tree `7_Device_Consoles`) and
`SRC/gui/printers/printers.json` is its panel. Each printer presents its own panel (PLAN-3413.01): `apk-printers.rs` names `panels = [printers]`, so apk-plugin-runner binds the template to every printer under `…/printers/Device/<uuid>` (`device_depth: 1`) and keeps it retained at `APK.audio/System/Gui/Panels/printers-<uuid>`, emptied when `last_online` says offline or after `panels_expire_after_s` (120 s) of silence. The "Online since" field reads `online_since`.

## Build, run, test

```sh
# from PODS/POD.THICK/DISCOVERY.Engine/SRC
cargo test -p apkaudio-printers        # 9 tests (2026-10-30)

COMPOSE_PROFILES=discovery docker compose -f PODS/POD.THICK/PLUGINS/PLUGIN.PRINTERS/Docker/docker-compose.yml up -d --build
```

`apk-printers` takes no arguments — `--help` starts the agent against the broker.

## Philosophy

- **One device, one row.** Six announcements are one printer with six ways in;
  the UUID is the identity because it survives reboots, DHCP and a second
  interface, where hostname and friendly name do not (`src/lib.rs` header).
- **Refusal over fabrication.** An unreported capability is `?`, never `No`
  (`flag()`); a host seen only over `_http` is not called a printer.
- **Decode the documented schema** into answerable columns instead of a wall of
  `k=v` (`src/lib.rs`).
- **Nothing is kept.** QoS 0, retain clear, restated every `restate_s` (30 s, `config.ini`), so the bus
  shows only what is on the network now (`say`, `Settings::from_ini`,
  `nothing_this_agent_publishes_is_kept`).
- **Say it once per state.** Seven resolves of one printer log one line
  (`src/lib.rs`).
- **Discovery only** — no job, no state change (`config.ini`, `src/lib.rs`).

---

*© 2026 — Written & Maintained by Anthony P. Kuzub. MIT Licence.*

<!-- wiki:smoke -->
**Smoke test** — ✅ PASS 2/2 since 2026-10-30 12:51 EDT — [results](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/SMOKE.md)
<!-- /wiki:smoke -->
