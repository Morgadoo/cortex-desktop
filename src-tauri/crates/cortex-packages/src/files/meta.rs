//! What registries answered about packages, kept to ask them less and for use without them (design
//! D5 of `trusted-packages`). One proves nothing: who reads it judges it as one that just came.
//!
//! `<root>/meta/<hash of the package>.gz` has a line that says what it is of and when it came, and
//! then the answer.

use std::fs::{self, File};
use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tempfile::NamedTempFile;

use super::Files;
use crate::answer::LARGEST;
use crate::checksum::hex;
use crate::name::Ecosystem;

/// Longer than any first line.
const LINE: u64 = 1024;

#[derive(Serialize, Deserialize)]
struct Of {
    ecosystem: Ecosystem,
    name: String,
    at: DateTime<Utc>,
}

fn file_name(ecosystem: Ecosystem, name: &str) -> String {
    let whole = serde_json::json!([ecosystem, name]).to_string();
    hex(&Sha256::digest(whole)) + ".gz"
}

impl Files {
    /// Keeps what a registry answered at `at` about the package `name`, in place of an earlier one.
    pub fn keep_answer(
        &self,
        ecosystem: Ecosystem,
        name: &str,
        answer: &[u8],
        at: DateTime<Utc>,
    ) -> io::Result<()> {
        let folder = self.folder(&["meta"])?;
        let of = Of {
            ecosystem,
            name: name.to_owned(),
            at,
        };
        // Beside the files on their way in, where what a crash leaves is removed.
        let file = NamedTempFile::new_in(self.folder(&["incoming"])?)?;
        let mut packed = GzEncoder::new(file, Compression::fast());
        serde_json::to_writer(&mut packed, &of)?;
        packed.write_all(b"\n")?;
        packed.write_all(answer)?;
        let file = packed.finish()?;
        file.as_file().set_modified(at.into())?;
        file.persist(folder.join(file_name(ecosystem, name)))
            .map_err(|e| e.error)?;
        let about = |entry: fs::DirEntry| {
            let found = entry.metadata().ok()?;
            Some((found.modified().ok()?, found.len(), entry.path()))
        };
        let all = fs::read_dir(&folder)?.flatten();
        let mut all: Vec<(SystemTime, u64, _)> = all.filter_map(about).collect();
        all.sort();
        let mut size: u64 = all.iter().map(|(_, size, _)| size).sum();
        for (_, one, path) in all {
            if size <= self.most_answers {
                break;
            }
            // Another process may have removed it.
            let _ = fs::remove_file(path);
            size -= one;
        }
        Ok(())
    }

    /// When the answer kept about a package came, and the answer, cut one byte after `most`.
    /// `None` also for one that is damaged.
    pub fn answer(
        &self,
        ecosystem: Ecosystem,
        name: &str,
        most: usize,
    ) -> Option<(DateTime<Utc>, Vec<u8>)> {
        let path = self.folder(&["meta"]).ok()?;
        let path = path.join(file_name(ecosystem, name));
        fs::symlink_metadata(&path).ok()?.is_file().then_some(())?;
        let mut packed = BufReader::new(GzDecoder::new(File::open(path).ok()?));
        let mut line = Vec::new();
        packed
            .by_ref()
            .take(LINE)
            .read_until(b'\n', &mut line)
            .ok()?;
        let of: Of = serde_json::from_slice(&line).ok()?;
        (of.ecosystem == ecosystem && of.name == name).then_some(())?;
        let mut answer = Vec::new();
        let most = most.min(LARGEST) as u64 + 1;
        packed.take(most).read_to_end(&mut answer).ok()?;
        Some((of.at, answer))
    }
}

#[cfg(test)]
mod tests;
