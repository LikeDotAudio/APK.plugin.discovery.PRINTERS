// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The merge — pure. Six announcements of one printer become one [`Printer`],
//! joined on the Bonjour `UUID`; a printer leaves when its LAST transport does.
//!
//! Owns: [`Fleet`] (printers by UUID, the fullname → UUID map a removal needs).
//! Must not: name the mDNS crate ([`crate::browse`]) or build a topic
//! ([`crate::publish`]).

use crate::browse::Announcement;
use std::collections::{BTreeSet, HashMap};

/// Everything learned about one physical printer, merged across its services.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Printer {
    /// The instance name of the latest announcement (`Brother HL-L2405W`).
    pub name: String,
    /// TXT, merged: later services fill gaps but never blank a value.
    pub txt: HashMap<String, String>,
    pub transports: BTreeSet<String>,
    /// IPv4 only — IPv6 link-local is noise in a table.
    pub addresses: BTreeSet<String>,
}

impl Printer {
    /// A TXT value, or empty.
    pub fn get(&self, key: &str) -> String {
        self.txt.get(key).cloned().unwrap_or_default()
    }
}

/// What one announcement changed.
#[derive(Debug, PartialEq)]
pub enum Change {
    /// The printer with this UUID was (re)stated; its merged view is in [`Fleet::printer`].
    Updated(String),
    /// The printer with this UUID stopped advertising its last transport.
    Gone(String),
    /// Not a printing announcement (no `UUID`), or a removal of something
    /// still answering on another transport.
    Nothing,
}

/// The merged picture.
#[derive(Default)]
pub struct Fleet {
    /// Keyed by UUID — the only identifier stable across all six announcements.
    printers: HashMap<String, Printer>,
    /// A removal carries only the instance's full name, so this maps it back.
    announced: HashMap<String, String>,
}

impl Fleet {
    pub fn new() -> Self {
        Fleet::default()
    }

    pub fn printer(&self, uuid: &str) -> Option<&Printer> {
        self.printers.get(uuid)
    }

    /// Fold one announcement in.
    pub fn apply(&mut self, announcement: &Announcement) -> Change {
        match announcement {
            Announcement::Removed { fullname } => {
                let Some(uuid) = self.announced.remove(fullname) else { return Change::Nothing };
                if self.announced.values().any(|u| *u == uuid) {
                    return Change::Nothing;
                }
                // Gone means out of the merge, so a return starts afresh.
                self.printers.remove(&uuid);
                Change::Gone(uuid)
            }
            Announcement::Resolved { transport, fullname, txt, addresses } => {
                // No UUID: not a Bonjour printing announcement — most likely a
                // generic `_http._tcp` host.
                let Some(uuid) = txt.get("uuid").cloned().filter(|u| !u.is_empty()) else {
                    return Change::Nothing;
                };
                self.announced.insert(fullname.clone(), uuid.clone());
                let name = fullname.split_once("._").map(|(s, _)| s.to_string()).unwrap_or_else(|| fullname.clone());
                let entry = self.printers.entry(uuid.clone()).or_default();
                entry.name = name;
                entry.transports.insert(transport.clone());
                entry.addresses.extend(addresses.iter().filter(|a| a.contains('.')).cloned());
                // `_pdl-datastream` carries a thinner record than `_ipp`, so a
                // naive overwrite would strip capabilities already reported.
                for (k, v) in txt {
                    if !v.is_empty() {
                        entry.txt.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                }
                Change::Updated(uuid)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(transport: &str, fullname: &str, txt: &[(&str, &str)], addresses: &[&str]) -> Announcement {
        Announcement::Resolved {
            transport: transport.into(),
            fullname: fullname.into(),
            txt: txt.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            addresses: addresses.iter().map(|a| a.to_string()).collect(),
        }
    }

    const UUID: &str = "e3248000-80ce-11db-8000-30055c773bcf";

    /// Six ways in, one printer: transports accumulate, a thin record never
    /// blanks a rich one, IPv6 link-local is dropped.
    #[test]
    fn six_announcements_merge_into_one_printer() {
        let mut fleet = Fleet::new();
        let ipp = resolved("ipp", "Brother HL-L2405W._ipp._tcp.local.", &[("uuid", UUID), ("color", "F"), ("ty", "Brother HL-L2405W series")], &["44.44.44.20", "fe80::1"]);
        let raw = resolved("raw9100", "Brother HL-L2405W._pdl-datastream._tcp.local.", &[("uuid", UUID), ("color", ""), ("ty", "other")], &["44.44.44.20"]);
        assert_eq!(fleet.apply(&ipp), Change::Updated(UUID.into()));
        assert_eq!(fleet.apply(&raw), Change::Updated(UUID.into()));
        let p = fleet.printer(UUID).unwrap();
        assert_eq!(p.transports.iter().cloned().collect::<Vec<_>>(), ["ipp", "raw9100"]);
        assert_eq!(p.get("color"), "F", "an empty value never blanks one already reported");
        assert_eq!(p.get("ty"), "Brother HL-L2405W series", "first reported wins");
        assert_eq!(p.addresses.iter().cloned().collect::<Vec<_>>(), ["44.44.44.20"]);
        assert_eq!(p.name, "Brother HL-L2405W");
    }

    /// No UUID is not a printer.
    #[test]
    fn an_announcement_without_a_uuid_is_ignored() {
        let mut fleet = Fleet::new();
        assert_eq!(fleet.apply(&resolved("http", "nas._http._tcp.local.", &[], &["44.44.44.9"])), Change::Nothing);
    }

    /// Departures: the printer goes only with its last transport, and a
    /// return starts from a fresh record.
    #[test]
    fn a_printer_leaves_with_its_last_transport() {
        let mut fleet = Fleet::new();
        fleet.apply(&resolved("ipp", "B._ipp._tcp.local.", &[("uuid", UUID), ("color", "T")], &[]));
        fleet.apply(&resolved("lpd", "B._printer._tcp.local.", &[("uuid", UUID)], &[]));
        assert_eq!(fleet.apply(&Announcement::Removed { fullname: "B._ipp._tcp.local.".into() }), Change::Nothing);
        assert_eq!(fleet.apply(&Announcement::Removed { fullname: "B._printer._tcp.local.".into() }), Change::Gone(UUID.into()));
        assert!(fleet.printer(UUID).is_none());
        assert_eq!(fleet.apply(&Announcement::Removed { fullname: "never-seen".into() }), Change::Nothing);
        fleet.apply(&resolved("lpd", "B._printer._tcp.local.", &[("uuid", UUID)], &[]));
        assert_eq!(fleet.printer(UUID).unwrap().get("color"), "", "the old record does not come back");
    }
}
