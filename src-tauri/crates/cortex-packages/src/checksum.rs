//! The checksum a registry announces for a file, and a file's own (design D6 of
//! `trusted-packages`).

use std::fmt;

use base64::prelude::{Engine as _, BASE64_STANDARD};
use sha2::{Digest as _, Sha256, Sha384, Sha512};

/// From the weakest to the strongest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Algorithm {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Algorithm {
    fn length(self) -> usize {
        match self {
            Self::Sha1 => 20,
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }
}

/// What a registry says the bytes of a file give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checksum {
    algorithm: Algorithm,
    /// Any of these: npm's form allows more than one.
    any_of: Vec<Vec<u8>>,
}

impl Checksum {
    /// PyPI's and crates.io's: SHA-256 in hexadecimal.
    pub fn sha256(hex: &str) -> Option<Self> {
        Self::of_hex(Algorithm::Sha256, hex)
    }

    /// npm's `shasum`, all that some old packages have.
    pub fn sha1(hex: &str) -> Option<Self> {
        Self::of_hex(Algorithm::Sha1, hex)
    }

    /// npm's `integrity`: one or more of `sha512-<base64>`, of which only the strongest kind
    /// counts. `None` when nothing in it is understood.
    pub fn integrity(text: &str) -> Option<Self> {
        let read = |word: &str| {
            let (name, value) = word.split_once('-')?;
            let algorithm = match name {
                "sha1" => Algorithm::Sha1,
                "sha256" => Algorithm::Sha256,
                "sha384" => Algorithm::Sha384,
                "sha512" => Algorithm::Sha512,
                _ => return None,
            };
            // Options may follow a `?`; none is defined.
            let value = value.split('?').next()?;
            let bytes = BASE64_STANDARD.decode(value).ok()?;
            (bytes.len() == algorithm.length()).then_some((algorithm, bytes))
        };
        let found: Vec<_> = text.split_ascii_whitespace().filter_map(read).collect();
        let algorithm = found.iter().map(|(algorithm, _)| *algorithm).max()?;
        let strongest = found.into_iter().filter(|(a, _)| *a == algorithm);
        Some(Self {
            algorithm,
            any_of: strongest.map(|(_, bytes)| bytes).collect(),
        })
    }

    /// As a lockfile writes one: npm's form, `sha256:` before the hexadecimal, or that alone.
    pub fn written(text: &str) -> Option<Self> {
        let hex = text.strip_prefix("sha256:").unwrap_or(text);
        Self::sha256(hex)
            .or_else(|| Self::sha1(hex))
            .or_else(|| Self::integrity(text))
    }

    /// Whether both say the same of a file. Two kinds, whose lengths differ, never do.
    pub fn agrees(&self, other: &Self) -> bool {
        let in_other = |value| other.any_of.contains(value);
        self.any_of.iter().any(in_other)
    }

    fn of_hex(algorithm: Algorithm, hex: &str) -> Option<Self> {
        let bytes = hex.as_bytes();
        if bytes.len() != algorithm.length() * 2 || !bytes.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let byte = |at| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        let value: Option<_> = (0..hex.len()).step_by(2).map(byte).collect();
        Some(Self {
            algorithm,
            any_of: vec![value?],
        })
    }

    /// Only SHA-1, for which two files with the same one can be made. Accepted, and to be marked.
    pub fn is_weak(&self) -> bool {
        self.algorithm == Algorithm::Sha1
    }
}

/// As npm writes it, whatever registry it is from.
impl fmt::Display for Checksum {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let kind = match self.algorithm {
            Algorithm::Sha1 => "sha1",
            Algorithm::Sha256 => "sha256",
            Algorithm::Sha384 => "sha384",
            Algorithm::Sha512 => "sha512",
        };
        let each = |bytes: &Vec<u8>| format!("{kind}-{}", BASE64_STANDARD.encode(bytes));
        let all: Vec<String> = self.any_of.iter().map(each).collect();
        f.write_str(&all.join(" "))
    }
}

/// Reads a file's bytes as they pass: its own SHA-256, and whether it is the one announced.
pub(crate) struct Hashing {
    own: Sha256,
    announced: Announced,
    checksum: Checksum,
}

enum Announced {
    Sha1(sha1::Sha1),
    /// The same as the file's own.
    Sha256,
    Sha384(Sha384),
    Sha512(Sha512),
}

pub(crate) struct Hashed {
    /// The file's own SHA-256, in hexadecimal.
    pub own: String,
    pub is_announced: bool,
}

impl Hashing {
    pub fn new(checksum: Checksum) -> Self {
        Self {
            own: Sha256::new(),
            announced: match checksum.algorithm {
                Algorithm::Sha1 => Announced::Sha1(sha1::Sha1::new()),
                Algorithm::Sha256 => Announced::Sha256,
                Algorithm::Sha384 => Announced::Sha384(Sha384::new()),
                Algorithm::Sha512 => Announced::Sha512(Sha512::new()),
            },
            checksum,
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.own.update(bytes);
        match &mut self.announced {
            Announced::Sha1(hash) => hash.update(bytes),
            Announced::Sha256 => {}
            Announced::Sha384(hash) => hash.update(bytes),
            Announced::Sha512(hash) => hash.update(bytes),
        }
    }

    pub fn finish(self) -> Hashed {
        let own = self.own.finalize().to_vec();
        let found = match self.announced {
            Announced::Sha1(hash) => hash.finalize().to_vec(),
            Announced::Sha256 => own.clone(),
            Announced::Sha384(hash) => hash.finalize().to_vec(),
            Announced::Sha512(hash) => hash.finalize().to_vec(),
        };
        Hashed {
            own: hex(&own),
            is_announced: self.checksum.any_of.contains(&found),
        }
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC_256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const ABC_1: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";
    const ABC_512: &str = "sha512-3a81oZNherrMQXNJriBBMRLm+k6JqX6iCp7u5ktV05ohkpkqJ0/BqDa6PCOj/uu9RU1EI2Q86A4qmslPpUyknw==";

    fn is_abc(checksum: &Checksum, bytes: &[u8]) -> bool {
        let mut hashing = Hashing::new(checksum.clone());
        for byte in bytes {
            hashing.update(&[*byte]);
        }
        let hashed = hashing.finish();
        assert_eq!(hashed.own == ABC_256, bytes == b"abc");
        hashed.is_announced
    }

    #[test]
    fn each_form_a_registry_uses_is_compared() {
        for checksum in [
            Checksum::sha256(ABC_256),
            Checksum::sha256(&ABC_256.to_uppercase()),
            Checksum::sha1(ABC_1),
            Checksum::integrity(ABC_512),
            Checksum::integrity(&format!("{ABC_512}?x")),
        ] {
            let checksum = checksum.unwrap();
            assert_eq!(
                Checksum::written(&checksum.to_string()),
                Some(checksum.clone())
            );
            assert!(is_abc(&checksum, b"abc"));
            assert!(!is_abc(&checksum, b"abd"));
            assert!(!is_abc(&checksum, b""));
        }
    }

    #[test]
    fn only_the_strongest_kind_counts() {
        let of = |hex: &[u8]| BASE64_STANDARD.encode(hex);
        let good_1 = format!("sha1-{}", of(&Checksum::sha1(ABC_1).unwrap().any_of[0]));
        let bad_512 = format!("sha512-{}", of(&[7; 64]));
        // A file that fits the weak one and not the strong one is not the file.
        let both = Checksum::integrity(&format!("{good_1} {bad_512}")).unwrap();
        assert!(!is_abc(&both, b"abc"));
        assert!(!both.is_weak());
        let two = Checksum::integrity(&format!("{bad_512} {ABC_512}")).unwrap();
        assert!(is_abc(&two, b"abc"));
        assert!(Checksum::integrity(&good_1).unwrap().is_weak());
    }

    #[test]
    fn what_is_no_checksum_is_none() {
        for text in [
            "",
            "sha512",
            "sha512-",
            "sha512-AAAA",
            "md5-AAAA",
            "sha512-é",
        ] {
            assert_eq!(Checksum::integrity(text), None, "{text:?}");
        }
        for text in ["", "ab", &"g".repeat(64), &"é".repeat(32), ABC_1] {
            assert_eq!(Checksum::sha256(text), None, "{text:?}");
        }
    }
}
