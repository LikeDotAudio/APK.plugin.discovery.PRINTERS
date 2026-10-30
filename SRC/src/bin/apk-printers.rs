// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! `apk-printers` — Printer discovery as its own container (PLAN-3316.01).

//!
//! `panels = [printers]`: every printer presents its own panel, retained at
//! `APK.audio/System/Gui/Panels/printers-<uuid>` (`device_depth: 1`).

apk_plugin_runner::main!(token = "printers", lib = apkaudio_printers, run = [run_browse_agent], panels = [printers]);
