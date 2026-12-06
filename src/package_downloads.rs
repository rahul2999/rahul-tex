//! Fetch pinned package resources once per compilation, including its layout reruns.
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

const MIRRORS: [&str; 2] = [
    "https://ctan.math.illinois.edu",
    "https://mirrors.ibiblio.org/CTAN",
];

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

impl Resource {
    fn verify(&self, bytes: &[u8]) -> bool {
        bytes.len() == self.size && matches_checksum(&Sha256::digest(bytes), self.sha256)
    }

    fn download(&self, package: &Package) -> Result<Vec<u8>, FetchError> {
        let mut failures = Vec::new();
        let mut invalid = false;
        for mirror in MIRRORS {
            let url = format!("{mirror}/{}/{}", package.ctan_path, self.path);
            let response = minreq::get(url)
                .with_follow_redirects(false)
                .with_timeout(4)
                .send_lazy();
            let result = match response {
                Ok(r) if r.status_code == 200 => {
                    let mut bytes = Vec::with_capacity(self.size);
                    match r.take(self.size as u64 + 1).read_to_end(&mut bytes) {
                        Ok(_) if self.verify(&bytes) => return Ok(bytes),
                        Ok(_) => {
                            invalid = true;
                            "size or SHA-256 mismatch".into()
                        }
                        Err(e) => e.to_string(),
                    }
                }
                Ok(r) => format!("HTTP {}", r.status_code),
                Err(e) => e.to_string(),
            };
            failures.push(format!("{mirror}: {result}"));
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

type Fetch = fn(&Resource, &Package) -> Result<Vec<u8>, FetchError>;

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
                let bytes = match (self.fetch)(resource, package) {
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
}
