# PLUGIN.PRINTERS operator manual

← [Manual and Artifacts](INDEX.md) · [Wiki home](../README.md) · [Repo README](../../README.md)

This manual is in ASD-STE100 Simplified Technical English.

## Purpose

This plugin lists the network printers. One printer gives one row, even when it advertises six services. The plugin does not print and does not change a printer.

## Before you start

- The broker must run on the node.
- The printer must use Bonjour (AirPrint, Mopria or IPP Everywhere).
- The node and the printer must be on the same network segment.

## Start the plugin

1. Open a terminal in the APK.audio monorepo.
2. Start the container:

```sh
COMPOSE_PROFILES=discovery docker compose -f 'PODS/POD.THICK/PLUGINS/PLUGIN.PRINTERS/Docker/docker-compose.yml' up -d --build
```

3. Subscribe to `APK.audio/System/Protocols/printers/Device/+/+`.
4. Wait up to 30 seconds.

## Screen description

Each printer presents its own panel. The panel shows fields only. It has no controls.

![Shipped printer panel template](../%F0%9F%93%B8Shots/panel.png)

The picture shows the shipped template with no printer. The Touch Panel Builder draws it.

## Operate

1. Read `transports` to see how you can print: `ipp`, `ipps`, `ipp-tls`, `lpd`, `raw9100` or `http`.
2. Read `color`, `duplex`, `scan` and `fax`. The value `?` means that the printer did not tell.
3. Read `languages` to see the page languages.
4. Open `admin_url` to change the printer settings.

## Troubleshooting

| Problem | Cause | Action |
|---|---|---|
| A printer is missing | Its announcement has no `UUID` | Turn on Bonjour or AirPrint on the printer |
| `mac` and `vendor` show `-` | The plugin keeps IPv4 addresses only (see Limits) | Read the vendor from the model |
| A field shows `?` | The printer did not advertise the flag | No action is necessary |
| A printer stays after power off | The goodbye message did not arrive | Wait for the mDNS record to expire |
| The agent stops at start | `restate_s` is missing or wrong | Read the log and correct `config.ini` |

## Limits

- The plugin only listens to mDNS.
- The plugin keeps IPv4 addresses only. The MAC lookup needs an IPv6 address, so `mac` and `vendor` stay `-`.
- The messages are not retained.

*Part of APK.audio. MIT Licence.*
