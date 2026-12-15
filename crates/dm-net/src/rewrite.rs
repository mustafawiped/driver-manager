//! URL rewrites applied before any request (D36): an official link published on a host
//! that serves no HTTPS, or as `http://`, is rewritten to `https://` by an explicit rule.
//! Nothing else is ever upgraded; a plaintext URL that no rule matches fails the
//! allow-list check with `NotHttps`, and the client never connects over HTTP.

use serde::{Deserialize, Serialize};
use url::Url;

use crate::{allow::normalize_host, error::NetError};

/// Catalog download host every Windows Update download link is moved to (ARCHITECTURE.md
/// 9.2).
pub const CATALOG_DOWNLOAD_HOST: &str = "catalog.s.download.windowsupdate.com";

/// One rule: `http://<from_host>/<path>?<query>` (and, with `match_https`, the same URL
/// over `https`) becomes `https://<to_host>/<path>?<query>`. Only URLs on the scheme's
/// default port and without user info match. The fragment is dropped.
///
/// Rules are data, so later phases add theirs (for example NVIDIA's
/// `http://www.nvidia.com` links, `from_host == to_host`) without code changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RewriteRule {
    pub from_host: String,
    pub to_host: String,
    /// Also rewrite `https://<from_host>` (for a host whose own HTTPS is unusable).
    pub match_https: bool,
}

/// An ordered list of [`RewriteRule`]s; the first matching rule wins and is applied once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewriteTable {
    rules: Vec<RewriteRule>,
}

impl RewriteTable {
    /// No rules.
    pub fn empty() -> Self {
        Self { rules: Vec::new() }
    }

    /// The Phase 3 rules (ARCHITECTURE.md 9.2, research/mscatalog_wua.md Q2d [de facto]):
    /// `download.windowsupdate.com` and `www.download.windowsupdate.com`, over `http` or
    /// `https`, move to `https://catalog.s.download.windowsupdate.com` with the same path.
    pub fn builtin() -> Self {
        let rule = |from: &str| RewriteRule {
            from_host: from.to_owned(),
            to_host: CATALOG_DOWNLOAD_HOST.to_owned(),
            match_https: true,
        };
        Self {
            rules: vec![
                rule("download.windowsupdate.com"),
                rule("www.download.windowsupdate.com"),
            ],
        }
    }

    /// Validates and lowercases both host names of every rule.
    pub fn new(rules: Vec<RewriteRule>) -> Result<Self, NetError> {
        let mut out = Self::empty();
        for rule in rules {
            out = out.with_rule(rule)?;
        }
        Ok(out)
    }

    /// Appends one rule after validating it.
    pub fn with_rule(mut self, rule: RewriteRule) -> Result<Self, NetError> {
        let from_host = normalize_host(&rule.from_host)?;
        let to_host = normalize_host(&rule.to_host)?;
        if from_host == to_host && rule.match_https {
            return Err(NetError::Config(format!(
                "rewrite rule for `{from_host}` maps https to itself"
            )));
        }
        self.rules.push(RewriteRule {
            from_host,
            to_host,
            match_https: rule.match_https,
        });
        Ok(self)
    }

    pub fn rules(&self) -> &[RewriteRule] {
        &self.rules
    }

    /// The rewritten URL, or `None` when no rule matches.
    pub fn rewrite(&self, url: &Url) -> Option<Url> {
        let https = match url.scheme() {
            "http" => false,
            "https" => true,
            _ => return None,
        };
        if url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
            return None;
        }
        let host = url.host_str()?;
        let rule = self
            .rules
            .iter()
            .find(|r| r.from_host == host && (!https || r.match_https))?;
        let mut out = format!("https://{}{}", rule.to_host, url.path());
        if let Some(query) = url.query() {
            out.push('?');
            out.push_str(query);
        }
        Url::parse(&out).ok()
    }

    /// `url` rewritten if a rule matches, unchanged otherwise.
    pub fn apply(&self, url: Url) -> Url {
        self.rewrite(&url).unwrap_or(url)
    }
}

impl Default for RewriteTable {
    /// [`RewriteTable::builtin`].
    fn default() -> Self {
        Self::builtin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rw(url: &str) -> String {
        RewriteTable::builtin()
            .apply(Url::parse(url).unwrap())
            .to_string()
    }

    #[test]
    fn windows_update_hosts_move_to_the_catalog_download_host() {
        let path = "/d/msdownload/update/driver/drvs/2021/05/abc_0123456789abcdef.cab";
        for from in [
            "http://download.windowsupdate.com",
            "https://download.windowsupdate.com",
            "http://www.download.windowsupdate.com",
            "https://www.download.windowsupdate.com",
            "HTTP://Download.WindowsUpdate.com",
        ] {
            assert_eq!(
                rw(&format!("{from}{path}")),
                format!("https://catalog.s.download.windowsupdate.com{path}"),
                "{from}"
            );
        }
        assert_eq!(
            rw("http://download.windowsupdate.com:80/a?b=c#frag"),
            "https://catalog.s.download.windowsupdate.com/a?b=c"
        );
    }

    #[test]
    fn other_urls_are_untouched() {
        for url in [
            "http://www.catalog.update.microsoft.com/Search.aspx?q=x",
            "https://catalog.s.download.windowsupdate.com/a.cab",
            "http://evil-download.windowsupdate.com/a.cab",
            "http://download.windowsupdate.com.evil.example/a.cab",
            "http://download.windowsupdate.com:8080/a.cab",
            "http://user@download.windowsupdate.com/a.cab",
            "ftp://download.windowsupdate.com/a.cab",
        ] {
            assert_eq!(rw(url), Url::parse(url).unwrap().to_string(), "{url}");
        }
    }

    #[test]
    fn rules_are_data_and_validated() {
        let table = RewriteTable::builtin()
            .with_rule(RewriteRule {
                from_host: "www.nvidia.com".into(),
                to_host: "www.nvidia.com".into(),
                match_https: false,
            })
            .unwrap();
        assert_eq!(table.rules().len(), 3);
        let out = table.apply(
            Url::parse("http://www.nvidia.com/Download/driverResults.aspx/1/en-us").unwrap(),
        );
        assert_eq!(
            out.as_str(),
            "https://www.nvidia.com/Download/driverResults.aspx/1/en-us"
        );
        // https on the same host is left alone (and a rule that would loop is refused).
        assert!(
            table
                .rewrite(&Url::parse("https://www.nvidia.com/x").unwrap())
                .is_none()
        );
        assert!(
            RewriteTable::empty()
                .with_rule(RewriteRule {
                    from_host: "a.example.com".into(),
                    to_host: "a.example.com".into(),
                    match_https: true,
                })
                .is_err()
        );
        assert!(
            RewriteTable::new(vec![RewriteRule {
                from_host: "*.example.com".into(),
                to_host: "a.example.com".into(),
                match_https: false,
            }])
            .is_err()
        );
        let parsed: RewriteRule = serde_json::from_str(
            r#"{"fromHost":"download.windowsupdate.com","toHost":"catalog.s.download.windowsupdate.com","matchHttps":true}"#,
        )
        .unwrap();
        assert_eq!(parsed, RewriteTable::builtin().rules()[0]);
        assert_eq!(RewriteTable::default(), RewriteTable::builtin());
    }
}
