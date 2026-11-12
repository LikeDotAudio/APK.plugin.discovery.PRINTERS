// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! `apkaudio-printers` — network printer discovery.
//!
//! Printers are the most standardised thing on a typical network. Every modern
//! one implements the **Bonjour Printing Specification** (the basis of AirPrint,
//! Mopria and IPP Everywhere), which means the TXT record is not vendor soup —
//! it is a documented schema this agent can decode into real columns.
//!
//! # The design problem: one printer, six announcements
//!
//! A single Brother HL-L2405W advertises **six** mDNS services:
//!
//! | Service | Port | What it is |
//! |---|---|---|
//! | `_ipp._tcp` | 631 | IPP — the modern default |
//! | `_ipps._tcp` | 443 | IPP over TLS |
//! | `_ipp-tls._tcp` | 631 | IPP with STARTTLS |
//! | `_printer._tcp` | 515 | LPD/LPR — the legacy path |
//! | `_pdl-datastream._tcp` | 9100 | raw socket ("JetDirect") |
//! | `_http._tcp` | 80 | the admin web UI |
//!
//! Listing those as six rows would be technically accurate and practically
//! useless. They are **one printer with six ways in**, so this agent emits one
//! row and turns the service list into a `transports` column — which is the
//! genuinely useful fact, because it tells you how you can actually print to it.
//!
//! Grouping is by **`UUID`** from the TXT record: it is identical across all six
//! announcements, stable across reboots, and survives a DHCP address change.
//! Hostname would break the moment a printer had two interfaces; the friendly
//! name is user-editable.
//!
//! # Capabilities, decoded
//!
//! The spec encodes capabilities as `T`/`F` flags (`Color=F`, `Duplex=F`,
//! `Scan=F`). Those are answerable questions — "can it do colour?" — so they
//! become Yes/No columns rather than being left as a wall of `k=v` text. A
//! printer that does not report a flag shows `?`, never `No`: absent is not the
//! same as false, and guessing would make the table lie.
//!
//! # Layout (audit 2026-10-30)
//!
//! * [`browse`] — the mDNS adapter, the only file naming the mDNS crate;
//!   emits plain [`browse::Announcement`]s.
//! * [`merge`] — pure: six announcements → one [`merge::Printer`] by UUID;
//!   departures when the last transport goes.
//! * [`publish`] — pure: `Printer` → `(topic, value)` leaves and the presence
//!   sighting; the panel contract test lives here.
//! * this file — the agent: the runner's `Session`, `unkept` statements,
//!   presence calls, the restate clock.

pub mod browse;
pub mod merge;
pub mod publish;

pub use publish::{flag, summarise_pdl};

use apk_plugin_runner::session::Session;
use apk_plugin_runner::unkept::{restate, say};
use apkaudio_contracts::presence;
use std::collections::HashMap;
use std::time::Duration;

/// What `config.ini`'s `[printers]` section tunes, read once at start.
///
/// `restate` is how often the whole known picture is restated. Nothing this
/// agent publishes is kept, so this is not a refresh of a stored value —
/// between mDNS events it is the only reason a printer is on the bus. It
/// matters more here than almost anywhere: mdns-sd resolves a printer again
/// only when one of its records CHANGES, so a settled printer may not produce
/// another event for hours. An interval is a tunable, so it lives in
/// `config.ini` (`restate_s`), not in this source (RP-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub restate: Duration,
}

impl Settings {
    /// `[printers] restate_s`, whole seconds above zero. A missing or wrong
    /// key is named, never defaulted: a guessed interval is a silent one.
    pub fn from_ini(text: &str) -> Result<Settings, String> {
        let config = apk_plugin_runner::ini_to_json(text);
        let section = config
            .get(self_test::MODULE)
            .ok_or_else(|| format!("config.ini has no [{}] section", self_test::MODULE))?;
        let raw = section
            .get("restate_s")
            .and_then(|v| v.as_str())
            .ok_or("config.ini declares no restate_s")?;
        let secs: u64 = raw.parse().map_err(|_| format!("restate_s = {raw} is not whole seconds"))?;
        if secs == 0 {
            return Err("restate_s = 0 would restate in a busy loop".into());
        }
        Ok(Settings { restate: Duration::from_secs(secs) })
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Blocking browse loop — run on a dedicated thread. Wiring only.
pub fn run_browse_agent(mqtt_host: &str, mqtt_port: u16) {
    let settings = match Settings::from_ini(self_test::CONFIG_INI) {
        Ok(s) => s,
        Err(why) => {
            // The compiled-in file is wrong: a build defect, said once, loudly.
            apk_plugin_runner::elog!(error, "🛑 [PRINTERS] {why}");
            apk_plugin_runner::loopback::fatal(why);
            return;
        }
    };
    // The runner's one session constructor: credentials, keep-alive, a client
    // id unique per node and process, the paced broker backoff.
    let mqtt_client = Session::new(publish::PROTO, "browse").to(mqtt_host, mqtt_port).capacity(32).spawn_drained();
    let vendors = apkaudio_maclookup::MacVendors::start();

    let browse = match browse::start() {
        Ok(b) => b,
        Err(why) => {
            apk_plugin_runner::elog!(error, "❌ [PRINTERS] {why}");
            apk_plugin_runner::loopback::fatal(why);
            return;
        }
    };
    println!("🚀 [PRINTERS] browsing IPP/IPPS/LPD/raw-9100 (one row per printer, not per service)");

    let mut fleet = merge::Fleet::new();
    // The restate register: every leaf last said, said again on the timer.
    // Unkept, publishing nothing between mDNS events means being invisible —
    // and mdns-sd re-resolves a printer only when a record changes.
    let mut published: HashMap<String, String> = HashMap::new();
    let mut arrived = presence::Presence::new();
    // Last line printed per printer: one printer resolves on six service
    // types in as many milliseconds; the log says only what changed.
    let mut last_logged: HashMap<String, String> = HashMap::new();
    let mut last_restate = std::time::Instant::now();

    loop {
        // THE STALL WATCHDOG (LOOSE-plugins-playstation-printers-ptp): the
        // loop turns at least every restate_s even on a silent network.
        apk_plugin_runner::tick();
        let received = match browse.announcements.recv_timeout(settings.restate) {
            Ok(v) => Some(v),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        if last_restate.elapsed() >= settings.restate {
            last_restate = std::time::Instant::now();
            restate(&mqtt_client, &published);
        }
        let Some(announcement) = received else { continue };

        match fleet.apply(&announcement) {
            merge::Change::Nothing => {}
            merge::Change::Gone(uuid) => {
                println!("   👋 [PRINTERS] {uuid} stopped advertising");
                apk_plugin_runner::presence::gone(&publish::gone_id(&uuid));
                // Gone means unsaid: out of the restate register.
                publish::forget(&mut published, &publish::device_prefix(&uuid));
                arrived.forget(&uuid);
                last_logged.remove(&uuid);
            }
            merge::Change::Updated(uuid) => {
                let Some(p) = fleet.printer(&uuid) else { continue };
                let prefix = publish::device_prefix(&uuid);
                apk_plugin_runner::presence::seen(&publish::sighting(&uuid, p), Some(&prefix));
                let line = format!(
                    "   ✅ [PRINTERS] {} — {} via {}",
                    publish::friendly(p),
                    p.addresses.iter().next().cloned().unwrap_or_else(|| "?".into()),
                    p.transports.iter().cloned().collect::<Vec<_>>().join("/")
                );
                if last_logged.get(&uuid) != Some(&line) {
                    println!("{line}");
                    last_logged.insert(uuid.clone(), line);
                }
                // EVERY field, EVERY resolution — unkept, a skipped write is a
                // value no later subscriber can ever see.
                for (topic, value) in publish::fields(&uuid, p, &vendors, arrived.since(&uuid, now_secs())) {
                    published.insert(topic.clone(), value.clone());
                    say(&mqtt_client, topic, value.into_bytes());
                }
            }
        }
    }
    // Every browse thread has ended: nothing is left to hear.
    apk_plugin_runner::elog!(error, "🛑 [PRINTERS] every mDNS browse ended");
    apk_plugin_runner::loopback::fatal("every mDNS browse ended");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The manifest the binary compiles in parses, declares the loopback port
    /// and lists the keys of config.ini's [printers] it reads (ROAD-3478).
    /// None is unread: `enabled` is read by apk-plugin-runner (module_enabled).
    #[test]
    fn the_compiled_in_manifest_parses_and_reads_every_config_key() {
        let manifest = apkaudio_contracts::embedded_manifest!().expect("agent.toml parses");
        assert_eq!(manifest.name, "printers");
        assert_eq!(manifest.telemetry_port, 8211);
        let config = apk_plugin_runner::ini_to_json(include_str!("../config.ini"));
        let keys: Vec<&str> = config["printers"].as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(manifest.unread_config_keys(keys), Some(0), "every [printers] key is read — `enabled` by the runner (module_enabled)");
    }

    /// The unkept policy, enforced rather than merely documented: no file in
    /// this crate calls `publish` itself — every statement goes through the
    /// runner's `unkept::say`/`restate` (QoS 0, retain clear). The needles
    /// are assembled at runtime so this test does not match itself.
    #[test]
    fn nothing_this_agent_publishes_is_kept() {
        let call = format!(".{}(", "publish");
        for (name, source) in [
            ("lib.rs", include_str!("lib.rs")),
            ("browse.rs", include_str!("browse.rs")),
            ("merge.rs", include_str!("merge.rs")),
            ("publish.rs", include_str!("publish.rs")),
        ] {
            assert_eq!(source.matches(&call).count(), 0, "{name}: publish only through unkept");
            for kept in [format!("At{}Once", "Least"), format!("Exactly{}", "Once")] {
                assert!(!source.contains(&kept), "{name}: {kept} would queue messages for absent subscribers");
            }
        }
    }

    /// The adapter seam: only `browse.rs` names the mDNS library.
    #[test]
    fn only_the_browse_adapter_names_the_mdns_crate() {
        let needle = format!("{}_sd", "mdns");
        for (name, source) in [("lib.rs", include_str!("lib.rs")), ("merge.rs", include_str!("merge.rs")), ("publish.rs", include_str!("publish.rs"))] {
            assert!(!source.contains(&needle), "{name} names the mDNS library");
        }
        assert!(include_str!("browse.rs").contains(&needle));
    }

    /// RP-14: the restate interval is config, and a bad one is named.
    #[test]
    fn the_restate_interval_comes_from_config_ini() {
        assert_eq!(Settings::from_ini(self_test::CONFIG_INI).map(|s| s.restate), Ok(Duration::from_secs(30)));
        assert!(Settings::from_ini("[printers]\n").unwrap_err().contains("restate_s"));
        assert!(Settings::from_ini("[printers]\nrestate_s = soon\n").unwrap_err().contains("restate_s"));
        assert!(Settings::from_ini("[printers]\nrestate_s = 0\n").is_err());
        assert!(Settings::from_ini("[other]\nrestate_s = 30\n").is_err());
    }
}

/// This crate's own self test — what it can prove about itself with nothing
/// plugged in. Reached from the bus through `outgoing/selftest_run`; see
/// `apkaudio_contracts::self_test` for the two inputs and the withdrawal the
/// first of them performs. PLAN-459.01.
pub mod self_test;
