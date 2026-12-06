//! Fetch pinned package resources once per compilation, including its layout reruns.
use crate::registries::Registries;
use sha2::{Digest, Sha256};
use std::{
    collections::{hash_map::Entry, HashMap},
    io::Read,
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

#[derive(Debug)]
pub enum FetchError {
    Unavailable(String),
    Invalid(String),
}

pub fn matches_checksum(digest: &[u8], checksum: &str) -> bool {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    digest.len() * 2 == checksum.len()
        && digest
            .iter()
            .zip(checksum.as_bytes().as_chunks::<2>().0)
            .all(|(&byte, pair)| *pair == [HEX[(byte >> 4) as usize], HEX[(byte & 15) as usize]])
}

pub(super) fn read_url(url: &str, size: usize, timeout: u64) -> Result<Vec<u8>, String> {
    let response = minreq::get(url)
        .with_follow_redirects(false)
        .with_timeout(timeout)
        .send_lazy()
        .map_err(|e| e.to_string())?;
    if response.status_code != 200 {
        return Err(format!("HTTP {}", response.status_code));
    }
    let mut bytes = Vec::with_capacity(size);
    response
        .take((size + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

impl Resource {
    fn verify(&self, bytes: &[u8]) -> bool {
        bytes.len() == self.size && matches_checksum(&Sha256::digest(bytes), self.sha256)
    }

    fn download(&self, package: &Package, registries: &Registries) -> Result<Vec<u8>, FetchError> {
        self.download_with(package, registries, |url, size| read_url(url, size, 4))
    }

    fn download_with(
        &self,
        package: &Package,
        registries: &Registries,
        mut request: impl FnMut(&str, usize) -> Result<Vec<u8>, String>,
    ) -> Result<Vec<u8>, FetchError> {
        if let Some(bytes) = registries
            .cache
            .read_verified(self.sha256, self.size, |bytes| self.verify(bytes))
        {
            return Ok(bytes);
        }
        let mut failures = Vec::new();
        let mut invalid = false;
        for mirror in registries.ctan_roots() {
            let url = format!("{mirror}/{}/{}", package.ctan_path, self.path);
            let result = match request(&url, self.size) {
                Ok(bytes) if self.verify(&bytes) => {
                    registries.cache.store(self.sha256, &bytes);
                    return Ok(bytes);
                }
                Ok(_) => {
                    invalid = true;
                    "size or SHA-256 mismatch".into()
                }
                Err(e) => e,
            };
            failures.push(format!("{mirror}: {result}"));
        }
        if failures.is_empty() {
            failures.push("icon resources require a CTAN root in the registry list".into());
        }
        let message = format!(
            "{} {} ({}): {}",
            package.name,
            package.version,
            self.path,
            failures.join("; ")
        );
        Err(if invalid {
            FetchError::Invalid(message)
        } else {
            FetchError::Unavailable(message)
        })
    }
}

type Fetch = fn(&Resource, &Package, &Registries) -> Result<Vec<u8>, FetchError>;

pub struct Downloads {
    pub styles: crate::package_styles::Styles,
    resources: HashMap<(&'static str, &'static str, &'static str), Option<Vec<u8>>>,
    fetch: Fetch,
    pub warning: Option<String>,
}

impl Default for Downloads {
    fn default() -> Self {
        Self {
            styles: Default::default(),
            resources: HashMap::new(),
            fetch: Resource::download,
            warning: None,
        }
    }
}

impl Downloads {
    #[cfg(test)]
    pub fn with_fetch(fetch: Fetch) -> Self {
        Self {
            fetch,
            ..Self::default()
        }
    }

    pub fn get(&mut self, package: &Package, resource: &Resource) -> Result<Option<&[u8]>, String> {
        let key = (package.name, package.version, resource.path);
        let value = match self.resources.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let bytes = match (self.fetch)(resource, package, &self.styles.registries) {
                    Ok(bytes) => Some(bytes),
                    Err(FetchError::Invalid(message)) => return Err(message),
                    Err(FetchError::Unavailable(reason)) => {
                        self.warning.get_or_insert_with(|| format!(
                            "using '?' for unavailable package icons in this document. Rebuild when connected. {reason}"
                        ));
                        None
                    }
                };
                entry.insert(bytes)
            }
        };
        Ok(value.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_resources_check_both_length_and_digest() {
        let resource = Resource {
            path: "example",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        assert!(resource.verify(b"abc"));
        assert!(!resource.verify(b"abcd"));
        assert!(!resource.verify(b"bad"));
    }
    #[test]
    fn icon_resources_use_only_configured_roots_and_skip_an_invalid_copy() {
        let registries = Registries::configured(
            &[],
            Some("https://a.test/CTAN, https://frozen.test/archive, https://b.test".as_ref()),
        )
        .unwrap();
        let resource = Resource {
            path: "font.otf",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let package = Package {
            name: "test",
            version: "1",
            ctan_path: "fonts/test",
        };
        let mut urls = Vec::new();
        let result = resource
            .download_with(&package, &registries, |url, _| {
                urls.push(url.to_owned());
                Ok(if urls.len() == 1 { b"bad" } else { b"abc" }.to_vec())
            })
            .unwrap();
        assert_eq!(result, b"abc");
        assert_eq!(
            urls,
            [
                "https://a.test/CTAN/fonts/test/font.otf",
                "https://b.test/fonts/test/font.otf"
            ]
        );
        let err = resource
            .download_with(&package, &registries, |url, _| {
                if url.starts_with("https://a.test/") {
                    Ok(b"bad".to_vec())
                } else {
                    Err("HTTP 404".into())
                }
            })
            .unwrap_err();
        assert!(matches!(err, FetchError::Invalid(_)));
    }
    #[test]
    fn cached_icons_are_verified_and_never_hide_new_registry_settings_or_failed_downloads() {
        let temp = tempfile::tempdir().unwrap();
        let settings = |root: &'static str| {
            let mut registries = Registries::configured(&[], Some(root.as_ref())).unwrap();
            registries.set_cache_directory(temp.path());
            registries
        };
        let resource = Resource {
            path: "sample",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let package = Package {
            name: "sample",
            version: "1",
            ctan_path: "fonts/sample",
        };
        let first = settings("https://a.test");
        assert!(matches!(
            resource.download_with(&package, &first, |_, _| Err("timeout".into())),
            Err(FetchError::Unavailable(_))
        ));
        assert!(matches!(
            resource.download_with(&package, &first, |_, _| Ok(b"bad".to_vec())),
            Err(FetchError::Invalid(_))
        ));
        resource
            .download_with(&package, &first, |_, _| Ok(b"abc".to_vec()))
            .unwrap();
        let next = settings("https://a.test");
        assert_eq!(
            resource
                .download_with(&package, &next, |_, _| panic!("repeat download"))
                .unwrap(),
            b"abc"
        );
        assert!(matches!(
            resource.download_with(
                &package,
                &settings("https://b.test/archive"),
                |_, _| panic!("archive cannot serve icons")
            ),
            Err(FetchError::Unavailable(_))
        ));
        let stored = next.cache.directory.as_ref().unwrap().join(resource.sha256);
        for corrupt in [b"bad".as_slice(), b"truncated!"] {
            std::fs::write(&stored, corrupt).unwrap();
            assert_eq!(
                resource
                    .download_with(&package, &next, |_, _| Ok(b"abc".to_vec()))
                    .unwrap(),
                b"abc"
            );
            assert_eq!(std::fs::read(&stored).unwrap(), b"abc");
        }
    }
}
