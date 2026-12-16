//! An Office file's ZIP package, read once under limits before any converter looks at it
//! (design D3 of `office-import-templates`): the file is untrusted, so every size is counted
//! while decompressing rather than taken from headers that may lie, and an archive built to
//! exhaust memory (a zip bomb) is refused before its parts are used.
//!
//! Relationships (`_rels/*.rels`) are read here too: a target inside the package is resolved
//! against its part's folder and must stay in the package; an external target is kept as text,
//! never opened.

use std::collections::BTreeMap;
use std::io::Read;

use super::xml::{self, Element};
use super::ImportRefusal;

/// What an import reads at most. Tests pass smaller ones.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limits {
    /// The file as given.
    pub file: usize,
    pub entries: usize,
    /// One part, decompressed.
    pub part: u64,
    /// Every part together, decompressed.
    pub total: u64,
    /// Decompressed over compressed size, for parts larger than [`RATIO_FLOOR`].
    pub ratio: u64,
}

pub(super) const LIMITS: Limits = Limits {
    file: 50 * 1024 * 1024,
    entries: 5_000,
    part: 64 * 1024 * 1024,
    total: 256 * 1024 * 1024,
    ratio: 200,
};

/// Small parts are not held to the ratio: a few kilobytes of repeated XML compress very well
/// and cannot exhaust anything.
const RATIO_FLOOR: u64 = 1024 * 1024;

/// The first bytes of an OLE compound file: a password-protected OOXML file, or an old binary
/// `.doc`, `.ppt` or `.xls`.
const OLE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Every part of a package, decompressed, by its name (`word/document.xml`).
pub(super) struct Package {
    parts: BTreeMap<String, Vec<u8>>,
}

/// One relationship of a part.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rel {
    pub kind: String,
    /// A part's name inside the package, or an outside address when `external`.
    pub target: String,
    pub external: bool,
}

impl Package {
    /// Reads `bytes` as a package, refusing it when it breaks one of `limits`.
    pub(super) fn open(bytes: &[u8], limits: &Limits) -> Result<Self, ImportRefusal> {
        if bytes.len() > limits.file {
            return Err(ImportRefusal::TooLarge);
        }
        if bytes.starts_with(&OLE) {
            return Err(ImportRefusal::Protected);
        }
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map_err(|_| ImportRefusal::Damaged)?;
        if zip.len() > limits.entries {
            return Err(ImportRefusal::TooLarge);
        }
        // Overlapping entries are how a small archive unpacks to a huge one without nesting.
        if zip.has_duplicate_names() || zip.has_overlapping_entries().unwrap_or(true) {
            return Err(ImportRefusal::Unsafe);
        }
        let mut parts = BTreeMap::new();
        let mut total = 0u64;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|_| ImportRefusal::Damaged)?;
            if entry.encrypted() {
                return Err(ImportRefusal::Protected);
            }
            let name = entry
                .name()
                .map_err(|_| ImportRefusal::Damaged)?
                .into_owned();
            if entry.is_dir() {
                continue;
            }
            if !inside(&name) {
                return Err(ImportRefusal::Unsafe);
            }
            let compressed = entry.compressed_size().max(1);
            let mut data = Vec::new();
            (&mut entry)
                .take(limits.part + 1)
                .read_to_end(&mut data)
                .map_err(|_| ImportRefusal::Damaged)?;
            let size = data.len() as u64;
            if size > limits.part {
                return Err(ImportRefusal::TooLarge);
            }
            if size > RATIO_FLOOR && size / compressed > limits.ratio {
                return Err(ImportRefusal::Unsafe);
            }
            total += size;
            if total > limits.total {
                return Err(ImportRefusal::TooLarge);
            }
            parts.insert(name, data);
        }
        Ok(Self { parts })
    }

    pub(super) fn has(&self, name: &str) -> bool {
        self.parts.contains_key(name)
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }

    pub(super) fn bytes(&self, name: &str) -> Option<&[u8]> {
        self.parts.get(name).map(Vec::as_slice)
    }

    /// Part `name` as an element tree; `Ok(None)` when the package has no such part.
    pub(super) fn xml(&self, name: &str) -> Result<Option<Element>, ImportRefusal> {
        self.bytes(name).map(xml::parse).transpose()
    }

    /// The relationships of part `name`, by id: `word/document.xml` reads
    /// `word/_rels/document.xml.rels`. A part without relationships has none.
    pub(super) fn rels(&self, name: &str) -> Result<BTreeMap<String, Rel>, ImportRefusal> {
        let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
        let rels_name = if folder.is_empty() {
            format!("_rels/{file}.rels")
        } else {
            format!("{folder}/_rels/{file}.rels")
        };
        let mut out = BTreeMap::new();
        let Some(root) = self.xml(&rels_name)? else {
            return Ok(out);
        };
        for rel in root.all("Relationship") {
            let (Some(id), Some(target)) = (rel.attr("Id"), rel.attr("Target")) else {
                continue;
            };
            let external = rel.attr("TargetMode") == Some("External");
            let target = if external {
                target.to_string()
            } else {
                match resolve(folder, target) {
                    Some(t) => t,
                    None => continue,
                }
            };
            out.insert(
                id.to_string(),
                Rel {
                    kind: rel
                        .attr("Type")
                        .and_then(|t| t.rsplit('/').next())
                        .unwrap_or_default()
                        .to_string(),
                    target,
                    external,
                },
            );
        }
        Ok(out)
    }
}

/// Whether a part's name stays inside the package: relative, no `..`, no backslash.
fn inside(name: &str) -> bool {
    !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains(':')
        && name.split('/').all(|seg| seg != ".." && seg != ".")
}

/// An internal target resolved against `folder`, or `None` when it climbs out of the package.
/// A target starting with `/` is from the package's root.
pub(super) fn resolve(folder: &str, target: &str) -> Option<String> {
    let mut segments: Vec<&str> = if target.starts_with('/') || folder.is_empty() {
        Vec::new()
    } else {
        folder.split('/').collect()
    };
    for seg in target.trim_start_matches('/').split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segments.pop()?;
            }
            s => segments.push(s),
        }
    }
    let joined = segments.join("/");
    (!joined.is_empty() && inside(&joined)).then_some(joined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::toolkit::office_import::zip_of;

    #[test]
    fn a_small_package_reads_back() {
        let bytes = zip_of(&[("a/b.xml", b"<x/>"), ("c.txt", b"hi")]);
        let p = Package::open(&bytes, &LIMITS).unwrap();
        assert_eq!(p.names().collect::<Vec<_>>(), ["a/b.xml", "c.txt"]);
        assert_eq!(p.bytes("c.txt"), Some(&b"hi"[..]));
        assert!(p.has("a/b.xml") && !p.has("nope"));
    }

    #[test]
    fn a_huge_file_is_refused_before_reading() {
        let big = vec![0u8; LIMITS.file + 1];
        assert!(matches!(
            Package::open(&big, &LIMITS),
            Err(ImportRefusal::TooLarge)
        ));
    }

    #[test]
    fn a_zip_bomb_is_refused() {
        // 20 MiB of zeros deflate to about 20 KiB: a ratio near 1000.
        let zeros = vec![0u8; 20 * 1024 * 1024];
        let bytes = zip_of(&[("word/document.xml", &zeros)]);
        assert!(bytes.len() < 100 * 1024);
        assert!(matches!(
            Package::open(&bytes, &LIMITS),
            Err(ImportRefusal::Unsafe)
        ));
    }

    #[test]
    fn sizes_past_the_limits_are_refused() {
        let small = Limits {
            file: 1 << 20,
            entries: 3,
            part: 1000,
            total: 1500,
            ratio: 200,
        };
        let four = zip_of(&[("a", b"1"), ("b", b"2"), ("c", b"3"), ("d", b"4")]);
        assert!(matches!(
            Package::open(&four, &small),
            Err(ImportRefusal::TooLarge)
        ));
        let part = zip_of(&[("a", &[7u8; 1001])]);
        assert!(matches!(
            Package::open(&part, &small),
            Err(ImportRefusal::TooLarge)
        ));
        let total = zip_of(&[("a", &[7u8; 800]), ("b", &[8u8; 800])]);
        assert!(matches!(
            Package::open(&total, &small),
            Err(ImportRefusal::TooLarge)
        ));
    }

    #[test]
    fn protected_damaged_and_climbing_files_are_refused() {
        let mut ole = OLE.to_vec();
        ole.extend_from_slice(&[0; 600]);
        assert!(matches!(
            Package::open(&ole, &LIMITS),
            Err(ImportRefusal::Protected)
        ));
        assert!(matches!(
            Package::open(b"not a zip at all", &LIMITS),
            Err(ImportRefusal::Damaged)
        ));
        let climbing = zip_of(&[("../evil.xml", b"<x/>")]);
        assert!(matches!(
            Package::open(&climbing, &LIMITS),
            Err(ImportRefusal::Unsafe)
        ));
    }

    #[test]
    fn relationships_resolve_inside_and_keep_external_targets_as_text() {
        let rels = br#"<?xml version="1.0"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Id="rId1" Type="http://x/image" Target="media/a.png"/>
 <Relationship Id="rId2" Type="http://x/hyperlink" Target="https://example.com/?a=1&amp;b=2" TargetMode="External"/>
 <Relationship Id="rId3" Type="http://x/slide" Target="../slides/slide2.xml"/>
 <Relationship Id="rId4" Type="http://x/bad" Target="../../../etc/passwd"/>
</Relationships>"#;
        let bytes = zip_of(&[("ppt/slides/_rels/slide1.xml.rels", rels)]);
        let p = Package::open(&bytes, &LIMITS).unwrap();
        let r = p.rels("ppt/slides/slide1.xml").unwrap();
        assert_eq!(r["rId1"].target, "ppt/slides/media/a.png");
        assert_eq!(r["rId1"].kind, "image");
        assert!(r["rId2"].external);
        assert_eq!(r["rId2"].target, "https://example.com/?a=1&b=2");
        assert_eq!(r["rId3"].target, "ppt/slides/slide2.xml");
        assert!(
            !r.contains_key("rId4"),
            "a target that climbs out is dropped"
        );
        assert!(p.rels("word/document.xml").unwrap().is_empty());
    }

    #[test]
    fn targets_resolve_against_their_folder() {
        assert_eq!(
            resolve("word", "media/i.png").as_deref(),
            Some("word/media/i.png")
        );
        assert_eq!(
            resolve("ppt/slides", "../media/i.png").as_deref(),
            Some("ppt/media/i.png")
        );
        assert_eq!(
            resolve("word", "/word/x.xml").as_deref(),
            Some("word/x.xml")
        );
        assert_eq!(
            resolve("", "word/document.xml").as_deref(),
            Some("word/document.xml")
        );
        assert_eq!(resolve("word", "../../x"), None);
    }
}
