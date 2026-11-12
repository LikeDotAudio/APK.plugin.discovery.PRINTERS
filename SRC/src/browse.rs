// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The mDNS adapter — the ONLY file in this crate that names the mDNS crate.
//!
//! Owns: the daemon, one browse per Bonjour printing service type, and the
//! translation of the library's events into plain [`Announcement`]s. Must
//! not: merge, decide identity or build a topic — that is [`crate::merge`]
//! and [`crate::publish`], tested without a network.

use mdns_sd::{ServiceDaemon, ServiceEvent};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};

/// Every service type a Bonjour-compliant printer may advertise, with the
/// short transport name it becomes in the `transports` column.
///
/// `_http._tcp` is included only to catch the admin UI of a printer already
/// known from another service — it is far too generic to identify a printer
/// on its own, and an announcement with no TXT `UUID` is dropped by the merge.
pub const PRINTER_SERVICES: [(&str, &str); 6] = [
    ("_ipp._tcp.local.", "ipp"),
    ("_ipps._tcp.local.", "ipps"),
    ("_ipp-tls._tcp.local.", "ipp-tls"),
    ("_printer._tcp.local.", "lpd"),
    ("_pdl-datastream._tcp.local.", "raw9100"),
    ("_http._tcp.local.", "http"),
];

/// What one browse heard, in plain values.
#[derive(Debug, Clone, PartialEq)]
pub enum Announcement {
    Resolved {
        /// `ipp`, `lpd`, … — from [`PRINTER_SERVICES`].
        transport: String,
        /// `Brother HL-L2405W._ipp._tcp.local.`
        fullname: String,
        /// TXT properties, keys lower-cased.
        txt: HashMap<String, String>,
        addresses: Vec<String>,
    },
    Removed { fullname: String },
}

/// A running browse: the announcements, and the daemon held for as long as
/// they are read (the caller keeps this value alive for the agent's life).
pub struct Browse {
    pub announcements: Receiver<Announcement>,
    _daemon: ServiceDaemon,
}

/// Start the daemon and one browse per printing service. `Err` is the reason.
pub fn start() -> Result<Browse, String> {
    let mdns = ServiceDaemon::new().map_err(|e| format!("could not start mDNS daemon: {e}"))?;
    let (tx, rx) = channel::<Announcement>();
    for (stype, label) in PRINTER_SERVICES {
        match mdns.browse(stype) {
            Ok(receiver) => {
                let tx = tx.clone();
                let label = label.to_string();
                std::thread::spawn(move || {
                    while let Ok(ev) = receiver.recv() {
                        if let Some(a) = translate(&label, ev) {
                            // TRAFFIC, counted for the loopback telemetry
                            // (ROAD-3478): a printer service RESOLVED from mDNS
                            // responses. A removal is not counted — mdns-sd
                            // raises it for a goodbye packet and for a lapsed
                            // TTL alike, and a lapse is silence, not traffic.
                            if matches!(a, Announcement::Resolved { .. }) {
                                apk_plugin_runner::loopback::packet_received();
                            }
                            if tx.send(a).is_err() {
                                break;
                            }
                        }
                    }
                });
            }
            Err(e) => apk_plugin_runner::elog!(warn, "   ⚠️  [PRINTERS] cannot browse {stype}: {e}"),
        }
    }
    Ok(Browse { announcements: rx, _daemon: mdns })
}

fn translate(transport: &str, event: ServiceEvent) -> Option<Announcement> {
    match event {
        ServiceEvent::ServiceResolved(info) => Some(Announcement::Resolved {
            transport: transport.to_string(),
            fullname: info.get_fullname().to_string(),
            txt: info.get_properties().iter().map(|p| (p.key().to_ascii_lowercase(), p.val_str().to_string())).collect(),
            addresses: info.get_addresses().iter().map(|a| a.to_string()).collect(),
        }),
        ServiceEvent::ServiceRemoved(_, fullname) => Some(Announcement::Removed { fullname }),
        _ => None,
    }
}
