//! Resolve runtime style paths through the pinned CTAN TeX Live registry.
use std::{collections::HashMap, io::Read, sync::OnceLock};

use crate::registries::Registries;
use lzma_rust2::XzReader;
use sha2::{Digest, Sha512};

const MIB: usize = 1024 * 1024;
const ARCHIVE_LIMIT: usize = 4 * MIB;
const TAR_LIMIT: usize = 16 * MIB;
const SOURCE_LIMIT: usize = 4 * MIB;
const BUNDLE_LIMIT: usize = 32;

#[derive(Clone, Copy)]
struct Archive {
    name: &'static str,
    revision: u32,
    size: usize,
    checksum: &'static str,
}

#[derive(Clone, Copy)]
struct Style {
    archive: Archive,
    path: &'static str,
}

struct Registry {
    snapshots: Vec<&'static str>,
    styles: HashMap<&'static str, Style>,
}

fn registry() -> &'static Registry {
    static TEXT: OnceLock<String> = OnceLock::new();
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let text = TEXT.get_or_init(|| {
            let bytes = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
                include_bytes!("../assets/package-index.zlib"),
                2 * MIB,
            )
            .expect("valid built-in TeX Live index");
            String::from_utf8(bytes).expect("UTF-8 TeX Live index")
        });
        let mut styles = HashMap::new();
        let (header, rows) = text
            .split_once("\n\n")
            .expect("registry header and package rows");
        // The first line pins the source catalogue for the maintenance tool.
        let snapshots = header.lines().skip(1).collect();
        for row in rows.lines() {
            let mut fields = row.split_ascii_whitespace();
            let archive = Archive {
                name: fields.next().unwrap(),
                revision: fields.next().unwrap().parse().unwrap(),
                size: fields.next().unwrap().parse().unwrap(),
                checksum: fields.next().unwrap(),
            };
            for path in fields {
                let name = path
                    .rsplit('/')
                    .next()
                    .unwrap()
                    .strip_suffix(".sty")
                    .unwrap();
                styles.insert(name, Style { archive, path });
            }
        }
        Registry { snapshots, styles }
    })
}

type Files = HashMap<String, Vec<u8>>;

fn unpack(bytes: &[u8], budget: usize) -> Result<Files, String> {
    let mut data = Vec::new();
    XzReader::new_mem_limit(bytes, false, 32 * 1024)
        .take((TAR_LIMIT + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > TAR_LIMIT {
        return Err("uncompressed package archive exceeds 16 MiB".into());
    }
    let mut remaining = budget;
    let mut files = Files::new();
    let mut tar = tar::Archive::new(&data[..]);
    for item in tar.entries().map_err(|e| e.to_string())? {
        let mut entry = item.map_err(|e| e.to_string())?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path_bytes();
        let Ok(path) = std::str::from_utf8(&path) else {
            continue;
        };
        let path = path.strip_prefix("texmf-dist/").unwrap_or(path);
        if !(path.starts_with("tex/latex/") || path.starts_with("tex/generic/"))
            || !matches!(
                path.rsplit_once('.'),
                Some((_, "sty" | "tex" | "def" | "cfg"))
            )
            || path.split('/').any(|part| !valid_component(part))
        {
            continue;
        }
        let path = path.to_owned();
        let len = usize::try_from(entry.size()).map_err(|_| "invalid file size")?;
        remaining = remaining
            .checked_sub(len)
            .ok_or("package sources exceed 4 MiB per compilation")?;
        let mut contents = Vec::with_capacity(len);
        entry
            .read_to_end(&mut contents)
            .map_err(|e| e.to_string())?;
        if files.insert(path, contents).is_some() {
            return Err("duplicate package file".into());
        }
    }
    Ok(files)
}

pub fn valid_component(part: &str) -> bool {
    !part.is_empty()
        && !matches!(part, "." | "..")
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.+".contains(&b))
}

impl Archive {
    fn verify(self, bytes: &[u8]) -> bool {
        bytes.len() == self.size
            && crate::package_downloads::matches_checksum(&Sha512::digest(bytes), self.checksum)
    }

    fn fetch(self, budget: usize, registries: &Registries) -> Result<Files, String> {
        self.fetch_with(budget, registries, |url, size| {
            crate::package_downloads::read_url(url, size, 8)
        })
    }

    fn fetch_with(
        self,
        budget: usize,
        registries: &Registries,
        mut request: impl FnMut(&str, usize) -> Result<Vec<u8>, String>,
    ) -> Result<Files, String> {
        if self.size > ARCHIVE_LIMIT {
            return Err("compressed package archive exceeds 4 MiB".into());
        }
        if let Some(bytes) = registries
            .cache
            .read_verified(self.checksum, self.size, |bytes| self.verify(bytes))
        {
            return unpack(&bytes, budget);
        }
        let mut failures = Vec::new();
        for url in registries.archive_urls(self.name, self.revision, &registry().snapshots) {
            let reason = match request(&url, self.size) {
                Ok(bytes) if self.verify(&bytes) => {
                    registries.cache.store(self.checksum, &bytes);
                    return unpack(&bytes, budget);
                }
                Ok(_) => "package size or SHA-512 mismatch".into(),
                Err(e) => e,
            };
            failures.push(format!("{url}: {reason}"));
        }
        Err(failures.join("; "))
    }
}

pub struct Styles {
    archives: HashMap<&'static str, Files>,
    remaining: usize,
    pub(crate) registries: Registries,
    fetch: fn(Archive, usize, &Registries) -> Result<Files, String>,
}

impl Default for Styles {
    fn default() -> Self {
        Self {
            archives: HashMap::new(),
            remaining: SOURCE_LIMIT,
            registries: Registries::default(),
            fetch: Archive::fetch,
        }
    }
}

impl Styles {
    pub fn load(&mut self, name: &str) -> Result<(&'static str, &'static str, &[u8]), String> {
        let missing =
            || format!("unsupported package {name}: place a compatible {name}.sty in the project");
        if !valid_component(name) {
            return Err(missing());
        }
        let style = registry().styles.get(name).ok_or_else(missing)?;
        let bundle = style.archive.name;
        if !self.archives.contains_key(bundle) {
            if self.archives.len() >= BUNDLE_LIMIT {
                return Err("downloaded package count limit exceeded".into());
            }
            let files = (self.fetch)(style.archive, self.remaining, &self.registries).map_err(|reason| {
                format!("cannot load {name}.sty from TeX Live package {bundle}: {reason}. Place a compatible {name}.sty in the project for an offline build.")
            })?;
            self.remaining -= files.values().map(Vec::len).sum::<usize>();
            self.archives.insert(bundle, files);
        }
        Ok((bundle, style.path, self.file(bundle, style.path)?))
    }

    pub fn file(&self, bundle: &str, path: &str) -> Result<&[u8], String> {
        self.archives
            .get(bundle)
            .and_then(|files| files.get(path))
            .map(Vec::as_slice)
            .ok_or_else(|| format!("file {path} is missing from TeX Live package {bundle}"))
    }
}

#[cfg(test)]
#[path = "../tests/support/package_styles.rs"]
mod tests;
