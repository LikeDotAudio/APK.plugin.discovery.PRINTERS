# PLUGIN.PRINTERS delivery

← [Publishing](INDEX.md) · [Repo README](../../README.md)

## Built and tested

The crate `apkaudio-printers` (`SRC/`) is a member of the plugin workspace
`PODS/POD.THICK/DISCOVERY.Engine/SRC`: `cargo test -p apkaudio-printers` there. The binary `apk-printers` is
compiled with every other plugin into the shared image `apk-plugins:local` by
[`DISCOVERY.Engine/Docker/Dockerfile`](../../../../DISCOVERY.Engine/Docker/Dockerfile) (target
`plugins`; the build context is the APK.audio repo root). This repo has no Dockerfile.

## Shipped

As the container `Plugin-PRINTERS` from [`Docker/docker-compose.yml`](../../Docker/docker-compose.yml):
service `printers`, profile `discovery`, host network (mDNS does not cross a bridge), `extends: plugin-host` in
[`plugin-base.yml`](../../../../DISCOVERY.Engine/Docker/plugin-base.yml) (image, `cap_drop: [ALL]`,
read-only root, broker variables, log and OUI-cache volumes, the runner's healthcheck).
`DISCOVERY.Engine/Docker/docker-compose.yml` `include:`s this file into the compose project
`apk-audio`, so it starts with the other plugins on a node whose role list names `discovery`.

It lands on the node's broker, under `APK.audio/System/Protocols/printers/…` (unretained, restated every 30 s) and `APK.audio/Discovery/printer/…` (presence, retained), and in the dashboards as the `printers` console family. There is no live URL. The repository
(https://github.com/LikeDotAudio/APK.plugin.discovery.PRINTERS.git) is pushed with every other submodule by `.apk.scripts/deploy_all.py` at the APK.audio
root.

## Not automated

* CI: `.github/workflows/ci.yml` runs the SDK's `plugin-ci.yml@sdk-v0.9` — red on GitHub until the repository secret `APK_DEPS_TOKEN` is set (the crate links the private LIB.MAC_LOOKUP (`maclookup-v0.3.0`); the 2026-10-31 run fails `cargo test` at `could not read Username`) — needs owner. A standalone build is green locally (last bullet); in the monorepo the engine `[patch]` resolves the same names to the checkout.
* No release artefact or version: the image is built locally on each node (`up -d --build`).

## Delivered from the 2026-10-30 audit

PLUGIN.PRINTERS is one agent of the shared plugin image (`apk-plugins:local`, DISCOVERY.Engine workspace member), running as `Plugin-PRINTERS` with the `printers` console family.

- **mDNS adapter split from a pure publisher** — `src/browse.rs` (the only file naming the mDNS crate; `Announcement`s), `src/merge.rs` (pure `Fleet`: merge by UUID, departures), `src/publish.rs` (pure `Printer` → topic/value map, sighting, decoders); `lib.rs` is wiring. New tests `six_announcements_merge_into_one_printer`, `an_announcement_without_a_uuid_is_ignored`, `a_printer_leaves_with_its_last_transport`, `a_printer_is_its_eighteen_leaves_under_its_uuid`, `the_sighting_and_its_departure_name_one_id`, `only_the_browse_adapter_names_the_mdns_crate`. Verified: `cd PODS/POD.THICK/DISCOVERY.Engine/SRC && cargo test -p apkaudio-printers` — 20 pass.
- **Shared SDK bus client** — the local rumqttc/credentials/backoff block and `say`/`restate` are replaced by `apk_plugin_runner::session::Session::new("printers", "browse")` and `unkept::{say, restate}`.
- **Panel validation test** — `the_panel_parses_and_binds_only_published_leaves` runs `gui/printers/printers.json` through the runner's `panels::parse_template` against `gui/manifest.json` and holds every `device_state`/`${field}` to `DEVICE_KEYS` (serde_json added as a dev-dependency for it).
- **CI pinned** — `plugin-ci.yml@sdk-v0.5` (since re-pinned to `sdk-v0.7`).
- **Compose** — copied volume block replaced by `include:` of the engine's `plugin-volumes.yml` (`docker compose config` byte-identical). The sibling-path `extends:` and the shared engine image: Kept by design — the house plugin pattern, recorded in PRINCIPLES.
- **LIB.MAC_LOOKUP pinned by tag** — `apkaudio-maclookup` moved from `rev = "7ba39dd…"` to `tag = "maclookup-v0.2.0"` (published 2026-10-31), so a standalone build gets the shared multi-writer cache and the typed `Mac`; the workspace keeps resolving it through the engine `[patch]`. Verified: workspace `cargo test -p` and a standalone clean copy (no local `[patch]`, tags fetched from GitHub) both pass.
- **SDK pins at `sdk-v0.7`** — runner, contracts and `plugin-ci.yml` (the peer session's re-pin, carried in this commit). Verified 2026-10-31: `git archive HEAD` alone, `cargo test --all-targets` against GitHub — 20 pass; plugin-ci's compose step reproduced (`plugin-base.yml` + `plugin-volumes.yml` from `sdk-v0.7`, `docker compose config -q`) passes. On GitHub the CI is red on GitHub until the repository secret `APK_DEPS_TOKEN` is set (the crate links the private LIB.MAC_LOOKUP (`maclookup-v0.2.0`); the 2026-10-31 run fails `cargo test` at `could not read Username`) — needs owner.
- **SDK `sdk-v0.9`** (PLAN-3432.01) — `SRC/Cargo.toml` takes the SDK at `tag = "sdk-v0.9"`; `.github/workflows/ci.yml` calls `plugin-ci.yml@sdk-v0.9`; LIB.MAC_LOOKUP at `maclookup-v0.3.0` (each released on `sdk-v0.9`). Verified 2026-10-31: the tree alone (`git archive`, no `.cargo` patch) against GitHub, `cargo test --workspace --locked` in `SRC` — 20 pass; one `apkaudio-contracts` in the lock.

## Delivered 2026-11-11 – 2026-11-12

From this repository's own commits (the commit message is the record):

- pin sdk-v2.4 and the providers re-released on it (ROAD-3731: contracts 2.4.0 published) (`aa21098`)
- ROAD-3731: error/warn prints go through apk_plugin_runner::elog! (4 lines) so they reach System/Log/<token>/<level> (`2a4ab14`)

## Releases
- **Released `2.0.0`, tag `v2.0.0`** (2026-11-01, ROAD-3452, the owner's V2) — on `sdk-v2.0` (contracts 2.0.0); every manifest says 2.0.0; GitHub release `v2.0.0`.
