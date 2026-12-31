//! On-demand ACP registry. The webview can select only an offer from the last response.
use super::{
    acp::{self, AcpAgent},
    egress,
};
use crate::chat::{error::ChatError, store};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::Path,
    time::Duration,
};

const INDEX: &str = "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json";
const LIMIT: usize = 256 << 20;
fn invalid() -> ChatError {
    ChatError::Invalid("Invalid ACP distribution.".into())
}

#[derive(Clone, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Offer {
    selection: String,
    name: String,
    source: String,
}

struct Binary {
    url: String,
    digest: String,
    member: String,
}

struct Entry {
    offer: Offer,
    agent: AcpAgent,
    binary: Option<Binary>,
}

#[derive(Default)]
pub struct Catalog(tokio::sync::Mutex<Vec<Entry>>);

fn allowed(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
            && matches!(
                u.host_str(),
                Some(
                    "cdn.agentclientprotocol.com"
                        | "github.com"
                        | "release-assets.githubusercontent.com"
                        | "objects.githubusercontent.com"
                )
            )
    })
}

async fn download(dir: &Path, url: &str, limit: usize) -> Result<Vec<u8>, ChatError> {
    let mut url = url.to_owned();
    let client = crate::support::http::direct_client(&url, Duration::from_secs(120))
        .map_err(ChatError::Invalid)?;
    for _ in 0..4 {
        if !allowed(&url) {
            return Err(invalid());
        }
        egress::check_in(dir, egress::Purpose::Connector, &url)?;
        let mut response = client.get(&url).send().await.map_err(|_| invalid())?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(invalid)?;
            url = response.url().join(location).map_err(|_| invalid())?.into();
            continue;
        }
        if !response.status().is_success()
            || response.content_length().is_some_and(|n| n > limit as u64)
        {
            return Err(invalid());
        }
        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| invalid())? {
            if data.len() + chunk.len() > limit {
                return Err(invalid());
            }
            data.extend_from_slice(&chunk);
        }
        return Ok(data);
    }
    Err(invalid())
}

fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

fn binary(value: &Value) -> Option<Binary> {
    let url = value["archive"]
        .as_str()
        .or_else(|| value["url"].as_str())?;
    let digest = value["sha256"].as_str()?;
    let member = value["cmd"].as_str()?.trim_start_matches("./");
    if !allowed(url)
        || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        || !member.split('/').all(|s| {
            !s.is_empty()
                && !s.starts_with('.')
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_ .".contains(&b))
        })
    {
        return None;
    }
    Some(Binary {
        url: url.into(),
        digest: digest.to_ascii_lowercase(),
        member: member.into(),
    })
}

fn parse(index: &Value) -> Result<Vec<Entry>, ChatError> {
    // Restrict packages to registry names and exact versions. Never accept runner options,
    // paths, git references, environment overrides or command strings from the feed.
    let npm = regex::Regex::new(r"^(?:@[a-z0-9][a-z0-9._-]*/)?[a-z0-9][a-z0-9._-]*(?:@[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9.-]+)?)?$").unwrap();
    let uv =
        regex::Regex::new(r"^[a-zA-Z0-9][a-zA-Z0-9._-]*(?:(?:==|@)[0-9]+(?:\.[0-9]+)*)?$").unwrap();
    let mut entries = vec![];
    for row in index["agents"].as_array().ok_or_else(invalid)? {
        let Some(id) = row["id"]
            .as_str()
            .filter(|s| store::valid_id(&format!("registry-{s}")) && !s.is_empty())
        else {
            continue;
        };
        let Some(name) = row["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= 120 && !s.chars().any(char::is_control))
        else {
            continue;
        };
        let dist = &row["distribution"];
        for (runner, value) in [
            ("npx", &dist["npx"]),
            ("uvx", &dist["uvx"]),
            ("binary", &dist["binary"][platform()]),
        ] {
            if !value.is_object()
                || value
                    .get("env")
                    .is_some_and(|v| !v.as_object().is_some_and(|m| m.is_empty()))
            {
                continue;
            }
            let Ok(args) = serde_json::from_value::<Vec<String>>(
                value
                    .get("args")
                    .cloned()
                    .unwrap_or_else(|| serde_json::json!([])),
            ) else {
                continue;
            };
            if !args.iter().all(|s| {
                matches!(
                    s.as_str(),
                    "acp" | "--acp" | "--experimental-acp" | "--stdio" | "stdio"
                )
            }) {
                continue;
            }
            let mut agent = AcpAgent {
                id: format!("registry-{id}"),
                name: name.into(),
                command: runner.into(),
                args: vec![],
                detected: false,
            };
            let mut artifact = None;
            let source = if runner == "binary" {
                let Some(b) = binary(value) else { continue };
                let source = format!("{} · {} · SHA-256 {}", b.url, b.member, b.digest);
                artifact = Some(b);
                source
            } else {
                let Some(pkg) = value["package"].as_str().filter(|s| s.len() <= 214) else {
                    continue;
                };
                match runner {
                    "npx" if npm.is_match(pkg) => agent.args.extend(["--yes".into(), "--".into()]),
                    "uvx" if uv.is_match(pkg) => {}
                    _ => continue,
                }
                agent.args.push(pkg.into());
                format!("{runner} {pkg}")
            };
            let offer = Offer {
                selection: uuid::Uuid::new_v4().to_string(),
                name: name.into(),
                source: format!("{source} {}", args.join(" ")).trim().into(),
            };
            agent.args.extend(args);
            entries.push(Entry {
                offer,
                agent,
                binary: artifact,
            });
        }
    }
    Ok(entries)
}

fn copy_executable(input: impl Read, output: &mut impl Write) -> Result<(), ChatError> {
    match std::io::copy(&mut input.take(LIMIT as u64 + 1), output) {
        Ok(n) if n > 0 && n <= LIMIT as u64 => Ok(()),
        _ => Err(invalid()),
    }
}

impl Binary {
    fn extract(&self, bytes: &[u8], output: &mut impl Write) -> Result<(), ChatError> {
        if format!("{:x}", Sha256::digest(bytes)) != self.digest {
            return Err(invalid());
        }
        // Never unpack paths, links or permissions supplied by an archive.
        if bytes.starts_with(b"PK\x03\x04") {
            let mut zip =
                zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| invalid())?;
            let file = zip.by_name(&self.member).map_err(|_| invalid())?;
            if file.is_file() && !file.is_symlink() {
                return copy_executable(file, output);
            }
        } else if bytes.starts_with(&[0x1f, 0x8b]) {
            let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(bytes).take(LIMIT as u64));
            for entry in tar.entries().map_err(|_| invalid())? {
                let file = entry.map_err(|_| invalid())?;
                let path = file.path().map_err(|_| invalid())?;
                if file.header().entry_type().is_file()
                    && path.strip_prefix(".").unwrap_or(&path) == Path::new(&self.member)
                {
                    return copy_executable(file, output);
                }
            }
        } else if bytes.starts_with(b"\x7fELF")
            || bytes.starts_with(b"MZ")
            || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
            || bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe])
        {
            return copy_executable(bytes, output);
        }
        Err(invalid())
    }

    fn publish(&self, dir: &Path, bytes: &[u8]) -> Result<tempfile::TempPath, ChatError> {
        let folder = store::chat_dir(dir).join("acp-bin");
        std::fs::create_dir_all(&folder).map_err(|_| invalid())?;
        let mut file = tempfile::Builder::new()
            .suffix(std::env::consts::EXE_SUFFIX)
            .tempfile_in(folder)
            .map_err(|_| invalid())?;
        self.extract(bytes, &mut file)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.as_file()
                .set_permissions(std::fs::Permissions::from_mode(0o700))
                .map_err(|_| invalid())?;
        }
        Ok(file.into_temp_path())
    }
}

impl Catalog {
    pub async fn open(&self, dir: &Path) -> Result<Vec<Offer>, ChatError> {
        let data = download(dir, INDEX, 4 << 20).await?;
        let entries = parse(&serde_json::from_slice(&data).map_err(|_| invalid())?)?;
        let offers = entries.iter().map(|e| e.offer.clone()).collect();
        *self.0.lock().await = entries;
        Ok(offers)
    }

    pub async fn install(
        &self,
        dir: &Path,
        selection: &str,
        confirmed: bool,
    ) -> Result<Vec<AcpAgent>, ChatError> {
        let entries = self.0.lock().await;
        let entry = entries
            .iter()
            .find(|e| confirmed && e.offer.selection == selection)
            .ok_or_else(invalid)?;
        egress::check_in(dir, egress::Purpose::Connector, INDEX)?;
        let mut agent = entry.agent.clone();
        let path = if let Some(b) = &entry.binary {
            let bytes = download(dir, &b.url, LIMIT).await?;
            let path = b.publish(dir, &bytes)?;
            agent.command = path.to_str().ok_or_else(invalid)?.into();
            Some(path)
        } else {
            None
        };
        register(dir, agent, path)
    }
}

fn register(
    dir: &Path,
    agent: AcpAgent,
    path: Option<tempfile::TempPath>,
) -> Result<Vec<AcpAgent>, ChatError> {
    acp::program(&agent)?;
    let mut agents = acp::load(dir);
    if agents.iter().any(|a| a.id == agent.id) {
        return Err(invalid());
    }
    agents.push(agent);
    let kept = path
        .map(|path| path.keep())
        .transpose()
        .map_err(|_| invalid())?;
    if let Err(error) = acp::save(dir, &agents) {
        if let Some(path) = kept {
            let _ = std::fs::remove_file(path);
        }
        return Err(error);
    }
    Ok(acp::all(dir))
}

#[cfg(test)]
mod tests;
