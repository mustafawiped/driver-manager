//! Staging (ARCHITECTURE.md 12.1 step 2): copy each listed file from the app's work folder
//! into the helper's own admin-only `staging\<helper UUID>\<item index>`, hashing while
//! copying, then keep the copies open with sharing that denies write and delete until the
//! item is finished.
//!
//! [`stage`] is the whole procedure over [`SourceFiles`]; `crate::windows` implements that
//! trait with impersonation and reparse-point checks, the tests with memory.

use std::{
    any::Any,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use dm_core::helper_proto::FileDigest;
use sha2::{Digest, Sha256};

use crate::validate::relative_path;

/// The largest single file the helper stages.
pub const MAX_FILE_BYTES: u64 = 2 << 30;
/// The most one item stages in total.
pub const MAX_TOTAL_BYTES: u64 = 8 << 30;

/// Why staging failed. Messages name relative paths only, never a computed hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageError {
    /// The copy's SHA-256 differs from the order (the partial copy is already deleted).
    HashMismatch { path: String },
    /// A source file is missing, a reparse point, outside `source_dir`, or too large.
    Refused { path: String, why: String },
    /// Reading or writing failed.
    Io(String),
}

impl std::fmt::Display for StageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HashMismatch { path } => {
                write!(f, "{path}: the copy does not match the expected SHA-256")
            }
            Self::Refused { path, why } => write!(f, "{path}: {why}"),
            Self::Io(m) => f.write_str(m),
        }
    }
}

/// File access for staging.
pub trait SourceFiles {
    /// Opens `source_dir\rel` for reading as the app's user, refusing reparse points
    /// anywhere from `source_dir` down and a final path outside `source_dir`. Returns the
    /// reader and the file's size.
    fn open_source(
        &self,
        source_dir: &Path,
        rel: &Path,
    ) -> Result<(Box<dyn Read>, u64), StageError>;
    /// Creates the folders of `dest` below `root` (which exists) and the file itself,
    /// failing if it already exists.
    fn create_dest(&self, root: &Path, dest: &Path) -> Result<Box<dyn Write>, StageError>;
    /// Deletes a partial copy.
    fn remove_dest(&self, dest: &Path);
    /// Reopens a finished copy with sharing that denies write and delete; the returned
    /// guard keeps it so until dropped.
    fn lock(&self, dest: &Path) -> Result<Box<dyn Any>, StageError>;
}

/// A staged package; the files stay locked while this lives.
pub struct Staged {
    pub root: PathBuf,
    pub inf: PathBuf,
    /// Total bytes copied.
    pub bytes: u64,
    _locks: Vec<Box<dyn Any>>,
}

impl std::fmt::Debug for Staged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Staged")
            .field("root", &self.root)
            .field("inf", &self.inf)
            .field("bytes", &self.bytes)
            .field("locks", &self._locks.len())
            .finish()
    }
}

/// Copies `src` to `dst`, hashing on the way; stops with `InvalidData` past `limit` bytes.
pub fn copy_hashing(
    src: &mut dyn Read,
    dst: &mut dyn Write,
    limit: u64,
    progress: &mut dyn FnMut(u64),
) -> io::Result<(u64, String)> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0u64;
    loop {
        let n = match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        total += n as u64;
        if total > limit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the file is larger than allowed",
            ));
        }
        hasher.update(&buf[..n]);
        dst.write_all(&buf[..n])?;
        progress(n as u64);
    }
    dst.flush()?;
    Ok((total, hex::encode(hasher.finalize())))
}

/// Stages `files` from `source_dir` into `root` (an empty admin-only folder the helper
/// made). `inf` is the order's INF path (already checked to be among `files`).
pub fn stage(
    fs: &dyn SourceFiles,
    source_dir: &Path,
    files: &[FileDigest],
    inf: &str,
    root: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<Staged, StageError> {
    let mut total = 0u64;
    let mut copied = Vec::with_capacity(files.len());
    for file in files {
        let rel = relative_path(&file.path).map_err(|why| StageError::Refused {
            path: file.path.clone(),
            why,
        })?;
        let (mut reader, size) = fs.open_source(source_dir, &rel)?;
        if size > MAX_FILE_BYTES || total + size > MAX_TOTAL_BYTES {
            return Err(StageError::Refused {
                path: file.path.clone(),
                why: "the package is larger than the helper stages".into(),
            });
        }
        let dest = root.join(&rel);
        let mut writer = fs.create_dest(root, &dest)?;
        let copy = copy_hashing(
            &mut reader,
            &mut writer,
            MAX_FILE_BYTES.min(MAX_TOTAL_BYTES - total),
            progress,
        );
        drop(writer);
        let result = match copy {
            Ok((n, digest)) if digest == file.sha256 => Ok(n),
            Ok(_) => Err(StageError::HashMismatch {
                path: file.path.clone(),
            }),
            Err(e) => Err(StageError::Io(format!("{}: {e}", file.path))),
        };
        match result {
            Ok(n) => {
                total += n;
                copied.push(dest);
            }
            Err(e) => {
                fs.remove_dest(&dest);
                return Err(e);
            }
        }
    }
    let mut locks = Vec::with_capacity(copied.len());
    for dest in &copied {
        locks.push(fs.lock(dest)?);
    }
    let inf_rel = relative_path(inf).map_err(|why| StageError::Refused {
        path: inf.into(),
        why,
    })?;
    Ok(Staged {
        root: root.to_path_buf(),
        inf: root.join(inf_rel),
        bytes: total,
        _locks: locks,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{cell::RefCell, collections::BTreeMap, io::Cursor};

    use super::*;

    pub(crate) fn sha(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    /// Sources and destinations in memory.
    #[derive(Default)]
    pub(crate) struct MemFiles {
        pub sources: BTreeMap<PathBuf, Vec<u8>>,
        pub written: RefCell<BTreeMap<PathBuf, ()>>,
        pub removed: RefCell<Vec<PathBuf>>,
        pub locked: RefCell<Vec<PathBuf>>,
    }

    impl SourceFiles for MemFiles {
        fn open_source(
            &self,
            source_dir: &Path,
            rel: &Path,
        ) -> Result<(Box<dyn Read>, u64), StageError> {
            let bytes =
                self.sources
                    .get(&source_dir.join(rel))
                    .cloned()
                    .ok_or(StageError::Refused {
                        path: rel.display().to_string(),
                        why: "missing".into(),
                    })?;
            let len = bytes.len() as u64;
            Ok((Box::new(Cursor::new(bytes)), len))
        }
        fn create_dest(&self, _root: &Path, dest: &Path) -> Result<Box<dyn Write>, StageError> {
            if self
                .written
                .borrow_mut()
                .insert(dest.to_path_buf(), ())
                .is_some()
            {
                return Err(StageError::Io("exists".into()));
            }
            Ok(Box::new(io::sink()))
        }
        fn remove_dest(&self, dest: &Path) {
            self.written.borrow_mut().remove(dest);
            self.removed.borrow_mut().push(dest.to_path_buf());
        }
        fn lock(&self, dest: &Path) -> Result<Box<dyn Any>, StageError> {
            self.locked.borrow_mut().push(dest.to_path_buf());
            Ok(Box::new(()))
        }
    }

    pub(crate) fn package(dir: &Path) -> (MemFiles, Vec<FileDigest>) {
        let mut fs = MemFiles::default();
        let mut digests = Vec::new();
        for (rel, body) in [
            (r"x64\a.inf", &b"[Version]"[..]),
            (r"x64\a.cat", b"catalog"),
            (r"x64\a.sys", b"driver"),
        ] {
            fs.sources.insert(dir.join(rel), body.to_vec());
            digests.push(FileDigest {
                path: rel.into(),
                sha256: sha(body),
            });
        }
        (fs, digests)
    }

    #[test]
    fn copies_hash_and_lock() {
        let src = Path::new(r"C:\work\j\pkg");
        let root = Path::new(r"C:\ProgramData\DriverManager\staging\u\0");
        let (fs, files) = package(src);
        let mut seen = 0;
        let staged =
            stage(&fs, src, &files, r"x64\a.inf", root, &mut |n| seen += n).expect("staged");
        assert_eq!(staged.inf, root.join(r"x64\a.inf"));
        assert_eq!(staged.bytes, seen);
        assert_eq!(fs.locked.borrow().len(), 3);
    }

    #[test]
    fn a_mismatch_deletes_the_copy_and_names_the_path_only() {
        let src = Path::new(r"C:\work\j\pkg");
        let (fs, mut files) = package(src);
        files[2].sha256 = "0".repeat(64);
        let err = stage(
            &fs,
            src,
            &files,
            r"x64\a.inf",
            Path::new(r"C:\s"),
            &mut |_| {},
        )
        .unwrap_err();
        assert_eq!(
            err,
            StageError::HashMismatch {
                path: r"x64\a.sys".into()
            }
        );
        assert!(!err.to_string().contains(&sha(b"driver")));
        assert_eq!(
            fs.removed.borrow().as_slice(),
            [PathBuf::from(r"C:\s\x64\a.sys")]
        );
        assert!(fs.locked.borrow().is_empty());
    }

    #[test]
    fn missing_files_and_limits_fail() {
        let src = Path::new(r"C:\work\j\pkg");
        let (fs, mut files) = package(src);
        files.push(FileDigest {
            path: "gone.dll".into(),
            sha256: "0".repeat(64),
        });
        assert!(matches!(
            stage(
                &fs,
                src,
                &files,
                r"x64\a.inf",
                Path::new(r"C:\s"),
                &mut |_| {}
            ),
            Err(StageError::Refused { .. })
        ));
        let mut out = Vec::new();
        let err =
            copy_hashing(&mut Cursor::new(vec![0u8; 10]), &mut out, 9, &mut |_| {}).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        let (n, digest) = copy_hashing(&mut Cursor::new(b"abc".to_vec()), &mut out, 3, &mut |_| {})
            .expect("copy");
        assert_eq!(
            (n, digest.as_str()),
            (
                3,
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            )
        );
    }
}
