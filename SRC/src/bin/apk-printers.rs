// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! `apk-printers` — Printer discovery as its own container (PLAN-3316.01).

//!
//! `panels = [printers]`: every printer presents its own panel, retained at
//! `APK.audio/System/Gui/Panels/printers-<uuid>` (`device_depth: 1`).
//!
//! `manifest = "agent.toml"` (ROAD-3478): the manifest is compiled in, and the
//! runner serves `GET /status` / `GET /telemetry` on 127.0.0.1:8211 — `running`
//! until a printer service first resolves, `serving` after.

apk_plugin_runner::main!(token = "printers", lib = apkaudio_printers, run = [run_browse_agent], panels = [printers], manifest = "agent.toml");
