//! The allow-list check (ARCHITECTURE.md 9.10): exact host names, HTTPS on port 443 only,
//! no wildcards, each host allowed for named purposes only.

use dm_core::{
    error::BlockReason,
    ids::SourceId,
    ipc::{AllowedHost, HostPurpose},
};
use url::{Host, Url};

use crate::error::NetError;

/// How the client reaches servers. Production builds have one variant; the second exists
/// only in this crate's own unit tests (see [`crate::NetClient`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Transport {
    /// HTTPS on port 443 only.
    Https,
    /// Plain HTTP to a server on 127.0.0.1 at this port. Host names still pass the exact
    /// allow-list check; the client resolves every allowed host to 127.0.0.1.
    #[cfg(test)]
    LoopbackPlain { port: u16 },
}

/// The hosts one client may reach, each for named purposes.
///
/// Build it from the rows of the compiled-in allow-list that belong to one source
/// ([`AllowList::for_source`]), so a bug in that source cannot reach another source's hosts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AllowList {
    entries: Vec<(String, HostPurpose)>,
}

impl AllowList {
    /// Host names must be plain DNS names: letters, digits, hyphens and dots, at least two
    /// labels, no wildcard, no port, no IP literal. They are compared lowercased.
    pub fn new<I, S>(entries: I) -> Result<Self, NetError>
    where
        I: IntoIterator<Item = (S, HostPurpose)>,
        S: AsRef<str>,
    {
        let mut out: Vec<(String, HostPurpose)> = Vec::new();
        for (host, purpose) in entries {
            let host = normalize_host(host.as_ref())?;
            if !out.iter().any(|(h, p)| *h == host && *p == purpose) {
                out.push((host, purpose));
            }
        }
        Ok(Self { entries: out })
    }

    /// From `AllowedHost` rows (`crates/dm-sources/allowlist.json`).
    pub fn from_allowed_hosts<'a, I>(rows: I) -> Result<Self, NetError>
    where
        I: IntoIterator<Item = &'a AllowedHost>,
    {
        Self::new(rows.into_iter().map(|r| (r.host.as_str(), r.purpose)))
    }

    /// The rows that belong to `source`. Companion-software rows (`source: None`) and
    /// assistant rows are never included.
    pub fn for_source(rows: &[AllowedHost], source: SourceId) -> Result<Self, NetError> {
        Self::from_allowed_hosts(
            rows.iter()
                .filter(|r| r.source == Some(source) && r.purpose != HostPurpose::Assistant),
        )
    }

    /// The rows of one purpose that belong to no source, for a client that is not a
    /// driver source: the assistant's Messages API (`HostPurpose::Assistant`, D45). Other
    /// purposes give an empty list: their rows belong to sources ([`AllowList::for_source`])
    /// or are link-out pages, which are never fetched.
    pub fn for_purpose(rows: &[AllowedHost], purpose: HostPurpose) -> Result<Self, NetError> {
        if purpose != HostPurpose::Assistant {
            return Ok(Self::default());
        }
        Self::from_allowed_hosts(
            rows.iter()
                .filter(|r| r.source.is_none() && r.purpose == purpose),
        )
    }

    /// Exact, case-insensitive host match for this purpose.
    pub fn allows(&self, host: &str, purpose: HostPurpose) -> bool {
        self.entries
            .iter()
            .any(|(h, p)| *p == purpose && h.eq_ignore_ascii_case(host))
    }

    /// Every `(host, purpose)` pair.
    pub fn hosts(&self) -> impl Iterator<Item = (&str, HostPurpose)> + '_ {
        self.entries.iter().map(|(h, p)| (h.as_str(), *p))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The production check: scheme `https`, port 443 (explicit or implied), no user info,
    /// a DNS host on this list for `purpose`. Apply the rewrite table first
    /// ([`crate::RewriteTable::apply`]); this check never rewrites.
    pub fn check(&self, url: &Url, purpose: HostPurpose) -> Result<(), BlockReason> {
        self.check_with(url, purpose, Transport::Https)
    }

    pub(crate) fn check_with(
        &self,
        url: &Url,
        purpose: HostPurpose,
        transport: Transport,
    ) -> Result<(), BlockReason> {
        match transport {
            Transport::Https => {
                if url.scheme() != "https" {
                    return Err(BlockReason::NotHttps);
                }
                // `Url` drops a port equal to the scheme default, so `Some` here is
                // anything but 443.
                if url.port().is_some() {
                    return Err(BlockReason::HostNotAllowed);
                }
            }
            #[cfg(test)]
            Transport::LoopbackPlain { port } => {
                if url.scheme() != "http" {
                    return Err(BlockReason::NotHttps);
                }
                if url.port() != Some(port) {
                    return Err(BlockReason::HostNotAllowed);
                }
            }
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(BlockReason::HostNotAllowed);
        }
        match url.host() {
            Some(Host::Domain(host)) if self.allows(host, purpose) => Ok(()),
            _ => Err(BlockReason::HostNotAllowed),
        }
    }
}

/// Lowercases `host` and checks that it is a plain DNS name (no wildcard, port, IP literal,
/// empty label or trailing dot).
pub(crate) fn normalize_host(host: &str) -> Result<String, NetError> {
    let host = host.to_ascii_lowercase();
    let bad = || NetError::Config(format!("`{host}` is not a plain DNS host name"));
    if host.is_empty() || host.len() > 253 {
        return Err(bad());
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return Err(bad());
    }
    for label in &labels {
        let ok = !label.is_empty()
            && label.len() <= 63
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-');
        if !ok {
            return Err(bad());
        }
    }
    // A last label of digits only is an IPv4 literal, never a registrable name.
    if labels
        .last()
        .is_some_and(|l| l.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(bad());
    }
    Ok(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: &str = "www.catalog.update.microsoft.com";

    fn list() -> AllowList {
        AllowList::new([
            (CATALOG, HostPurpose::Metadata),
            (
                "catalog.s.download.windowsupdate.com",
                HostPurpose::Download,
            ),
            ("www.nvidia.com", HostPurpose::LinkOut),
        ])
        .unwrap()
    }

    fn check(url: &str, purpose: HostPurpose) -> Result<(), BlockReason> {
        list().check(&Url::parse(url).unwrap(), purpose)
    }

    #[test]
    fn accepts_https_on_443_for_the_listed_purpose() {
        assert_eq!(
            check(
                "https://www.catalog.update.microsoft.com/Search.aspx?q=x",
                HostPurpose::Metadata
            ),
            Ok(())
        );
        assert_eq!(
            check(
                "https://www.catalog.update.microsoft.com:443/x",
                HostPurpose::Metadata
            ),
            Ok(())
        );
        // `Url` lowercases host names, so case never matters.
        assert_eq!(
            check(
                "https://WWW.Catalog.Update.Microsoft.com/",
                HostPurpose::Metadata
            ),
            Ok(())
        );
    }

    #[test]
    fn rejects_plaintext_and_other_schemes() {
        assert_eq!(
            check(
                "http://www.catalog.update.microsoft.com/",
                HostPurpose::Metadata
            ),
            Err(BlockReason::NotHttps)
        );
        assert_eq!(
            check(
                "ftp://www.catalog.update.microsoft.com/",
                HostPurpose::Metadata
            ),
            Err(BlockReason::NotHttps)
        );
    }

    #[test]
    fn rejects_other_ports_user_info_and_wrong_purpose() {
        assert_eq!(
            check(
                "https://www.catalog.update.microsoft.com:8443/",
                HostPurpose::Metadata
            ),
            Err(BlockReason::HostNotAllowed)
        );
        assert_eq!(
            check(
                "https://a@www.catalog.update.microsoft.com/",
                HostPurpose::Metadata
            ),
            Err(BlockReason::HostNotAllowed)
        );
        assert_eq!(
            check(
                "https://www.catalog.update.microsoft.com/",
                HostPurpose::Download
            ),
            Err(BlockReason::HostNotAllowed)
        );
        assert_eq!(
            check("https://www.nvidia.com/", HostPurpose::Metadata),
            Err(BlockReason::HostNotAllowed)
        );
        assert_eq!(
            check("https://www.nvidia.com/", HostPurpose::LinkOut),
            Ok(())
        );
    }

    #[test]
    fn host_match_is_exact() {
        for url in [
            "https://catalog.update.microsoft.com/",
            "https://x.www.catalog.update.microsoft.com/",
            "https://www.catalog.update.microsoft.com.evil.example/",
            "https://www.catalog.update.microsoft.com./",
            "https://13.107.4.50/",
            "https://[::1]/",
        ] {
            assert_eq!(
                check(url, HostPurpose::Metadata),
                Err(BlockReason::HostNotAllowed),
                "{url}"
            );
        }
    }

    #[test]
    fn construction_rejects_wildcards_ports_and_ips() {
        for bad in [
            "*.microsoft.com",
            "www.catalog.update.microsoft.com:443",
            "127.0.0.1",
            "::1",
            "localhost",
            "",
            "a..b.com",
            "-a.example.com",
            "example.com.",
            "https://example.com",
        ] {
            assert!(
                AllowList::new([(bad, HostPurpose::Metadata)]).is_err(),
                "{bad:?} should be refused"
            );
        }
        let upper = AllowList::new([("WWW.Example.COM", HostPurpose::Metadata)]).unwrap();
        assert!(upper.allows("www.example.com", HostPurpose::Metadata));
        assert_eq!(upper.hosts().count(), 1);
    }

    #[test]
    fn for_source_keeps_only_that_source() {
        let rows = vec![
            AllowedHost {
                host: CATALOG.into(),
                source: Some(SourceId::MicrosoftUpdateCatalog),
                purpose: HostPurpose::Metadata,
                verified: false,
            },
            AllowedHost {
                host: "downloads.dell.com".into(),
                source: Some(SourceId::Dell),
                purpose: HostPurpose::Download,
                verified: true,
            },
            AllowedHost {
                host: "www.logitech.com".into(),
                source: None,
                purpose: HostPurpose::LinkOut,
                verified: true,
            },
        ];
        let list = AllowList::for_source(&rows, SourceId::MicrosoftUpdateCatalog).unwrap();
        assert!(list.allows(CATALOG, HostPurpose::Metadata));
        assert!(!list.allows("downloads.dell.com", HostPurpose::Download));
        assert!(!list.allows("www.logitech.com", HostPurpose::LinkOut));
        assert!(!AllowList::from_allowed_hosts(&rows).unwrap().is_empty());
    }

    #[test]
    fn assistant_rows_reach_only_the_assistant_client() {
        let rows = vec![
            AllowedHost {
                host: "api.anthropic.com".into(),
                source: None,
                purpose: HostPurpose::Assistant,
                verified: true,
            },
            // A misfiled row that names a source is still not given to that source.
            AllowedHost {
                host: "api2.anthropic.com".into(),
                source: Some(SourceId::Dell),
                purpose: HostPurpose::Assistant,
                verified: true,
            },
            AllowedHost {
                host: "www.logitech.com".into(),
                source: None,
                purpose: HostPurpose::LinkOut,
                verified: true,
            },
        ];
        let assistant = AllowList::for_purpose(&rows, HostPurpose::Assistant).unwrap();
        assert_eq!(
            assistant.hosts().collect::<Vec<_>>(),
            vec![("api.anthropic.com", HostPurpose::Assistant)]
        );
        assert!(
            AllowList::for_purpose(&rows, HostPurpose::LinkOut)
                .unwrap()
                .is_empty()
        );
        for source in SourceId::ALL {
            let list = AllowList::for_source(&rows, source).unwrap();
            assert!(list.hosts().all(|(_, p)| p != HostPurpose::Assistant));
        }
    }
}
