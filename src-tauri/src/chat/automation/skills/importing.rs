//! Skills that come from a file or a link.

use super::*;

/// Imports a `SKILL.md`, or a folder holding one with its supporting files.
pub(crate) fn import(config_dir: &Path, source: &Path) -> Result<String, ChatError> {
    let file = if source.is_dir() {
        source.join("SKILL.md")
    } else {
        source.to_path_buf()
    };
    let text = crate::chat::at_rest::read_to_string(&file)
        .map_err(|e| ChatError::Invalid(format!("could not read {file:?}: {e}")))?;
    let (name, description, body) = parse(&text).ok_or_else(|| {
        ChatError::Invalid(
            "That file has no `---` front matter with a name and description.".into(),
        )
    })?;
    let from = source
        .file_name()
        .map_or_else(|| name.clone(), |f| f.to_string_lossy().into_owned());
    save_from(
        config_dir,
        &name,
        &description,
        &body,
        &SkillSource::File(from),
    )?;
    if source.is_dir() {
        for rel in supporting_files(source) {
            if let Ok(bytes) = std::fs::read(source.join(&rel)) {
                add_file(config_dir, &name, &rel, &bytes)?;
            }
        }
    }
    Ok(name)
}

/// Where to fetch a skill's `SKILL.md` from a link to it: a GitHub folder or file (tree, blob or
/// raw), a repository with the skill at its root, or any `https` link to a Markdown file.
fn skill_sources(link: &str) -> Result<Vec<String>, ChatError> {
    let link = link.trim().trim_end_matches('/');
    let url = url::Url::parse(link)
        .map_err(|_| "That is not a link.".to_string())
        .map_err(ChatError::Invalid)?;
    if url.scheme() != "https" {
        return Err(ChatError::Invalid("Use an https link.".into()));
    }
    let parts: Vec<&str> = url
        .path()
        .trim_matches('/')
        .split('/')
        .filter(|p| !p.is_empty())
        .collect();
    let skill_md = |base: String| {
        if base.to_lowercase().ends_with(".md") {
            base
        } else {
            format!("{base}/SKILL.md")
        }
    };
    match url.host_str() {
        Some("github.com") => match parts.as_slice() {
            [owner, repo] => Ok(["HEAD", "main", "master"]
                .iter()
                .map(|r| format!("https://raw.githubusercontent.com/{owner}/{repo}/{r}/SKILL.md"))
                .collect()),
            [owner, repo, "tree" | "blob", reference, rest @ ..] => Ok(vec![skill_md(format!(
                "https://raw.githubusercontent.com/{owner}/{repo}/{reference}/{}",
                rest.join("/")
            ))]),
            _ => Err(ChatError::Invalid(
                "Link to the skill's folder or its SKILL.md on GitHub.".into(),
            )),
        },
        Some("raw.githubusercontent.com") => Ok(vec![skill_md(link.to_string())]),
        Some(_) if link.to_lowercase().ends_with(".md") => Ok(vec![link.to_string()]),
        _ => Err(ChatError::Invalid(
            "Link to a SKILL.md file, or to a skill's folder on GitHub.".into(),
        )),
    }
}

/// Downloads a skill from a link and saves it; returns its name. Only the instructions come
/// along: scripts and other files in the skill's folder are not downloaded.
pub(in crate::chat) async fn import_from_link(
    config_dir: &Path,
    link: &str,
) -> Result<String, ChatError> {
    crate::chat::egress::check_in(
        config_dir,
        crate::chat::egress::Purpose::SkillDownload,
        link,
    )?;
    let client = crate::support::http::client(std::time::Duration::from_secs(20))
        .map_err(ChatError::Invalid)?;
    let mut last = String::from("No SKILL.md was found there.");
    for source in skill_sources(link)? {
        let response = match client.get(&source).send().await {
            Ok(r) => r,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        if !response.status().is_success() {
            last = format!("{source} answered {}.", response.status());
            continue;
        }
        let bytes = response.bytes().await.map_err(ChatError::internal)?;
        if bytes.len() > 512 * 1024 {
            return Err(ChatError::Invalid(
                "That file is too large for a skill.".into(),
            ));
        }
        let text = String::from_utf8_lossy(&bytes);
        let (name, description, body) = parse(&text).ok_or_else(|| {
            ChatError::Invalid(
                "That file has no `---` front matter with a name and description.".into(),
            )
        })?;
        save_from(
            config_dir,
            &name,
            &description,
            &body,
            &SkillSource::Link(link.to_string()),
        )?;
        return Ok(name);
    }
    Err(ChatError::Invalid(last))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_point_at_the_skill_file() {
        assert_eq!(
            skill_sources("https://github.com/anthropics/skills/tree/main/document-skills/pdf").unwrap(),
            ["https://raw.githubusercontent.com/anthropics/skills/main/document-skills/pdf/SKILL.md"]
        );
        assert_eq!(
            skill_sources("https://github.com/acme/tools/blob/v2/skills/report/SKILL.md").unwrap(),
            ["https://raw.githubusercontent.com/acme/tools/v2/skills/report/SKILL.md"]
        );
        assert_eq!(
            skill_sources("https://github.com/acme/my-skill/")
                .unwrap()
                .len(),
            3,
            "a repository is tried at HEAD, main and master"
        );
        assert_eq!(
            skill_sources("https://example.com/skills/x.md").unwrap(),
            ["https://example.com/skills/x.md"]
        );
        assert!(skill_sources("http://github.com/a/b").is_err());
        assert!(skill_sources("https://example.com/page").is_err());
        assert!(skill_sources("not a link").is_err());
    }
}
