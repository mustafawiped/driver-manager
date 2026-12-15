//! The compiled-in allow-list (ARCHITECTURE.md 9.10): `crates/dm-sources/allowlist.json`,
//! included with `include_str!` and parsed with `serde_json`. Exact host names, HTTPS on
//! port 443 only, each host for named purposes. The user can turn sources off, which
//! removes their hosts, but can never add hosts.
//!
//! Rows of later phases stay in the file as data (`phase` above [`CURRENT_PHASE`]); only
//! the active rows reach a client or the UI ([`allowlist`]).

use std::sync::OnceLock;

use dm_core::{
    ids::SourceId,
    ipc::{AllowedHost, HostPurpose},
};
use serde::Deserialize;

const ALLOWLIST_JSON: &str = include_str!("../allowlist.json");

/// The phase this build implements. Rows with a higher `phase` are planned, not active.
pub const CURRENT_PHASE: u8 = 6;

/// One row of `allowlist.json` with its planning data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowlistEntry {
    pub host: AllowedHost,
    /// The phase that first uses the row (ARCHITECTURE.md 9.10, "Phase" column).
    pub phase: u8,
    /// The evidence tag from ARCHITECTURE.md 9.10, for example `de facto`.
    pub status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Row {
    host: String,
    source: Option<SourceId>,
    purpose: HostPurpose,
    verified: bool,
    phase: u8,
    status: String,
    #[allow(dead_code)]
    note: Option<String>,
}

fn rows() -> &'static (Vec<AllowlistEntry>, Vec<AllowedHost>) {
    static ROWS: OnceLock<(Vec<AllowlistEntry>, Vec<AllowedHost>)> = OnceLock::new();
    ROWS.get_or_init(|| {
        // A compiled-in file: the unit tests below parse it, so a broken file never ships.
        let parsed: Vec<Row> =
            serde_json::from_str(ALLOWLIST_JSON).expect("allowlist.json is valid (unit-tested)");
        let entries: Vec<AllowlistEntry> = parsed
            .into_iter()
            .map(|r| AllowlistEntry {
                host: AllowedHost {
                    host: r.host,
                    source: r.source,
                    purpose: r.purpose,
                    verified: r.verified,
                },
                phase: r.phase,
                status: r.status,
            })
            .collect();
        let active = entries
            .iter()
            .filter(|e| e.phase <= CURRENT_PHASE)
            .map(|e| e.host.clone())
            .collect();
        (entries, active)
    })
}

/// The active allow-list rows, as `get_allowlist` returns them and as each source's
/// client is built from (`dm_net::AllowList::for_source`).
pub fn allowlist() -> &'static [AllowedHost] {
    &rows().1
}

/// Every row of `allowlist.json`, later-phase rows included.
pub fn planned_allowlist() -> &'static [AllowlistEntry] {
    &rows().0
}

#[cfg(test)]
mod tests {
    use super::*;
    use dm_net::{AllowList, Url};

    #[test]
    fn the_file_parses_and_every_host_is_a_plain_dns_name() {
        let all = planned_allowlist();
        assert!(all.len() >= 20);
        for entry in all {
            assert!(
                AllowList::new([(entry.host.host.as_str(), entry.host.purpose)]).is_ok(),
                "{}",
                entry.host.host
            );
            assert!((3..=CURRENT_PHASE).contains(&entry.phase), "{entry:?}");
        }
        // No (host, purpose) pair twice.
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(
                    !(a.host.host == b.host.host && a.host.purpose == b.host.purpose),
                    "{} listed twice for {:?}",
                    a.host.host,
                    a.host.purpose
                );
            }
        }
    }

    #[test]
    fn every_row_through_the_current_phase_is_active() {
        assert_eq!(allowlist().len(), planned_allowlist().len());
        let catalog = AllowList::for_source(allowlist(), SourceId::MicrosoftUpdateCatalog).unwrap();
        assert!(catalog.allows("www.catalog.update.microsoft.com", HostPurpose::Metadata));
        assert!(!catalog.allows("www.catalog.update.microsoft.com", HostPurpose::Download));
        assert!(catalog.allows(
            "catalog.s.download.windowsupdate.com",
            HostPurpose::Download
        ));
        assert!(catalog.allows(
            "catalog.sf.dl.delivery.mp.microsoft.com",
            HostPurpose::Download
        ));
        // Never the legacy host that fails TLS, and no other source's host.
        assert!(!catalog.allows("download.windowsupdate.com", HostPurpose::Download));
        assert!(!catalog.allows("downloads.dell.com", HostPurpose::Download));
        let url = Url::parse("https://www.catalog.update.microsoft.com/Search.aspx").unwrap();
        assert_eq!(catalog.check(&url, HostPurpose::Metadata), Ok(()));
    }

    #[test]
    fn each_vendor_source_gets_only_its_own_hosts() {
        let dell = AllowList::for_source(allowlist(), SourceId::Dell).unwrap();
        assert!(dell.allows("downloads.dell.com", HostPurpose::Metadata));
        assert!(dell.allows("downloads.dell.com", HostPurpose::Download));
        assert!(!dell.allows("dl.dell.com", HostPurpose::Download));
        assert!(!dell.allows("ftp.hp.com", HostPurpose::Download));
        let hp = AllowList::for_source(allowlist(), SourceId::Hp).unwrap();
        assert!(hp.allows("hpia.hpcloud.hp.com", HostPurpose::Metadata));
        assert!(hp.allows("ftp.hp.com", HostPurpose::Metadata));
        assert!(hp.allows("ftp.hp.com", HostPurpose::Download));
        assert!(!hp.allows("hpia.hpcloud.hp.com", HostPurpose::Download));
        let lenovo = AllowList::for_source(allowlist(), SourceId::Lenovo).unwrap();
        assert!(lenovo.allows("download.lenovo.com", HostPurpose::Metadata));
        assert!(lenovo.allows("download.lenovo.com", HostPurpose::Download));
        let nvidia = AllowList::for_source(allowlist(), SourceId::Nvidia).unwrap();
        assert!(nvidia.allows("gfwsl.geforce.com", HostPurpose::Metadata));
        assert!(nvidia.allows("www.nvidia.com", HostPurpose::Metadata));
        assert!(nvidia.allows("us.download.nvidia.com", HostPurpose::Download));
        assert!(!nvidia.allows("www.nvidia.com", HostPurpose::Download));
    }

    #[test]
    fn unverified_and_companion_rows_are_marked() {
        let all = planned_allowlist();
        let dell: Vec<_> = all
            .iter()
            .filter(|e| e.host.source == Some(SourceId::Dell))
            .collect();
        assert_eq!(dell.len(), 3);
        assert!(dell.iter().all(|e| e.phase == 5));
        let unverified: Vec<_> = all
            .iter()
            .filter(|e| e.host.host == "www.acer.com" || e.host.host == "www.msi.com")
            .collect();
        assert!(unverified.iter().all(|e| !e.host.verified));
        // Rows without a source: companion software (ARCHITECTURE.md 9.9), link-out only,
        // and the assistant's API host (D45).
        let companion: Vec<_> = all
            .iter()
            .filter(|e| e.host.source.is_none() && e.host.purpose != HostPurpose::Assistant)
            .collect();
        assert_eq!(companion.len(), 4);
        assert!(
            companion
                .iter()
                .all(|e| e.host.purpose == HostPurpose::LinkOut)
        );
    }

    #[test]
    fn only_the_assistant_reaches_the_anthropic_api() {
        let assistant_rows: Vec<_> = allowlist()
            .iter()
            .filter(|r| r.purpose == HostPurpose::Assistant)
            .collect();
        assert_eq!(assistant_rows.len(), 1);
        assert_eq!(assistant_rows[0].host, "api.anthropic.com");
        assert_eq!(assistant_rows[0].source, None);
        let assistant = AllowList::for_purpose(allowlist(), HostPurpose::Assistant).unwrap();
        assert_eq!(
            assistant.hosts().collect::<Vec<_>>(),
            vec![("api.anthropic.com", HostPurpose::Assistant)]
        );
        let url = Url::parse("https://api.anthropic.com/v1/messages").unwrap();
        assert_eq!(assistant.check(&url, HostPurpose::Assistant), Ok(()));
        assert!(assistant.check(&url, HostPurpose::Metadata).is_err());
        // No source's client may reach it, for any purpose.
        for source in SourceId::ALL {
            let list = AllowList::for_source(allowlist(), source).unwrap();
            assert!(
                list.hosts().all(|(h, _)| h != "api.anthropic.com"),
                "{source:?}"
            );
        }
    }
}
