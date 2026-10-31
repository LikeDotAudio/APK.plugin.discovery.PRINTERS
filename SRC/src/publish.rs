// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The publisher — pure. A merged [`Printer`] becomes its topic/value map and
//! its presence [`Sighting`]; nothing here holds a client.
//!
//! ```text
//! APK.audio/System/Protocols/printers/Device/{uuid}/{key}
//! ```
//!
//! One leaf per [`DEVICE_KEYS`] entry, QoS 0, not retained (the agent says
//! them through the runner's `unkept::say`). The panel `gui/printers/printers.json`
//! binds these leaves; a test holds every binding to this list.

use crate::merge::Printer;
use apkaudio_contracts::device_publish::Sighting;
use apkaudio_contracts::device_record::DeviceRecordStatus;
use apkaudio_contracts::presence;
use apkaudio_contracts::topics::{self, sanitize_segment};
use std::collections::HashMap;

/// The protocol token, and the module name the runner knows this crate by.
pub const PROTO: &str = "printers";

/// Every leaf of one printer, in the panel's column order.
pub const DEVICE_KEYS: [&str; 18] = [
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
    // which carries the host's MAC in its low 64 bits. Blank for a host using
    // privacy addressing.
    "mac",
    "vendor",
    "admin_url",
    "uuid",
    "status",
    // `-1` while the printer is advertising — see `apkaudio_contracts::presence`.
    "last_online",
    "online_since",
];

/// Where a MAC and a manufacturer come from — LIB.MAC_LOOKUP in the agent, a
/// stub in the tests.
pub trait Vendors {
    fn mac_of_any(&self, addresses: &[String]) -> Option<String>;
    fn vendor_of_any(&self, addresses: &[String]) -> Option<String>;
}

impl Vendors for apkaudio_maclookup::MacVendors {
    fn mac_of_any(&self, addresses: &[String]) -> Option<String> {
        apkaudio_maclookup::MacVendors::mac_of_any(self, addresses.iter().map(String::as_str)).map(|m| m.to_string())
    }
    fn vendor_of_any(&self, addresses: &[String]) -> Option<String> {
        apkaudio_maclookup::MacVendors::vendor_of_any(self, addresses.iter().map(String::as_str))
    }
}

/// `APK.audio/System/Protocols/printers/Device`, from the contract (RP-07).
pub fn device_root() -> String {
    topics::protocols(PROTO, &["Device"]).expect("`printers` and `Device` are plain segments the contract cannot refuse")
}

/// One printer's prefix, keyed by its Bonjour UUID — never the friendly name
/// (two printers of one model announce the same `ty`).
pub fn device_prefix(uuid: &str) -> String {
    topics::protocols(PROTO, &["Device", &sanitize_segment(uuid)]).expect("a sanitized segment is always a topic segment")
}

/// Forget everything said about one printer, so the restate stops saying it.
/// The trailing `/` keeps `…/Device/HP` from also dropping `…/Device/HP_2`.
pub fn forget(published: &mut HashMap<String, String>, prefix: &str) {
    let under = format!("{prefix}/");
    published.retain(|topic, _| !topic.starts_with(&under));
}

/// Decode a Bonjour printing `T`/`F` capability flag. `?` when absent: a
/// printer that does not advertise `Scan` might still scan.
pub fn flag(value: Option<&String>) -> &'static str {
    match value.map(|v| v.trim().to_ascii_uppercase()) {
        Some(v) if v == "T" => "Yes",
        Some(v) if v == "F" => "No",
        _ => "?",
    }
}

/// Shorten the `pdl` MIME list into the page description languages that
/// matter; `application/octet-stream` (everyone claims it) is dropped.
pub fn summarise_pdl(pdl: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for item in pdl.split(',') {
        let name = match item.trim().to_ascii_lowercase().as_str() {
            "application/pdf" => "PDF",
            "application/postscript" => "PostScript",
            "application/vnd.hp-pcl" | "application/vnd.hp-pcl5" => "PCL",
            "image/urf" => "AirPrint(URF)",
            "image/pwg-raster" => "PWG-raster",
            "image/jpeg" => "JPEG",
            "image/png" => "PNG",
            _ => continue,
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    if out.is_empty() { "-".to_string() } else { out.join(", ") }
}

fn or_dash(s: String) -> String {
    if s.is_empty() { "-".into() } else { s }
}

fn manufacturer(p: &Printer) -> String {
    let m = p.get("usb_mfg");
    if m.is_empty() { "Unknown".to_string() } else { m }
}

fn model(p: &Printer) -> String {
    let (m, ty) = (p.get("usb_mdl"), p.get("ty"));
    if !m.is_empty() { m } else if !ty.is_empty() { ty } else { "Unknown".into() }
}

/// The friendly name: TXT `ty`, else the instance name.
pub fn friendly(p: &Printer) -> String {
    let ty = p.get("ty");
    if ty.is_empty() { p.name.clone() } else { ty }
}

/// Every leaf of one printer, `(topic, value)` in [`DEVICE_KEYS`] order.
pub fn fields(uuid: &str, p: &Printer, vendors: &dyn Vendors, online_since: u64) -> Vec<(String, String)> {
    let addrs: Vec<String> = p.addresses.iter().cloned().collect();
    let values = [
        friendly(p),
        manufacturer(p),
        model(p),
        flag(p.txt.get("color")).to_string(),
        flag(p.txt.get("duplex")).to_string(),
        flag(p.txt.get("scan")).to_string(),
        flag(p.txt.get("fax")).to_string(),
        or_dash(p.get("papermax")),
        p.transports.iter().cloned().collect::<Vec<_>>().join(", "),
        summarise_pdl(&p.get("pdl")),
        addrs.join(", "),
        vendors.mac_of_any(&addrs).unwrap_or_else(|| "-".to_string()),
        vendors.vendor_of_any(&addrs).unwrap_or_else(|| "-".to_string()),
        or_dash(p.get("adminurl")),
        uuid.to_string(),
        "identified".to_string(),
        presence::ONLINE_NOW.to_string(),
        online_since.to_string(),
    ];
    let prefix = device_prefix(uuid);
    DEVICE_KEYS.iter().zip(values).map(|(key, value)| (format!("{prefix}/{key}"), value)).collect()
}

/// The printer as presence. IDENTITY IS THE BONJOUR UUID (the serial), which
/// is also the merge key; the class is flat "Printer" (`element.rs::KEYWORDS`
/// reads it to infer direction).
pub fn sighting(uuid: &str, p: &Printer) -> Sighting {
    let first = p.addresses.iter().next().cloned().unwrap_or_else(|| uuid.to_string());
    let mut s = Sighting::new("printer", &first)
        .class("Printer")
        .made_by(&manufacturer(p), &model(p))
        .serial(uuid)
        .notes(&friendly(p))
        .status(DeviceRecordStatus::Identified);
    let pdl = p.get("pdl");
    if !pdl.is_empty() {
        s = s.raw_idn(&pdl);
    }
    s
}

/// The presence id of a printer that has gone — the serial alone decides it.
pub fn gone_id(uuid: &str) -> String {
    Sighting::new("printer", "").serial(uuid).device_id()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    struct NoVendors;
    impl Vendors for NoVendors {
        fn mac_of_any(&self, _: &[String]) -> Option<String> {
            None
        }
        fn vendor_of_any(&self, _: &[String]) -> Option<String> {
            None
        }
    }

    fn brother() -> Printer {
        Printer {
            name: "Brother HL-L2405W".into(),
            txt: [("ty", "Brother HL-L2405W series"), ("usb_mfg", "Brother"), ("usb_mdl", "HL-L2405W"), ("color", "F"), ("pdl", "application/octet-stream,image/urf"), ("adminurl", "http://44.44.44.20/")]
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            transports: ["ipp", "lpd"].iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
            addresses: ["44.44.44.20".to_string()].into(),
        }
    }

    /// The whole topic set of one printer: every key once, under its UUID
    /// prefix, each parsing back as the printers protocol tree.
    #[test]
    fn a_printer_is_its_eighteen_leaves_under_its_uuid() {
        let uuid = "e3248000-80ce-11db-8000-30055c773bcf";
        let f = fields(uuid, &brother(), &NoVendors, 1_761_000_000);
        assert_eq!(f.len(), DEVICE_KEYS.len());
        for ((topic, _), key) in f.iter().zip(DEVICE_KEYS) {
            assert_eq!(topic, &format!("{}/{key}", device_prefix(uuid)));
            match topics::parse(topic) {
                topics::ParsedTopic::Protocols { proto, path } => {
                    assert_eq!(proto, PROTO);
                    assert_eq!(path.last().map(String::as_str), Some(key));
                }
                other => panic!("{topic} parsed as {other:?}"),
            }
        }
        let v: HashMap<&str, &str> = f.iter().map(|(t, v)| (t.rsplit('/').next().unwrap(), v.as_str())).collect();
        assert_eq!(v["printer"], "Brother HL-L2405W series");
        assert_eq!(v["model"], "HL-L2405W");
        assert_eq!((v["color"], v["duplex"]), ("No", "?"), "absent is not false");
        assert_eq!(v["transports"], "ipp, lpd");
        assert_eq!(v["languages"], "AirPrint(URF)");
        assert_eq!((v["mac"], v["paper_max"]), ("-", "-"));
        assert_eq!(v["online_since"], "1761000000");
    }

    /// Identity is the UUID: the sighting's id is the same one `gone_id` names.
    #[test]
    fn the_sighting_and_its_departure_name_one_id() {
        let uuid = "e3248000-80ce-11db-8000-30055c773bcf";
        assert_eq!(sighting(uuid, &brother()).device_id(), gone_id(uuid));
    }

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

    /// RP-07: the prefix is the contract's `protocols` root, not a literal.
    #[test]
    fn the_device_prefix_is_the_contract_protocols_root() {
        assert_eq!(device_root(), "APK.audio/System/Protocols/printers/Device");
        assert_eq!(device_prefix("6d4ff0ce-6b11"), topics::protocols("printers", &["Device", "6d4ff0ce-6b11"]).unwrap());
        assert!(device_prefix("a b/c").starts_with(&format!("{}/", device_root())));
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
        assert_eq!(flag(Some(&"t".to_string())), "Yes");
        assert_eq!(flag(None), "?");
        assert_eq!(flag(Some(&"".to_string())), "?");
    }

    /// The real `pdl` from the Brother HL-L2405W on this network.
    #[test]
    fn pdl_summary_drops_the_meaningless_entry() {
        assert_eq!(summarise_pdl("application/octet-stream,image/urf,image/pwg-raster"), "AirPrint(URF), PWG-raster");
        assert_eq!(summarise_pdl("application/octet-stream"), "-");
        assert_eq!(summarise_pdl(""), "-");
    }

    #[test]
    fn pdl_summary_recognises_the_common_languages() {
        let s = summarise_pdl("application/pdf,application/postscript,image/jpeg");
        assert!(s.contains("PDF") && s.contains("PostScript") && s.contains("JPEG"));
    }

    #[test]
    fn sanitize_segment_neutralises_topic_metacharacters() {
        assert_eq!(sanitize_segment("Brother HL-L2405W"), "Brother_HL-L2405W");
        assert_eq!(sanitize_segment("a/b+c#d"), "a_b_c_d");
    }

    /// THE PANEL CONTRACT: `gui/printers/printers.json` parses as the runner's
    /// panel template against `gui/manifest.json`, and every leaf it binds —
    /// each `device_state` and each `${field}` — is one this publisher says.
    #[test]
    fn the_panel_parses_and_binds_only_published_leaves() {
        let manifest = include_str!("../gui/manifest.json");
        let template = include_str!("../gui/printers/printers.json");
        apk_plugin_runner::panels::parse_template("printers", manifest, template).expect("the runner accepts the panel");
        let doc: serde_json::Value = serde_json::from_str(template).unwrap();
        let (mut states, mut fields) = (Vec::new(), Vec::new());
        fn walk(v: &serde_json::Value, states: &mut Vec<String>, fields: &mut Vec<String>) {
            match v {
                serde_json::Value::Object(m) => {
                    for (k, x) in m {
                        if k == "device_state" {
                            states.push(x.as_str().expect("device_state is a leaf name").to_string());
                        }
                        walk(x, states, fields);
                    }
                }
                serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, states, fields)),
                serde_json::Value::String(s) => {
                    let mut rest = s.as_str();
                    while let Some(i) = rest.find("${") {
                        let tail = &rest[i + 2..];
                        let end = tail.find('}').expect("an unclosed ${");
                        fields.push(tail[..end].to_string());
                        rest = &tail[end + 1..];
                    }
                }
                _ => {}
            }
        }
        walk(&doc, &mut states, &mut fields);
        assert!(!states.is_empty(), "the panel binds something");
        for leaf in states.iter().chain(&fields) {
            assert!(DEVICE_KEYS.contains(&leaf.as_str()), "the panel binds `{leaf}`, which is never published");
        }
    }
}
