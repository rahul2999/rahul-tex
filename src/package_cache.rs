//! A best-effort cache of pinned downloads for one editor session.
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;

#[derive(Default)]
pub struct PackageCache {
    pub directory: Option<PathBuf>,
}

impl PackageCache {
    pub fn read_verified(
        &self,
        checksum: &str,
        size: usize,
        verify: impl FnOnce(&[u8]) -> bool,
    ) -> Option<Vec<u8>> {
        let path = self.directory.as_ref()?.join(checksum);
        let meta = fs::symlink_metadata(&path).ok()?;
        if !meta.is_file() || meta.len() != size as u64 {
            return None;
        }
        let mut bytes = Vec::with_capacity(size);
        File::open(path)
            .ok()?
            .take(size as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        verify(&bytes).then_some(bytes)
    }

    // The caller has already verified the size and digest. Publish a whole
    // file in one rename so concurrent compiler processes can share the cache.
    pub fn store(&self, checksum: &str, bytes: &[u8]) {
        let Some(dir) = &self.directory else { return };
        if let Err(e) = fs::create_dir(dir) {
            if e.kind() != ErrorKind::AlreadyExists {
                return;
            }
        }
        let temp = dir.join(format!("{checksum}.{}.tmp", std::process::id()));
        let Ok(mut file) = File::create_new(&temp) else {
            return;
        };
        let written = file.write_all(bytes);
        drop(file);
        if written.is_err() || fs::rename(&temp, dir.join(checksum)).is_err() {
            let _ = fs::remove_file(temp);
        }
    }
}
