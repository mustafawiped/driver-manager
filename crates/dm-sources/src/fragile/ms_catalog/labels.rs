//! The label classifier (D22): Catalog product labels to [`OsLabelClass`], driven by the
//! label map in `data/catalog_labels.json`. Microsoft does not document the labels (V-19),
//! so the map is data, not code. Labels never decide OS applicability; the INF does (D26
//! P1).

use std::sync::OnceLock;

use dm_core::candidate::OsLabelClass;
use serde::Deserialize;

use super::html::collapse_ws;

const LABEL_MAP_JSON: &str = include_str!("../../../data/catalog_labels.json");

/// First build of Windows 11.
const WINDOWS_11_BUILD: u32 = 22_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum MatchKind {
    Exact,
    Prefix,
    Suffix,
    Contains,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum RuleClass {
    Current,
    Smode,
    Legacy81,
    Legacy7,
    PreVista,
    Excluded,
    /// "... for testing": the product is ignored, the package is not.
    Ignore,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Rule {
    #[serde(rename = "match")]
    kind: MatchKind,
    text: String,
    class: RuleClass,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Partitions {
    current: Vec<String>,
    legacy: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LabelMapFile {
    version: String,
    #[allow(dead_code)]
    about: String,
    partitions: Partitions,
    rules: Vec<Rule>,
}

/// What one label means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelVerdict {
    Class(OsLabelClass),
    /// A "... for testing" product: ignored.
    Ignored,
    /// No rule matches: unclassified (logged, so the map can be extended).
    Unknown,
}

/// The parsed label map.
#[derive(Debug, Clone)]
pub struct LabelMap {
    version: String,
    rules: Vec<Rule>,
    current_partitions: Vec<String>,
    legacy_partitions: Vec<String>,
}

/// The quoted OS labels that split a capped list (D22), in the order they are queried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionPlan {
    /// Windows 11 and Windows 10, the running Windows first. Always queried for a capped
    /// list.
    pub current: Vec<String>,
    /// Windows 8.1, 8, 7 and Vista. Queried when the stop rule lets the planner go deeper.
    pub legacy: Vec<String>,
}

impl LabelMap {
    /// The compiled-in map (`data/catalog_labels.json`).
    pub fn builtin() -> &'static LabelMap {
        static MAP: OnceLock<LabelMap> = OnceLock::new();
        MAP.get_or_init(|| {
            // A compiled-in file: the unit tests parse it, so a broken file never ships.
            LabelMap::from_json(LABEL_MAP_JSON).expect("catalog_labels.json is valid (unit-tested)")
        })
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        let file: LabelMapFile = serde_json::from_str(json)?;
        Ok(Self {
            version: file.version,
            rules: file
                .rules
                .into_iter()
                .map(|r| Rule {
                    text: normalize(&r.text),
                    ..r
                })
                .collect(),
            current_partitions: file.partitions.current,
            legacy_partitions: file.partitions.legacy,
        })
    }

    /// The map's version, for "data as of" in About (D39).
    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn classify_label(&self, label: &str) -> LabelVerdict {
        let label = normalize(label);
        let hit = self.rules.iter().find(|r| match r.kind {
            MatchKind::Exact => label == r.text,
            MatchKind::Prefix => label.starts_with(&r.text),
            MatchKind::Suffix => label.ends_with(&r.text),
            MatchKind::Contains => label.contains(&r.text),
        });
        match hit.map(|r| r.class) {
            None => LabelVerdict::Unknown,
            Some(RuleClass::Ignore) => LabelVerdict::Ignored,
            Some(RuleClass::Current) => LabelVerdict::Class(OsLabelClass::Current),
            Some(RuleClass::Smode) => LabelVerdict::Class(OsLabelClass::Smode),
            Some(RuleClass::Legacy81) => LabelVerdict::Class(OsLabelClass::Legacy81),
            Some(RuleClass::Legacy7) => LabelVerdict::Class(OsLabelClass::Legacy7),
            Some(RuleClass::PreVista) => LabelVerdict::Class(OsLabelClass::PreVista),
            Some(RuleClass::Excluded) => LabelVerdict::Class(OsLabelClass::Excluded),
        }
    }

    /// The class of a package from all its products (D22):
    ///
    /// - "... for testing" products are ignored;
    /// - an S mode product whose twin (the same label without " S") is also listed is
    ///   collapsed into it;
    /// - the package takes its best class, in the order current, S mode, 8.1, 7/8,
    ///   pre-Vista, excluded. So a package is never offered only when every product is
    ///   pre-Vista or excluded (a Dynamic Update product next to a Windows 7 one leaves the
    ///   package `legacy7`);
    /// - a package with only ignored products is `Excluded`; with only unknown products
    ///   it is unclassified (`None`).
    pub fn classify_products(&self, products: &[String]) -> Option<OsLabelClass> {
        let normalized: Vec<String> = products.iter().map(|p| normalize(p)).collect();
        let mut best: Option<OsLabelClass> = None;
        let mut only_ignored = !products.is_empty();
        for (label, norm) in products.iter().zip(&normalized) {
            let class = match self.classify_label(label) {
                LabelVerdict::Ignored => continue,
                LabelVerdict::Unknown => {
                    only_ignored = false;
                    tracing::debug!(label = %label, "unclassified Catalog product label");
                    continue;
                }
                LabelVerdict::Class(class) => class,
            };
            only_ignored = false;
            if class == OsLabelClass::Smode
                && let Some(twin) = smode_twin(norm)
                && normalized.contains(&twin)
            {
                continue;
            }
            best = Some(match best {
                Some(b) if rank(b) <= rank(class) => b,
                _ => class,
            });
        }
        if best.is_none() && only_ignored {
            return Some(OsLabelClass::Excluded);
        }
        best
    }

    /// The partitions for a capped list on a PC running `os_build`.
    pub fn partitions(&self, os_build: u32) -> PartitionPlan {
        let running = if os_build >= WINDOWS_11_BUILD {
            "windows 11"
        } else {
            "windows 10"
        };
        let mut current = self.current_partitions.clone();
        current.sort_by_key(|label| !label.eq_ignore_ascii_case(running));
        PartitionPlan {
            current,
            legacy: self.legacy_partitions.clone(),
        }
    }
}

/// Lowercase, runs of whitespace collapsed.
fn normalize(label: &str) -> String {
    collapse_ws(label).to_lowercase()
}

/// "windows 11 client s, version ..." -> "windows 11 client, version ...".
fn smode_twin(normalized: &str) -> Option<String> {
    normalized
        .contains(" s,")
        .then(|| normalized.replacen(" s,", ",", 1))
}

fn rank(class: OsLabelClass) -> u8 {
    match class {
        OsLabelClass::Current => 0,
        OsLabelClass::Smode => 1,
        OsLabelClass::Legacy81 => 2,
        OsLabelClass::Legacy7 => 3,
        OsLabelClass::PreVista => 4,
        OsLabelClass::Excluded => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use OsLabelClass::*;

    fn class(products: &[&str]) -> Option<OsLabelClass> {
        let products: Vec<String> = products.iter().map(|s| (*s).to_owned()).collect();
        LabelMap::builtin().classify_products(&products)
    }

    #[test]
    fn the_builtin_map_parses() {
        let map = LabelMap::builtin();
        assert_eq!(map.version(), "2026-12-13");
        assert!(map.rules.len() >= 10);
    }

    #[test]
    fn labels_seen_in_the_saved_responses() {
        let map = LabelMap::builtin();
        for (label, expected) in [
            (
                "Windows 11 Client, version 25H2 and later, Servicing Drivers",
                Current,
            ),
            (
                "Windows 11 Client, version 24H2 and later, Upgrade & Servicing Drivers",
                Current,
            ),
            (
                "Windows 11 Client, version 26H1 and later, Servicing Drivers",
                Current,
            ),
            (
                "Windows - Client, version 21H2 and later, Servicing Drivers",
                Current,
            ),
            (
                "Windows 10, version 1809 and later, Servicing Drivers",
                Current,
            ),
            (
                "Windows 10, Vibranium and later, Upgrade & Servicing Drivers",
                Current,
            ),
            ("Windows 10 and later drivers", Current),
            ("Windows 10 and later upgrade & servicing drivers", Current),
            (
                "Windows 11 Client S, version 22H2 and later, Servicing Drivers",
                Smode,
            ),
            (
                "Windows 10 S, version 1809 and later, Servicing Drivers",
                Smode,
            ),
            (
                "Windows - Client S, version 21H2 and later, Servicing Drivers",
                Smode,
            ),
            ("Windows 8.1 and later drivers", Legacy81),
            ("Windows 8.1 Drivers", Legacy81),
            ("Windows 8", Legacy7),
            ("Windows 7", Legacy7),
            ("Windows Vista", PreVista),
            ("Windows XP", PreVista),
            ("Windows Server 2003", PreVista),
            ("Windows Next Graphics Driver Dynamic update", Excluded),
        ] {
            assert_eq!(
                map.classify_label(label),
                LabelVerdict::Class(expected),
                "{label}"
            );
        }
        assert_eq!(
            map.classify_label("Windows 10 S and Later Servicing Drivers for testing"),
            LabelVerdict::Ignored
        );
        assert_eq!(
            map.classify_label("Some Future Product"),
            LabelVerdict::Unknown
        );
        // Whitespace and case do not matter.
        assert_eq!(
            map.classify_label("  WINDOWS 11 client,   version 24H2 and later "),
            LabelVerdict::Class(Current)
        );
    }

    #[test]
    fn package_classes_follow_d22() {
        // S mode collapses into its twin; the package is current.
        assert_eq!(
            class(&[
                "Windows 11 Client, version 22H2 and later, Servicing Drivers",
                "Windows 11 Client S, version 22H2 and later, Servicing Drivers",
            ]),
            Some(Current)
        );
        // An S mode label without its twin stays S mode.
        assert_eq!(
            class(&["Windows 10 S, version 1809 and later, Servicing Drivers"]),
            Some(Smode)
        );
        // Both 8.1 labels are legacy81; 7 and 8 are legacy7; the best class wins.
        assert_eq!(
            class(&["Windows 7", "Windows 8.1 and later drivers"]),
            Some(Legacy81)
        );
        assert_eq!(class(&["Windows 7", "Windows 8"]), Some(Legacy7));
        // Dynamic Update products are never offered, but do not hide a normal product.
        assert_eq!(
            class(&["Windows Next Graphics Driver Dynamic update"]),
            Some(Excluded)
        );
        assert_eq!(
            class(&["Windows 7", "Windows Next Graphics Driver Dynamic update"]),
            Some(Legacy7)
        );
        // "for testing" is ignored, the package kept by its other product.
        assert_eq!(
            class(&[
                "Windows 10 and later drivers",
                "Windows 10 S and Later Servicing Drivers for testing",
            ]),
            Some(Current)
        );
        assert_eq!(
            class(&["Windows 10 S Servicing Drivers for testing"]),
            Some(Excluded)
        );
        assert_eq!(class(&["Windows XP", "Windows Vista"]), Some(PreVista));
        assert_eq!(class(&["Some Future Product"]), None);
        assert_eq!(class(&[]), None);
        assert!(class(&["Windows XP"]).unwrap().is_never_offered());
        assert!(class(&["Windows 7"]).unwrap().is_legacy());
    }

    #[test]
    fn partitions_put_the_running_windows_first() {
        let map = LabelMap::builtin();
        let w11 = map.partitions(26_200);
        assert_eq!(w11.current, ["Windows 11", "Windows 10"]);
        assert_eq!(
            w11.legacy,
            ["Windows 8.1", "Windows 8", "Windows 7", "Vista"]
        );
        assert_eq!(map.partitions(19_045).current, ["Windows 10", "Windows 11"]);
    }
}
