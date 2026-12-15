//! The parsed-result cache (D22, ARCHITECTURE.md 9.2 and 18): parsed answers, never
//! HTML. Searches 24 hours; empty searches 24 hours, doubling with each empty answer in a
//! row up to 7 days; details by update ID 7 days; `DownloadDialog.aspx` answers 7 days
//! (a "no public download" answer 24 hours). Kept in memory and, when a directory is
//! given, on disk as one small JSON file per key, inside a size cap. A cached answer is
//! marked in its `QueryRecord` and in "data as of".
//!
//! Nothing is ever installed from a cached candidate: a job queries again at plan time.
//! Every method takes the current time, so the tests drive the clock.

use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use time::{Duration, OffsetDateTime};

use crate::clock::rfc3339;

/// Search answers: a device checked today or yesterday is answered from here, unless its
/// drivers change often (`dm_core::device::often_updated`), which skips this cache.
pub const SEARCH_TTL: Duration = Duration::hours(48);
/// An empty search answer, the first time in a row.
pub const EMPTY_SEARCH_TTL: Duration = Duration::hours(24);
/// The longest an empty search answer is kept.
pub const EMPTY_SEARCH_MAX_TTL: Duration = Duration::days(7);
/// Details pages, by update ID.
pub const DETAILS_TTL: Duration = Duration::days(7);
/// A `DownloadDialog.aspx` answer with a file.
pub const PACKAGE_TTL: Duration = Duration::days(7);
/// A `DownloadDialog.aspx` "no public download" answer (HTTP 302).
pub const NO_PACKAGE_TTL: Duration = Duration::hours(24);
/// How long the count of empty answers in a row is remembered.
const EMPTY_STREAK_TTL: Duration = Duration::days(30);
/// Default size cap of the on-disk part.
pub const DEFAULT_MAX_DISK_BYTES: u64 = 128 * 1024 * 1024;
/// Entries kept in memory at most; the oldest go first.
const MAX_MEMORY_ENTRIES: usize = 20_000;
/// The format of the files; a file of another format is ignored.
const FORMAT: u32 = 1;

pub fn search_key(query_text: &str, page: u32) -> String {
    // v2: v1 could hold header-only incident pages stored as "no results" (0.1.1).
    format!("search:v2:{query_text}:p{page}")
}

pub fn details_key(update_id: &str) -> String {
    format!("details:v1:{}", update_id.to_ascii_lowercase())
}

pub fn package_key(update_id: &str) -> String {
    format!("package:v1:{}", update_id.to_ascii_lowercase())
}

fn empty_streak_key(query_text: &str) -> String {
    format!("empty:v2:{query_text}")
}

/// The time to keep the `streak`-th empty answer in a row (1 = the first).
pub fn empty_search_ttl(streak: u32) -> Duration {
    let doublings = streak.saturating_sub(1).min(16);
    let hours = EMPTY_SEARCH_TTL.whole_hours() << doublings;
    Duration::hours(hours).min(EMPTY_SEARCH_MAX_TTL)
}

/// A cached value and when it was stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cached<T> {
    pub value: T,
    /// RFC 3339 UTC.
    pub stored_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    format: u32,
    key: String,
    stored_at: i64,
    expires_at: i64,
    value: serde_json::Value,
}

pub struct ParsedCache {
    memory: Mutex<HashMap<String, Entry>>,
    dir: Option<PathBuf>,
    max_disk_bytes: u64,
}

impl ParsedCache {
    /// A cache in memory only.
    pub fn in_memory() -> Self {
        Self {
            memory: Mutex::new(HashMap::new()),
            dir: None,
            max_disk_bytes: 0,
        }
    }

    /// A cache in memory and in `<cache_dir>/ms_catalog/`, kept under `max_disk_bytes`.
    pub fn with_dir(cache_dir: &Path, max_disk_bytes: u64) -> Self {
        Self {
            memory: Mutex::new(HashMap::new()),
            dir: Some(cache_dir.join("ms_catalog")),
            max_disk_bytes,
        }
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str, now: OffsetDateTime) -> Option<Cached<T>> {
        let now = now.unix_timestamp();
        let entry = self.lookup(key, now)?;
        let value = serde_json::from_value(entry.value.clone()).ok()?;
        let stored_at = OffsetDateTime::from_unix_timestamp(entry.stored_at)
            .map(rfc3339)
            .ok()?;
        Some(Cached { value, stored_at })
    }

    pub fn put<T: Serialize>(&self, key: &str, value: &T, ttl: Duration, now: OffsetDateTime) {
        let Ok(value) = serde_json::to_value(value) else {
            return;
        };
        let now = now.unix_timestamp();
        let entry = Entry {
            format: FORMAT,
            key: key.to_owned(),
            stored_at: now,
            expires_at: now.saturating_add(ttl.whole_seconds()),
            value,
        };
        if let Some(dir) = &self.dir
            && let Err(e) = self.write_file(dir, &entry)
        {
            tracing::debug!(error = %e, "Catalog cache write failed");
        }
        let mut memory = self.memory.lock().unwrap_or_else(|p| p.into_inner());
        if memory.len() >= MAX_MEMORY_ENTRIES {
            memory.retain(|_, e| e.expires_at > now);
            if memory.len() >= MAX_MEMORY_ENTRIES
                && let Some(oldest) = memory
                    .iter()
                    .min_by_key(|(_, e)| e.stored_at)
                    .map(|(k, _)| k.clone())
            {
                memory.remove(&oldest);
            }
        }
        memory.insert(key.to_owned(), entry);
    }

    pub fn remove(&self, key: &str) {
        self.memory
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(key);
        if let Some(dir) = &self.dir {
            let _ = fs::remove_file(dir.join(file_name(key)));
        }
    }

    /// Records an empty answer for `query_text` and returns how long to keep it.
    pub fn note_empty(&self, query_text: &str, now: OffsetDateTime) -> Duration {
        let key = empty_streak_key(query_text);
        let streak = self.get::<u32>(&key, now).map_or(0, |c| c.value) + 1;
        self.put(&key, &streak, EMPTY_STREAK_TTL, now);
        empty_search_ttl(streak)
    }

    /// Forgets the empty-answer streak of `query_text` (it answered with rows).
    pub fn note_not_empty(&self, query_text: &str) {
        let key = empty_streak_key(query_text);
        let known = self
            .memory
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains_key(&key)
            || self
                .dir
                .as_ref()
                .is_some_and(|d| d.join(file_name(&key)).exists());
        if known {
            self.remove(&key);
        }
    }

    fn lookup(&self, key: &str, now: i64) -> Option<Entry> {
        {
            let mut memory = self.memory.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(entry) = memory.get(key) {
                if entry.expires_at > now && entry.stored_at <= now {
                    return Some(entry.clone());
                }
                memory.remove(key);
            }
        }
        let dir = self.dir.as_ref()?;
        let path = dir.join(file_name(key));
        let bytes = fs::read(&path).ok()?;
        let entry: Entry = match serde_json::from_slice(&bytes) {
            Ok(entry) => entry,
            Err(_) => {
                let _ = fs::remove_file(&path);
                return None;
            }
        };
        if entry.format != FORMAT || entry.key != key {
            return None;
        }
        if entry.expires_at <= now || entry.stored_at > now {
            let _ = fs::remove_file(&path);
            return None;
        }
        self.memory
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(key.to_owned(), entry.clone());
        Some(entry)
    }

    fn write_file(&self, dir: &Path, entry: &Entry) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let bytes = serde_json::to_vec(entry).map_err(std::io::Error::other)?;
        let name = file_name(&entry.key);
        let tmp = dir.join(format!("{name}.tmp"));
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, dir.join(&name))?;
        self.evict(dir, entry.stored_at);
        Ok(())
    }

    /// Removes expired files, then the oldest ones until the directory fits the cap.
    fn evict(&self, dir: &Path, now: i64) {
        let Ok(read) = fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = read
            .filter_map(Result::ok)
            .filter_map(|e| {
                let meta = e.metadata().ok()?;
                if !meta.is_file() {
                    return None;
                }
                Some((e.path(), meta.len(), meta.modified().ok()?))
            })
            .collect();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        if total <= self.max_disk_bytes {
            return;
        }
        files.retain(|(path, len, _)| {
            let expired = fs::read(path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Entry>(&b).ok())
                .is_none_or(|e| e.expires_at <= now);
            if expired {
                let _ = fs::remove_file(path);
                total = total.saturating_sub(*len);
            }
            !expired
        });
        files.sort_by_key(|f| f.2);
        for (path, len, _) in files {
            if total <= self.max_disk_bytes {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
    }
}

/// FNV-1a 64 of the key, as the file name. The key is stored in the file and checked.
fn file_name(key: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn t0() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_765_360_800).unwrap()
    }

    #[test]
    fn entries_expire_after_their_ttl() {
        let cache = ParsedCache::in_memory();
        cache.put("k", &vec![1u32, 2], SEARCH_TTL, t0());
        let hit = cache
            .get::<Vec<u32>>("k", t0() + Duration::hours(23))
            .unwrap();
        assert_eq!(hit.value, [1, 2]);
        assert_eq!(hit.stored_at, "2025-12-10T10:00:00Z");
        assert!(cache.get::<Vec<u32>>("k", t0() + SEARCH_TTL).is_none());
        // Gone once expired.
        assert!(cache.get::<Vec<u32>>("k", t0()).is_none());
        // A clock that went backwards does not serve a future entry.
        cache.put("k", &1u32, SEARCH_TTL, t0());
        assert!(cache.get::<u32>("k", t0() - Duration::hours(1)).is_none());
    }

    #[test]
    fn ttls_follow_d22() {
        // Today and yesterday (D22 said 24 hours before devices checked recently were skipped).
        assert_eq!(SEARCH_TTL, Duration::hours(48));
        assert_eq!(DETAILS_TTL, Duration::days(7));
        assert_eq!(empty_search_ttl(1), Duration::hours(24));
        assert_eq!(empty_search_ttl(2), Duration::hours(48));
        assert_eq!(empty_search_ttl(3), Duration::hours(96));
        assert_eq!(empty_search_ttl(4), Duration::days(7));
        assert_eq!(empty_search_ttl(40), Duration::days(7));
        let cache = ParsedCache::in_memory();
        assert_eq!(cache.note_empty("q", t0()), Duration::hours(24));
        assert_eq!(
            cache.note_empty("q", t0() + Duration::days(1)),
            Duration::hours(48)
        );
        cache.note_not_empty("q");
        assert_eq!(
            cache.note_empty("q", t0() + Duration::days(3)),
            Duration::hours(24)
        );
    }

    #[test]
    fn the_disk_part_survives_a_restart_and_checks_its_key() {
        let dir = TempDir::new("cache");
        {
            let cache = ParsedCache::with_dir(dir.path(), DEFAULT_MAX_DISK_BYTES);
            cache.put(
                &details_key("ABC"),
                &"details".to_owned(),
                DETAILS_TTL,
                t0(),
            );
        }
        let cache = ParsedCache::with_dir(dir.path(), DEFAULT_MAX_DISK_BYTES);
        let hit = cache
            .get::<String>(&details_key("abc"), t0() + Duration::days(6))
            .unwrap();
        assert_eq!(hit.value, "details");
        assert!(
            ParsedCache::with_dir(dir.path(), DEFAULT_MAX_DISK_BYTES)
                .get::<String>(&details_key("abc"), t0() + DETAILS_TTL)
                .is_none()
        );
        // A file whose stored key differs is not served.
        let path = dir.path().join("ms_catalog").join(file_name("other"));
        let wrong = Entry {
            format: FORMAT,
            key: "not-other".into(),
            stored_at: t0().unix_timestamp(),
            expires_at: t0().unix_timestamp() + 1000,
            value: serde_json::json!("x"),
        };
        fs::write(&path, serde_json::to_vec(&wrong).unwrap()).unwrap();
        assert!(
            ParsedCache::with_dir(dir.path(), DEFAULT_MAX_DISK_BYTES)
                .get::<String>("other", t0())
                .is_none()
        );
        // A damaged file is dropped.
        let damaged = dir.path().join("ms_catalog").join(file_name("bad"));
        fs::write(&damaged, b"{not json").unwrap();
        assert!(
            ParsedCache::with_dir(dir.path(), DEFAULT_MAX_DISK_BYTES)
                .get::<String>("bad", t0())
                .is_none()
        );
        assert!(!damaged.exists());
    }

    #[test]
    fn the_disk_part_stays_under_its_cap() {
        let dir = TempDir::new("cache-cap");
        let cache = ParsedCache::with_dir(dir.path(), 2_000);
        let big = "x".repeat(600);
        for i in 0..10 {
            cache.put(
                &format!("k{i}"),
                &big,
                DETAILS_TTL,
                t0() + Duration::seconds(i),
            );
        }
        let total: u64 = fs::read_dir(dir.path().join("ms_catalog"))
            .unwrap()
            .map(|e| e.unwrap().metadata().unwrap().len())
            .sum();
        assert!(total <= 2_000, "{total}");
        // The newest entry is still on disk.
        assert!(
            ParsedCache::with_dir(dir.path(), 2_000)
                .get::<String>("k9", t0() + Duration::seconds(10))
                .is_some()
        );
    }

    #[test]
    fn keys() {
        assert_eq!(search_key(r"PCI\VEN_10EC", 0), r"search:v2:PCI\VEN_10EC:p0");
        assert_eq!(details_key("AB-C"), "details:v1:ab-c");
        assert_eq!(package_key("AB-C"), "package:v1:ab-c");
        assert_ne!(file_name("a"), file_name("b"));
    }
}
