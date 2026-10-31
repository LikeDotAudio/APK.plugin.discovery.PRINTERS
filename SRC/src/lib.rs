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

use mdns_sd::{ServiceDaemon, ServiceEvent};
use std::collections::{BTreeSet, HashMap};
use std::time::Duration;
use apkaudio_contracts::device_publish::Sighting;
use apkaudio_contracts::device_record::DeviceRecordStatus;
use apkaudio_contracts::presence;
use apkaudio_contracts::topics::{self, sanitize_segment};

/// Every service type a Bonjour-compliant printer may advertise.
///
/// `_http._tcp` is included only to catch the admin UI of a printer already
/// known from another service — it is far too generic to identify a printer on
/// its own, so a host seen ONLY over `_http._tcp` is never published here.
const PRINTER_SERVICES: [(&str, &str); 6] = [
    ("_ipp._tcp.local.", "ipp"),
    ("_ipps._tcp.local.", "ipps"),
    ("_ipp-tls._tcp.local.", "ipp-tls"),
    ("_printer._tcp.local.", "lpd"),
    ("_pdl-datastream._tcp.local.", "raw9100"),
    ("_http._tcp.local.", "http"),
];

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

/// The topic root every printer's fields live under, from the contract's
/// `protocols` builder rather than spelled here (RP-07). Both segments are
/// plain literals of this crate, so the contract's refusal is unreachable.
fn device_root() -> String {
    topics::protocols(self_test::MODULE, &["Device"])
        .expect("`printers` and `Device` are plain segments the contract cannot refuse")
}

/// Every publish this agent makes: at most once, never retained, never stored.
///
/// The one combination MQTT offers that the broker neither stores on the topic,
/// nor queues for an absent subscriber, nor writes to its persistence file.
fn say(mqtt_client: &rumqttc::Client, topic: impl Into<String>, payload: impl Into<Vec<u8>>) {
    let _ = mqtt_client.publish(topic.into(), rumqttc::QoS::AtMostOnce, false, payload.into());
}

/// Forget everything said about one printer, so `restate` stops saying it.
///
/// A departed printer's topics must leave the map `restate` walks: left in, the
/// printer is republished every restate (`restate_s`) until the process restarts, long
/// after presence said it was gone. RAVENNA's `fields.retain` is the model.
/// The trailing `/` keeps `…/Device/HP` from also dropping `…/Device/HP_2`.
fn forget(published: &mut HashMap<String, String>, prefix: &str) {
    let under = format!("{prefix}/");
    published.retain(|topic, _| !topic.starts_with(&under));
}

/// The topic prefix one printer's fields live under, keyed by its Bonjour UUID.
///
/// It used to be the sanitized friendly name (TXT `ty`): two printers of the
/// same model announcing the same `ty` then wrote one topic, and forgetting one
/// stopped restating the other. Identity is the serial, never a display name.
fn device_prefix(uuid: &str) -> String {
    // `sanitize_segment` always yields a legal segment, so this cannot refuse.
    topics::protocols(self_test::MODULE, &["Device", &sanitize_segment(uuid)])
        .expect("a sanitized segment is always a topic segment")
}

/// Say every known field again, from values already in hand.
fn restate(mqtt_client: &rumqttc::Client, published: &HashMap<String, String>) {
    for (topic, value) in published {
        say(mqtt_client, topic.clone(), value.clone().into_bytes());
    }
}

const DEVICE_KEYS: [&str; 18] = [
    "printer",
    "manufacturer",
    "model",
    "color",
    "duplex",
    "scan",
    "fax",
    "paper_max",
    "transports",
    "languages",
    "addresses",
    // Neither is advertised. Both are recovered from the SLAAC IPv6 address,
    // which carries the host's MAC in its low 64 bits — `mac` is the address
    // itself, `vendor` is who holds that IEEE block. Blank for a host using
    // privacy addressing, where the interface ID is genuinely random.
    "mac",
    "vendor",
    "admin_url",
    "uuid",
    "status",
    // `-1` while the printer is advertising — see
    // `apkaudio_contracts::presence`.
    "last_online",
    "online_since",
];


fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Decode a Bonjour printing `T`/`F` capability flag.
///
/// Returns `?` when the key is absent. A printer that does not advertise `Scan`
/// might still scan — the spec does not require the flag — so reporting "No"
/// would be asserting something the announcement never said.
pub fn flag(value: Option<&String>) -> &'static str {
    match value.map(|v| v.trim().to_ascii_uppercase()) {
        Some(v) if v == "T" => "Yes",
        Some(v) if v == "F" => "No",
        _ => "?",
    }
}

/// Shorten the `pdl` MIME list into the page description languages that matter.
///
/// Raw `pdl` is unreadable in a table cell:
/// `application/octet-stream,image/urf,image/pwg-raster`. What an operator wants
/// is "does it take PDF / PostScript / raster", so map to short names and drop
/// `application/octet-stream`, which every printer claims and which says nothing.
pub fn summarise_pdl(pdl: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for item in pdl.split(',') {
        let i = item.trim().to_ascii_lowercase();
        let name = match i.as_str() {
            "application/pdf" => "PDF",
            "application/postscript" => "PostScript",
            "application/vnd.hp-pcl" | "application/vnd.hp-pcl5" => "PCL",
            "image/urf" => "AirPrint(URF)",
            "image/pwg-raster" => "PWG-raster",
            "image/jpeg" => "JPEG",
            "image/png" => "PNG",
            "application/octet-stream" => continue, // meaningless: everyone claims it
            "" => continue,
            _ => continue,
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    if out.is_empty() { "-".to_string() } else { out.join(", ") }
}

/// Everything learned about one physical printer, merged across its services.
#[derive(Default, Clone)]
struct Printer {
    name: String,
    txt: HashMap<String, String>,
    transports: BTreeSet<String>,
    addresses: BTreeSet<String>,
}

/// Blocking browse loop — run on a dedicated thread.
pub fn run_browse_agent(mqtt_host: &str, mqtt_port: u16) {
    let settings = match Settings::from_ini(self_test::CONFIG_INI) {
        Ok(s) => s,
        Err(why) => {
            // The compiled-in file is wrong: a build defect, said once, loudly.
            eprintln!("🛑 [PRINTERS] {why}");
            return;
        }
    };
    let mut opts = rumqttc::MqttOptions::new("apkaudio-printers", mqtt_host, mqtt_port);
    opts.set_keep_alive(Duration::from_secs(30));
    if let Some((username, password)) = apkaudio_contracts::broker_auth::credentials() {
        opts.set_credentials(username, password);
    }
    let (mqtt_client, mut connection) = rumqttc::Client::new(opts, 32);
    let vendors = apkaudio_maclookup::MacVendors::start();
    std::thread::spawn(move || {
        apkaudio_contracts::broker_backoff::drain(
            "printers",
            connection.iter(),
            |e| matches!(e, rumqttc::ConnectionError::ConnectionRefused(_)),
            |_| {},
        );
    });

    let mdns = match ServiceDaemon::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("❌ [PRINTERS] could not start mDNS daemon: {e}");
            return;
        }
    };

    let (tx, rx) = std::sync::mpsc::channel::<(String, ServiceEvent)>();
    for (stype, label) in PRINTER_SERVICES {
        match mdns.browse(stype) {
            Ok(receiver) => {
                let tx = tx.clone();
                let label = label.to_string();
                std::thread::spawn(move || {
                    while let Ok(ev) = receiver.recv() {
                        if tx.send((label.clone(), ev)).is_err() {
                            break;
                        }
                    }
                });
            }
            Err(e) => eprintln!("   ⚠️  [PRINTERS] cannot browse {stype}: {e}"),
        }
    }
    drop(tx);

    println!("🚀 [PRINTERS] browsing IPP/IPPS/LPD/raw-9100 (one row per printer, not per service)");

    // Keyed by UUID — the only identifier stable across all six announcements.
    let mut printers: HashMap<String, Printer> = HashMap::new();
    // Last line printed per printer — see the dedupe below.
    let mut last_logged: HashMap<String, String> = HashMap::new();
    // The same "say it once per state" rule the log line already follows, now
    // applied to the topics themselves. One printer answers on seven service
    // types in as many milliseconds and re-announces for as long as it is
    // powered; every one of those used to rewrite all eighteen attributes.
    let mut published: HashMap<String, String> = HashMap::new();
    let mut arrived = presence::Presence::new();
    // The same printers as one document each, on the topic the NMOS bridge
    // reads. The eighteen retained attributes above stay: they are what the
    // Discovered table draws, and they live under `System/Protocols/…`, which
    // `element.rs` classifies as an agent root and will not register. The
    // document is presence (PLAN-3318.01), through `apk_plugin_runner::presence`.
    //
    // DEPARTURES. mdns-sd resolves a printer again only when a record changes,
    // so presence here is departures-only (`config.ini`): a printer goes offline
    // when the LAST of its transports is removed. A removal carries only the
    // instance's full name, so `announced` maps each one back to its UUID.
    let mut announced: HashMap<String, String> = HashMap::new();

    // The restate clock. Unkept, publishing nothing between mDNS events means
    // being invisible rather than being unchanged — and this agent's events are
    // rarer than most, because mdns-sd only re-resolves on a record change.
    let mut last_restate = std::time::Instant::now();

    loop {
        // THE STALL WATCHDOG (LOOSE-plugins-playstation-printers-ptp). The loop
        // turns at least every restate_s even on a silent network, so a loop that
        // wedges without returning is an exit the container restarts
        // (APK_PLUGIN_STALL_SECS).
        apk_plugin_runner::tick();
        let received = match rx.recv_timeout(settings.restate) {
            Ok(v) => Some(v),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };

        if last_restate.elapsed() >= settings.restate {
            last_restate = std::time::Instant::now();
            restate(&mqtt_client, &published);
        }

        let Some((transport, event)) = received else { continue };

        let info = match event {
            ServiceEvent::ServiceResolved(info) => info,
            ServiceEvent::ServiceRemoved(_, fullname) => {
                if let Some(uuid) = announced.remove(&fullname) {
                    if !announced.values().any(|u| *u == uuid) {
                        println!("   👋 [PRINTERS] {uuid} stopped advertising");
                        // Serial is the UUID, so the D2 id follows from it alone.
                        apk_plugin_runner::presence::gone(&Sighting::new("printer", "").serial(&uuid).device_id());
                        // Gone means unsaid: out of the restate map, and out of
                        // the merge, so a return starts from a fresh record.
                        forget(&mut published, &device_prefix(&uuid));
                        printers.remove(&uuid);
                        last_logged.remove(&uuid);
                    }
                }
                continue;
            }
            _ => continue,
        };

        let mut txt: HashMap<String, String> = HashMap::new();
        for prop in info.get_properties().iter() {
            txt.insert(prop.key().to_ascii_lowercase(), prop.val_str().to_string());
        }

        // No UUID means this is not a Bonjour printing announcement — most
        // likely a generic _http._tcp host that happens to be on the network.
        let Some(uuid) = txt.get("uuid").cloned().filter(|u| !u.is_empty()) else {
            continue;
        };

        let fullname = info.get_fullname().to_string();
        announced.insert(fullname.clone(), uuid.clone());
        let name = fullname
            .split_once("._")
            .map(|(s, _)| s.to_string())
            .unwrap_or_else(|| fullname.clone());

        let entry = printers.entry(uuid.clone()).or_default();
        entry.name = name.clone();
        entry.transports.insert(transport.clone());
        for a in info.get_addresses() {
            let s = a.to_string();
            // IPv6 link-local is noise in a table; the v4 address is what people use.
            if s.contains('.') {
                entry.addresses.insert(s);
            }
        }
        // Merge TXT: later services fill gaps but never blank an existing value.
        // `_pdl-datastream` carries a thinner record than `_ipp`, so a naive
        // overwrite would strip capabilities the printer had already reported.
        for (k, v) in txt {
            if v.is_empty() {
                continue;
            }
            entry.txt.entry(k).or_insert(v);
        }

        let p = entry.clone();
        let get = |k: &str| p.txt.get(k).cloned().unwrap_or_default();

        let manufacturer = {
            let m = get("usb_mfg");
            if m.is_empty() { "Unknown".to_string() } else { m }
        };
        let model = {
            let m = get("usb_mdl");
            let ty = get("ty");
            if !m.is_empty() { m } else if !ty.is_empty() { ty } else { "Unknown".into() }
        };
        let friendly = {
            let ty = get("ty");
            if ty.is_empty() { p.name.clone() } else { ty }
        };

        // The same printer as presence.
        //
        // IDENTITY IS THE BONJOUR UUID, which is also what this agent already
        // joins its seven service types on — one printer, one row, however
        // many transports it answers. The class is flat "Printer": it is what
        // `element.rs::KEYWORDS` reads to infer direction, and a printer takes
        // work in whether or not it can also scan.
        let sighting = {
            let addrs: Vec<String> = p.addresses.iter().cloned().collect();
            let mut sighting = Sighting::new(
                "printer",
                addrs.first().map(String::as_str).unwrap_or(&uuid),
            )
            .class("Printer")
            .made_by(&manufacturer, &model)
            .serial(&uuid)
            .notes(&friendly)
            .status(DeviceRecordStatus::Identified);
            let pdl = get("pdl");
            if !pdl.is_empty() {
                sighting = sighting.raw_idn(&pdl);
            }
            sighting
        };
        let prefix = device_prefix(&uuid);
        apk_plugin_runner::presence::seen(&sighting, Some(&prefix));

        let values = [
            friendly.clone(),
            manufacturer,
            model,
            flag(p.txt.get("color")).to_string(),
            flag(p.txt.get("duplex")).to_string(),
            flag(p.txt.get("scan")).to_string(),
            flag(p.txt.get("fax")).to_string(),
            { let pm = get("papermax"); if pm.is_empty() { "-".into() } else { pm } },
            p.transports.iter().cloned().collect::<Vec<_>>().join(", "),
            summarise_pdl(&get("pdl")),
            p.addresses.iter().cloned().collect::<Vec<_>>().join(", "),
            {
                let addrs: Vec<String> = p.addresses.iter().cloned().collect();
                vendors
                    .mac_of_any(addrs.iter().map(String::as_str))
                    .map(|m| m.to_string())
                    .unwrap_or_else(|| "-".to_string())
            },
            {
                let addrs: Vec<String> = p.addresses.iter().cloned().collect();
                vendors
                    .vendor_of_any(addrs.iter().map(String::as_str))
                    .unwrap_or_else(|| "-".to_string())
            },
            { let a = get("adminurl"); if a.is_empty() { "-".into() } else { a } },
            uuid.clone(),
            "identified".to_string(),
            presence::ONLINE_NOW.to_string(),
            arrived.since(&uuid, now_secs()).to_string(),
        ];

        // Say it once per state, not once per announcement.
        //
        // A printer advertises a service type per protocol — ipp, ipps, lpd,
        // raw-9100, http, printer, ipp-tls — so ONE device produces seven
        // resolves in as many milliseconds, and this line fired for each. The
        // last four were identical, because the transport list had already
        // finished accumulating. Same redundancy the discovery tables had:
        // repeating an unchanged fact is noise, and it buries the lines that
        // did change.
        let line = format!(
            "   ✅ [PRINTERS] {friendly} — {} via {}",
            p.addresses.iter().next().cloned().unwrap_or_else(|| "?".into()),
            p.transports.iter().cloned().collect::<Vec<_>>().join("/")
        );
        if last_logged.get(&uuid).map(String::as_str) != Some(line.as_str()) {
            println!("{line}");
            last_logged.insert(uuid.clone(), line);
        }
        // EVERY field, EVERY resolution — and again on the restate timer. The
        // dedupe that used to live here was free only while the broker held the
        // last copy; unkept, a skipped write is a value no later subscriber can
        // ever see. The log line above still dedupes, because a repeated line
        // is noise whichever way the topics go.
        for (key, value) in DEVICE_KEYS.iter().zip(values) {
            let topic = format!("{prefix}/{key}");
            published.insert(topic.clone(), value.clone());
            say(&mqtt_client, topic, value.into_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The unkept policy, enforced rather than merely documented.
    ///
    /// Every publish in this agent goes through `say`, the single place the QoS
    /// and retain flags are chosen. Most other agents in this tree publish
    /// retained at QoS 1, so reaching for the client directly is the natural
    /// thing for a later edit to do — and one such call would put a printer's attributes
    /// back into the broker's store, where it keeps answering after the thing
    /// it describes has left the network. Checked at the source rather than
    /// left to review.
    ///
    /// The needles are assembled at runtime: spelled out literally they would
    /// appear in this test and match themselves.
    #[test]
    fn nothing_this_agent_publishes_is_kept() {
        let source = include_str!("lib.rs");
        let call = format!(".{}(", "publish");
        assert_eq!(
            source.matches(&call).count(),
            1,
            "every publish must go through say(); found a direct client call"
        );

        let unkept = format!("QoS::At{}Once, false", "Most");
        assert!(source.contains(&unkept), "say() must publish QoS 0, not retained");

        for kept in [format!("At{}Once", "Least"), format!("Exactly{}", "Once")] {
            assert!(
                !source.contains(&kept),
                "{kept} would queue this agent's messages for absent subscribers"
            );
        }
    }

    /// A departed printer stops being restated; its neighbours do not.
    #[test]
    fn forget_drops_only_that_printers_fields() {
        let mut published = HashMap::new();
        let base = device_root();
        for name in ["HP", "HP_2"] {
            for key in ["model", "status"] {
                published.insert(format!("{base}/{name}/{key}"), "x".to_string());
            }
        }
        forget(&mut published, &format!("{base}/HP"));
        let mut left: Vec<_> = published.keys().cloned().collect();
        left.sort();
        assert_eq!(left, vec![format!("{base}/HP_2/model"), format!("{base}/HP_2/status")]);
    }

    /// Two printers of the same model announce the same `ty`; they must not
    /// share a topic, and forgetting one must leave the other being restated.
    /// RP-07: the prefix is the contract's `protocols` root, not a literal.
    #[test]
    fn the_device_prefix_is_the_contract_protocols_root() {
        assert_eq!(device_root(), "APK.audio/System/Protocols/printers/Device");
        assert_eq!(
            device_prefix("6d4ff0ce-6b11"),
            topics::protocols("printers", &["Device", "6d4ff0ce-6b11"]).unwrap()
        );
        assert!(device_prefix("a b/c").starts_with(&format!("{}/", device_root())));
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

    #[test]
    fn same_model_printers_get_their_own_prefix() {
        let a = device_prefix("6d4ff0ce-6b11-11d8-8020-30055c773bcf");
        let b = device_prefix("6d4ff0ce-6b11-11d8-8020-30055c773bd0");
        assert_ne!(a, b);
        let mut published = HashMap::new();
        for p in [&a, &b] {
            published.insert(format!("{p}/printer"), "Brother HL-L2405W".to_string());
        }
        forget(&mut published, &a);
        assert_eq!(published.keys().cloned().collect::<Vec<_>>(), vec![format!("{b}/printer")]);
    }

    #[test]
    fn flags_distinguish_false_from_absent() {
        assert_eq!(flag(Some(&"T".to_string())), "Yes");
        assert_eq!(flag(Some(&"F".to_string())), "No");
        assert_eq!(flag(Some(&"t".to_string())), "Yes"); // case-insensitive
        // The important case: not advertised is NOT the same as "No".
        assert_eq!(flag(None), "?");
        assert_eq!(flag(Some(&"".to_string())), "?");
    }

    /// The real `pdl` from the Brother HL-L2405W on this network.
    #[test]
    fn pdl_summary_drops_the_meaningless_entry() {
        let pdl = "application/octet-stream,image/urf,image/pwg-raster";
        assert_eq!(summarise_pdl(pdl), "AirPrint(URF), PWG-raster");
        // octet-stream alone tells you nothing, so it must not stand in as content.
        assert_eq!(summarise_pdl("application/octet-stream"), "-");
        assert_eq!(summarise_pdl(""), "-");
    }

    #[test]
    fn pdl_summary_recognises_the_common_languages() {
        let s = summarise_pdl("application/pdf,application/postscript,image/jpeg");
        assert!(s.contains("PDF"));
        assert!(s.contains("PostScript"));
        assert!(s.contains("JPEG"));
    }

    #[test]
    fn sanitize_segment_neutralises_topic_metacharacters() {
        assert_eq!(sanitize_segment("Brother HL-L2405W"), "Brother_HL-L2405W");
        assert_eq!(sanitize_segment("a/b+c#d"), "a_b_c_d");
    }
}

/// This crate's own self test — what it can prove about itself with nothing
/// plugged in. Reached from the bus through `outgoing/selftest_run`; see
/// `apkaudio_contracts::self_test` for the two inputs and the withdrawal the
/// first of them performs. PLAN-459.01.
pub mod self_test;
