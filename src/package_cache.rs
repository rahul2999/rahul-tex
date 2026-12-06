//! Versioned resources from the compiler's package catalog. Documents supply no URLs.
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub struct Package {
    pub name: &'static str,
    pub version: &'static str,
    pub ctan_path: &'static str,
}

pub struct Resource {
    pub path: &'static str,
    pub size: usize,
    pub sha256: &'static str,
}

const MIRRORS: [&str; 2] = [
    "https://ctan.math.illinois.edu",
    "https://mirrors.ibiblio.org/CTAN",
];

fn cache_root() -> Option<PathBuf> {
    let path = |var| {
        env::var_os(var)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = if cfg!(windows) {
        path("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        path("HOME").map(|p| p.join("Library/Caches"))
    } else {
        path("XDG_CACHE_HOME").or_else(|| path("HOME").map(|p| p.join(".cache")))
    };
    if env::var_os("RAHUL_TEX_CACHE_DIR").is_some() {
        path("RAHUL_TEX_CACHE_DIR")
    } else {
        base.map(|p| p.join("rahul-tex"))
    }
}

fn read_limited(reader: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "package resource exceeds its size limit",
        ));
    }
    Ok(bytes)
}

impl Resource {
    fn matches(&self, bytes: &[u8]) -> bool {
        bytes.len() == self.size && format!("{:x}", Sha256::digest(bytes)) == self.sha256
    }

    fn download(&self, package: &Package) -> Result<Vec<u8>, String> {
        let mut errors = Vec::new();
        for mirror in MIRRORS {
            let url = format!("{mirror}/{}/{}", package.ctan_path, self.path);
            let result = minreq::get(&url)
                .with_follow_redirects(false)
                .with_timeout(15)
                .send_lazy()
                .map_err(|e| e.to_string())
                .and_then(|r| match r.status_code {
                    200 => read_limited(r, self.size).map_err(|e| e.to_string()),
                    status => Err(format!("HTTP {status}")),
                });
            match result {
                Ok(bytes) if self.matches(&bytes) => return Ok(bytes),
                Ok(_) => errors.push(format!("{mirror}: checksum mismatch")),
                Err(e) => errors.push(format!("{mirror}: {e}")),
            }
        }
        Err(errors.join("; "))
    }

    fn cached(
        &self,
        path: &Path,
        offline: bool,
        fetch: impl FnOnce() -> Result<Vec<u8>, String>,
    ) -> Result<Vec<u8>, String> {
        let prior = match fs::File::open(path) {
            Ok(f) => match read_limited(f, self.size) {
                Ok(data) if self.matches(&data) => return Ok(data),
                _ => "cached file failed verification",
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => "missing cached file",
            Err(e) => return Err(e.to_string()),
        };
        if offline {
            return Err(format!("{prior} in offline mode: {}", path.display()));
        }
        let bytes = fetch()?;
        if !self.matches(&bytes) {
            return Err("download failed checksum verification".into());
        }
        let dir = path.parent().ok_or("missing cache directory")?;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        // Concurrent readers see only a complete, digest-verified file.
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        tmp.write_all(&bytes).map_err(|e| e.to_string())?;
        tmp.persist(path).map_err(|e| e.to_string())?;
        Ok(bytes)
    }

    pub fn load(&self, package: &Package) -> Result<(PathBuf, Vec<u8>), String> {
        if let Some(dir) = env::var_os("RAHUL_TEX_PACKAGE_DIR") {
            let root = PathBuf::from(dir);
            if !root.is_absolute() {
                return Err("RAHUL_TEX_PACKAGE_DIR must be an absolute directory".into());
            }
            let path = root.join(package.name).join(self.path);
            let result = fs::File::open(&path)
                .and_then(|f| read_limited(f, 4 * 1024 * 1024))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            return Ok((path, result));
        }
        let path = cache_root()
            .ok_or("set RAHUL_TEX_CACHE_DIR to an absolute writable directory")?
            .join("packages")
            .join(package.name)
            .join(package.version)
            .join(self.path);
        let bytes = self
            .cached(
                &path,
                env::var_os("RAHUL_TEX_OFFLINE").as_deref() == Some(std::ffi::OsStr::new("1")),
                || self.download(package),
            )
            .map_err(|e| format!("{} {} ({}): {e}", package.name, package.version, self.path))?;
        Ok((path, bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_warm_corrupt_and_failed_fetches() {
        let file = Resource {
            path: "test",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("cache/test");
        assert!(file
            .cached(&path, true, || panic!())
            .unwrap_err()
            .contains("missing"));
        assert!(file.cached(&path, false, || Ok(b"bad".to_vec())).is_err());
        assert!(!path.exists());
        assert_eq!(
            file.cached(&path, false, || Ok(b"abc".to_vec())).unwrap(),
            b"abc"
        );
        assert_eq!(file.cached(&path, true, || panic!()).unwrap(), b"abc");
        fs::write(&path, b"longer").unwrap();
        assert!(file
            .cached(&path, true, || panic!())
            .unwrap_err()
            .contains("verification"));
        assert!(file
            .cached(&path, false, || Err("network unavailable".into()))
            .is_err());
        assert_eq!(
            file.cached(&path, false, || Ok(b"abc".to_vec())).unwrap(),
            b"abc"
        );
        assert_eq!(fs::read(&path).unwrap(), b"abc");
    }
    #[test]
    fn concurrent_first_builds_publish_complete_resources() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("test");
        let file = Resource {
            path: "test",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let downloading = std::sync::Barrier::new(2);
        std::thread::scope(|threads| {
            for _ in 0..2 {
                threads.spawn(|| {
                    let bytes = file
                        .cached(&path, false, || {
                            downloading.wait();
                            Ok(b"abc".to_vec())
                        })
                        .unwrap();
                    assert_eq!(bytes, b"abc");
                });
            }
        });
        assert_eq!(file.cached(&path, true, || panic!()).unwrap(), b"abc");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
}
