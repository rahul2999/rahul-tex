use crate::package_cache::PackageCache;
use sha2::{Digest, Sha256};
use std::{ffi::OsStr, fmt::Write, path::Path};

const DEFAULTS: &str = include_str!("../assets/ctan-mirrors.txt");

#[derive(Default)]
pub struct Registries {
    custom: Vec<String>,
    pub cache: PackageCache,
}

impl Registries {
    pub fn configured(flags: &[&OsStr], environment: Option<&OsStr>) -> Result<Self, String> {
        let mut registries = Self::default();
        if !flags.is_empty() {
            for flag in flags {
                registries.add(flag.to_str().ok_or("Registry URLs must be valid UTF-8")?)?;
            }
        } else if let Some(value) = environment {
            let value = value
                .to_str()
                .ok_or("RAHUL_TEX_REGISTRIES must be valid UTF-8")?;
            if !value.trim().is_empty() {
                for url in value.split(',') {
                    registries.add(url.trim())?;
                }
            }
        }
        Ok(registries)
    }

    fn add(&mut self, url: &str) -> Result<(), String> {
        let invalid = "Expected an HTTPS CTAN registry root or TeX Live archive directory";
        let url = url.trim_end_matches('/');
        let rest = url.strip_prefix("https://").ok_or(invalid)?;
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let (host, port) = authority.split_once(':').unwrap_or((authority, "443"));
        if host.is_empty()
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            || !port.bytes().all(|b| b.is_ascii_digit())
            || !matches!(port.parse::<u16>(), Ok(1..))
            || !path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/-._~%+".contains(&b))
            || path.split('/').any(|part| matches!(part, "." | ".."))
        {
            return Err(invalid.into());
        }
        if !self.custom.iter().any(|entry| entry == url) {
            self.custom.push(url.to_owned());
        }
        Ok(())
    }

    pub fn set_cache_directory(&mut self, directory: &Path) {
        if !directory.is_absolute() {
            return;
        }
        // A custom registry list must never inherit a previous list's results.
        let mut scope = Sha256::new();
        scope.update([u8::from(self.uses_defaults())]);
        for root in self.roots() {
            scope.update(root.as_bytes());
            scope.update([0]);
        }
        let mut namespace = String::with_capacity(64);
        for byte in scope.finalize() {
            write!(namespace, "{byte:02x}").expect("writing to a string");
        }
        self.cache.directory = Some(directory.join(namespace));
    }

    pub fn uses_defaults(&self) -> bool {
        self.custom.is_empty()
    }

    fn roots(&self) -> impl Iterator<Item = &str> {
        self.custom
            .iter()
            .map(String::as_str)
            .chain(DEFAULTS.lines().filter(|_| self.uses_defaults()))
    }

    pub fn ctan_roots(&self) -> impl Iterator<Item = &str> {
        self.roots().filter(|root| !root.ends_with("/archive"))
    }

    pub fn archive_urls<'a>(
        &'a self,
        name: &'a str,
        revision: u32,
        snapshots: &'a [&str],
    ) -> impl Iterator<Item = String> + 'a {
        let configured = self.roots().map(move |root| {
            if root.ends_with("/archive") {
                format!("{root}/{name}.tar.xz")
            } else {
                format!("{root}/systems/texlive/tlnet/archive/{name}.r{revision}.tar.xz")
            }
        });
        let retained = snapshots
            .iter()
            .filter(|_| self.uses_defaults())
            .map(move |snapshot| format!("{snapshot}/archive/{name}.tar.xz"));
        configured.chain(retained)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_preserves_order_and_flags_replace_the_entire_environment_list() {
        let flags = [
            OsStr::new("https://z.test:8443/ctan/"),
            OsStr::new("https://a.test"),
            OsStr::new("https://z.test:8443/ctan"),
        ];
        let roots =
            Registries::configured(&flags, Some(OsStr::new("invalid environment"))).unwrap();
        assert_eq!(
            roots.roots().collect::<Vec<_>>(),
            ["https://z.test:8443/ctan", "https://a.test"]
        );
        let roots =
            Registries::configured(&[], Some(OsStr::new("https://b.test, https://a.test/")))
                .unwrap();
        assert_eq!(
            roots.roots().collect::<Vec<_>>(),
            ["https://b.test", "https://a.test"]
        );
        for value in [None, Some(OsStr::new(""))] {
            assert!(Registries::configured(&[], value).unwrap().uses_defaults());
        }
    }

    #[test]
    fn malformed_roots_fail_without_echoing_credentials() {
        for invalid in [
            "http://a.test",
            "/tmp/ctan",
            "https://",
            "https://user:secret@a.test",
            "https://a.test?token=secret",
            "https://a.test/ctan#fragment",
            "https://a.test:no-port",
            "https://a.test:65536",
            "https://a.test/../path",
            "https://a.test/dir\nheader",
            "https://a.test,",
        ] {
            let err = Registries::configured(&[], Some(OsStr::new(invalid)))
                .err()
                .unwrap();
            assert!(err.contains("HTTPS CTAN registry root") && !err.contains("secret"));
        }
    }
}
