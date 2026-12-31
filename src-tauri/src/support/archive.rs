//! Reading a ZIP archive that somebody else made (an Office file is one too), under limits: every
//! size is counted while decompressing, and only the parts that are asked for are unpacked. An
//! archive built to fill the memory (a zip bomb) is refused before its parts are used.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};

/// What is read at most. Tests pass smaller ones.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The file as given.
    pub file: usize,
    pub entries: usize,
    /// One part, decompressed.
    pub part: u64,
    /// Every part that is read together, decompressed.
    pub total: u64,
    /// Decompressed over compressed size, for parts larger than [`RATIO_FLOOR`].
    pub ratio: u64,
}

/// For an Office file that is unpacked whole.
pub const LIMITS: Limits = Limits {
    file: 50 * 1024 * 1024,
    entries: 5_000,
    part: 64 * 1024 * 1024,
    total: 256 * 1024 * 1024,
    ratio: 200,
};

/// For reading only some of the parts: pictures stay packed, so neither the size of the file nor
/// how many it holds costs more than the file itself.
pub const SOME_PARTS: Limits = Limits {
    file: usize::MAX,
    entries: 100_000,
    ..LIMITS
};

/// Small parts are not held to the ratio: a few kilobytes of repeated XML compress very well
/// and cannot exhaust anything.
const RATIO_FLOOR: u64 = 1024 * 1024;

/// The first bytes of an OLE compound file: a password-protected OOXML file, or an old binary
/// `.doc`, `.ppt` or `.xls`.
pub const OLE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Why an archive, or one of its parts, is not read; the text is a sentence for the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum Refusal {
    #[error("The file is too large to read.")]
    TooLarge,
    /// The parts read so far leave no room for this one.
    #[error("The file is too large to read.")]
    Full,
    /// It unpacks to far more than it weighs.
    #[error("The file is too large to read.")]
    Ratio,
    #[error("The file is damaged.")]
    Damaged,
    /// Its own reader could not open it, or ended.
    #[error("The file is too large or damaged.")]
    Unreadable,
    /// Parts with one name, or over one another.
    #[error("The file is damaged.")]
    Overlapping,
    #[error("This file is protected with a password or saved in an old Office format. Save it as .docx, .pptx or .xlsx and try again.")]
    Protected,
}

pub struct Archive<'a> {
    zip: zip::ZipArchive<Cursor<&'a [u8]>>,
    limits: Limits,
    /// Its files by name; folders are left out.
    files: HashMap<String, usize>,
}

impl<'a> Archive<'a> {
    pub fn open(bytes: &'a [u8], limits: Limits) -> Result<Self, Refusal> {
        if bytes.len() > limits.file {
            return Err(Refusal::TooLarge);
        }
        if bytes.starts_with(&OLE) {
            return Err(Refusal::Protected);
        }
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| Refusal::Damaged)?;
        if zip.len() > limits.entries {
            return Err(Refusal::TooLarge);
        }
        // Overlapping entries are how a small archive unpacks to a huge one without nesting.
        if zip.has_duplicate_names() || zip.has_overlapping_entries().unwrap_or(true) {
            return Err(Refusal::Overlapping);
        }
        let mut files = HashMap::new();
        for i in 0..zip.len() {
            let entry = zip.by_index_data(i).map_err(|_| Refusal::Damaged)?;
            if entry.is_file() {
                let name = entry.name().map_err(|_| Refusal::Damaged)?;
                files.insert(name.into_owned(), i);
            }
        }
        Ok(Self { zip, limits, files })
    }

    /// The names of its files, in the order of the archive.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.files.iter().collect();
        names.sort_by_key(|(_, i)| **i);
        names.into_iter().map(|(name, _)| name.clone()).collect()
    }

    pub fn has(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    /// File `name`, decompressed. `left` is what may still be unpacked, from [`Limits::total`]
    /// down; an archive inside this one goes on with the same count.
    pub fn read(&mut self, name: &str, left: &mut u64) -> Result<Vec<u8>, Refusal> {
        let mut data = Vec::new();
        let index = *self.files.get(name).ok_or(Refusal::Damaged)?;
        self.unpack(index, left, &mut data)?;
        Ok(data)
    }

    /// Unpacks every entry and keeps none, for a reader that opens the archive by itself. It may
    /// read what [`Archive::names`] leaves out, such as an entry marked as a link.
    pub fn check(&mut self) -> Result<(), Refusal> {
        let mut left = self.limits.total;
        for index in 0..self.zip.len() {
            self.unpack(index, &mut left, &mut std::io::sink())?;
        }
        Ok(())
    }

    fn unpack(&mut self, index: usize, left: &mut u64, out: &mut dyn Write) -> Result<(), Refusal> {
        use zip::result::ZipError;
        let entry = self.zip.by_index(index).map_err(|e| match e {
            ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => Refusal::Protected,
            _ => Refusal::Damaged,
        })?;
        let part = self.limits.part;
        let over = |size| {
            if size > part {
                Refusal::TooLarge
            } else {
                Refusal::Full
            }
        };
        let most = part.min(*left);
        // One that says it is too large is not unpacked; what the others say is not trusted.
        if entry.size() > most {
            return Err(over(entry.size()));
        }
        let compressed = entry.compressed_size().max(1);
        let mut entry = entry.take(most + 1);
        let copied = std::io::copy(&mut entry, out);
        // Also when it fails (a wrong checksum shows at the end) or is refused: the work was done.
        let size = most + 1 - entry.limit();
        *left = left.saturating_sub(size);
        copied.map_err(|_| Refusal::Damaged)?;
        if size > most {
            return Err(over(size));
        }
        if size > RATIO_FLOOR && size / compressed > self.limits.ratio {
            return Err(Refusal::Ratio);
        }
        Ok(())
    }
}

/// A ZIP of `(name, bytes)`, deflated: the tests' Office files are written by the tests.
#[cfg(test)]
pub(crate) fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Limits = Limits {
        file: 1 << 20,
        entries: 3,
        part: 1000,
        total: 1500,
        ratio: 200,
    };

    #[test]
    fn only_the_parts_that_are_read_count() {
        let bytes = zip_of(&[
            ("text", &[7; 800]),
            ("picture", &[8; 5000]),
            ("b", &[9; 800]),
        ]);
        let mut archive = Archive::open(&bytes, SMALL).unwrap();
        let mut left = SMALL.total;
        assert_eq!(archive.read("text", &mut left).unwrap(), [7; 800]);
        assert_eq!(left, 700);
        assert_eq!(archive.read("b", &mut left), Err(Refusal::Full));
        // Too large by itself, whatever is left: only this one is not read.
        assert_eq!(archive.read("picture", &mut left), Err(Refusal::TooLarge));
        assert_eq!(archive.read("b", &mut 1000).unwrap(), [9; 800]);
        assert_eq!(archive.read("none", &mut left), Err(Refusal::Damaged));
        assert_eq!(archive.check(), Err(Refusal::TooLarge));
    }

    #[test]
    fn a_part_that_fails_at_its_end_counts_too() {
        let mut bytes = zip_of(&[("a", &[7; 800])]);
        let central = bytes.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        bytes[central + 16] ^= 1; // Its checksum.
        let mut left = SMALL.total;
        let mut archive = Archive::open(&bytes, SMALL).unwrap();
        assert_eq!(archive.read("a", &mut left), Err(Refusal::Damaged));
        assert_eq!(left, 700);
        assert_eq!(archive.read("a", &mut left), Err(Refusal::Full));
    }

    #[test]
    fn a_part_that_lies_about_its_size_does_not_grow() {
        let mut bytes = zip_of(&[("a", &[7; 5000])]);
        // The size in the central directory, which is what a reader is told.
        let central = bytes.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        bytes[central + 24..central + 28].copy_from_slice(&10u32.to_le_bytes());
        let mut archive = Archive::open(&bytes, SMALL).unwrap();
        assert!(archive.read("a", &mut 1500).is_err());
    }

    #[test]
    fn a_check_unpacks_also_what_is_marked_as_a_link() {
        let mut bytes = zip_of(&[("a", &[7; 5000])]);
        let central = bytes.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        bytes[central + 38..central + 42].copy_from_slice(&(0o120_777u32 << 16).to_le_bytes());
        let mut archive = Archive::open(&bytes, SMALL).unwrap();
        assert!(archive.names().is_empty());
        assert_eq!(archive.check(), Err(Refusal::TooLarge));
    }

    #[test]
    fn parts_with_one_name_or_over_one_another_are_refused() {
        let bytes = zip_of(&[("a", b"1"), ("b", b"2")]);
        assert!(Archive::open(&bytes, SMALL).is_ok());
        let central = bytes.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        let mut same_name = bytes.clone();
        same_name[central + 46] = b'a';
        assert_eq!(
            Archive::open(&same_name, SMALL).err(),
            Some(Refusal::Overlapping)
        );
        let mut same_place = bytes;
        same_place[central + 42..central + 46].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(
            Archive::open(&same_place, SMALL).err(),
            Some(Refusal::Overlapping)
        );
    }
}
