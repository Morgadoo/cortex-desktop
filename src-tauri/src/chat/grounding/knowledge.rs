//! Knowledge pages: an agentic knowledge base, as in Vibe's.
//!
//! Short facts (memory.rs) ride in every prompt. Pages are longer: notes about a project, a
//! client, how the user likes reports written. They are recalled only when relevant: the pages
//! that best match the user's message (BM25 over title and body) go into the prompt, the rest are
//! listed by title so the model can read or search them. The model writes and updates pages with
//! tools, the user edits them on the Knowledge page, and answers cite the pages they used.

use crate::chat::error::ChatError;
use crate::chat::kept_here::{self, Entry, EntryClass, List};
use crate::support::settings_file::SettingsFile;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::references::CHAT;
use crate::chat::retrieval::tokens;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub id: String,
    pub title: String,
    /// Markdown.
    pub body: String,
    /// `user` or `assistant`: who wrote the latest version.
    pub author: String,
    /// Where the content came from: conversation titles, documents or URLs.
    #[serde(default)]
    pub sources: Vec<String>,
    pub updated_at: DateTime<Utc>,
    #[serde(flatten)]
    pub class: EntryClass,
}

impl Page {
    /// Its sources without the chats it came from, which only count for who may read it.
    pub(crate) fn named_sources(&self) -> Vec<&str> {
        let all = self.sources.iter().map(String::as_str);
        all.filter(|s| !CHAT.is_match(s)).collect()
    }
}

impl Entry for Page {
    fn id(&self) -> &str {
        &self.id
    }
    fn class(&self) -> &EntryClass {
        &self.class
    }
    fn class_mut(&mut self) -> &mut EntryClass {
        &mut self.class
    }
    fn text(&self) -> String {
        format!("{}\n{}", self.title, self.body)
    }
    /// Among its sources, as references: an earlier Cortex keeps them when it saves the page.
    fn chats(&self) -> Vec<&str> {
        let all = self.sources.iter().filter_map(|s| CHAT.captures(s)?.get(1));
        all.map(|id| id.as_str()).collect()
    }
}

/// Pages kept at most.
pub const MAX_PAGES: usize = 300;
/// Characters of a page's body.
pub const MAX_BODY: usize = 20_000;
/// Pages recalled into a prompt, and the characters of each.
const RECALL_PAGES: usize = 3;
const RECALL_CHARS: usize = 3_000;

impl List for Vec<Page> {
    type Item = Page;
    const OPEN: SettingsFile<Self> = SettingsFile::sealed("chat/knowledge.json");
    const KEPT: SettingsFile<Self> =
        SettingsFile::sealed("chat/canvases/confidential-knowledge.json");
    const VERSIONS: (&'static str, &'static str) = ("knowledge", "pages");
    fn items(&mut self) -> &mut Vec<Page> {
        self
    }
}

pub(crate) fn load(config_dir: &Path) -> Vec<Page> {
    kept_here::load(config_dir)
}

#[cfg(test)]
pub(crate) fn save_all(config_dir: &Path, pages: &[Page]) -> Result<(), ChatError> {
    let put = |now: &mut Vec<Page>| {
        *now = pages.to_vec();
        Ok(())
    };
    kept_here::change(config_dir, put).map(drop)
}

/// Finds a page by id, id prefix (8+ characters) or exact title (any case).
pub fn find<'a>(pages: &'a [Page], key: &str) -> Option<&'a Page> {
    let key = key.trim();
    pages
        .iter()
        .find(|p| p.id == key)
        .or_else(|| {
            (key.len() >= 8)
                .then(|| pages.iter().find(|p| p.id.starts_with(key)))
                .flatten()
        })
        .or_else(|| pages.iter().find(|p| p.title.eq_ignore_ascii_case(key)))
}

/// Creates a page, or replaces the body of the one with this id or title.
pub fn write(
    config_dir: &Path,
    id: Option<&str>,
    title: &str,
    body: &str,
    author: &str,
    sources: &[String],
) -> Result<Page, ChatError> {
    let title: String = crate::support::text::clip(title.trim(), 120);
    if title.is_empty() {
        return Err(ChatError::Invalid("A knowledge page needs a title.".into()));
    }
    let body: String = crate::support::text::clip(body.trim(), MAX_BODY);
    let put = |pages: &mut Vec<Page>| put(pages, id, title, body, author, sources);
    Ok(kept_here::change(config_dir, put)?.1)
}

fn put(
    pages: &mut Vec<Page>,
    id: Option<&str>,
    title: String,
    body: String,
    author: &str,
    sources: &[String],
) -> Result<Page, ChatError> {
    let existing = id
        .and_then(|i| find(pages, i).map(|p| p.id.clone()))
        .or_else(|| find(pages, &title).map(|p| p.id.clone()));
    let page = match existing.and_then(|id| pages.iter_mut().find(|p| p.id == id)) {
        Some(page) => {
            page.title = title;
            page.body = body;
            page.author = author.into();
            for s in sources {
                if !s.trim().is_empty() && !page.sources.contains(s) {
                    page.sources.push(s.trim().to_string());
                }
            }
            page.updated_at = Utc::now();
            page.clone()
        }
        None => {
            if pages.len() >= MAX_PAGES {
                return Err(ChatError::Invalid(format!(
                    "The knowledge base is full ({MAX_PAGES} pages). Remove some first."
                )));
            }
            let page = Page {
                id: uuid::Uuid::new_v4().to_string(),
                title,
                body,
                author: author.into(),
                sources: sources
                    .iter()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect(),
                updated_at: Utc::now(),
                class: EntryClass::default(),
            };
            pages.push(page.clone());
            page
        }
    };
    Ok(page)
}

pub(crate) fn delete(config_dir: &Path, id: &str) -> Result<Vec<Page>, ChatError> {
    let remove = |pages: &mut Vec<Page>| {
        pages.retain(|p| p.id != id);
        Ok(())
    };
    Ok(kept_here::change(config_dir, remove)?.0)
}

/// Pages ranked by BM25 against `query`, best first, with their scores; the title counts twice.
pub(in crate::chat) fn rank<'a>(pages: &'a [Page], query: &str) -> Vec<(&'a Page, f64)> {
    rank_in(pages, &index(pages), query)
}

/// The search index [`rank`] builds over `pages`: most of a ranking's cost, so a caller that
/// ranks the same pages for many messages keeps it.
pub(in crate::chat) fn index(pages: &[Page]) -> crate::chat::retrieval::Corpus {
    crate::chat::retrieval::Corpus::new(pages.iter().map(|p| {
        let mut words = tokens(&p.title);
        words.extend(tokens(&p.title));
        words.extend(tokens(&p.body));
        words
    }))
}

/// [`rank`], over an [`index`] of exactly these `pages`.
fn rank_in<'a>(
    pages: &'a [Page],
    index: &crate::chat::retrieval::Corpus,
    query: &str,
) -> Vec<(&'a Page, f64)> {
    index
        .search(query)
        .into_iter()
        .filter_map(|(i, score)| Some((pages.get(i)?, score)))
        .collect()
}

/// The pages that come into the prompt in full for `query`: clear matches only, within reach of
/// the best score and above a floor.
pub(in crate::chat) fn recalled<'a>(pages: &'a [Page], query: &str) -> Vec<&'a Page> {
    recalled_in(pages, &index(pages), query)
}

/// [`recalled`], over an [`index`] of exactly these `pages`.
pub(in crate::chat) fn recalled_in<'a>(
    pages: &'a [Page],
    index: &crate::chat::retrieval::Corpus,
    query: &str,
) -> Vec<&'a Page> {
    let ranked = rank_in(pages, index, query);
    let best = ranked.first().map_or(0.0, |r| r.1);
    ranked
        .iter()
        .filter(|(_, s)| *s >= 1.0 && *s >= best * 0.5)
        .take(RECALL_PAGES)
        .map(|(p, _)| *p)
        .collect()
}

/// The system-prompt section: the pages that matter for `query` in full, the rest by title.
#[cfg(test)]
pub(crate) fn prompt(pages: &[Page], query: &str) -> Option<String> {
    prompt_recalled(pages, &recalled(pages, query))
}

/// [`prompt`], with the pages [`recalled`] for the query already found: a turn finds them once
/// for the prompt and for its record of what it had.
pub(crate) fn prompt_recalled(pages: &[Page], recalled: &[&Page]) -> Option<String> {
    if pages.is_empty() {
        return Some(
            "\n\nKnowledge pages: none yet. When the user shares lasting, detailed context (a project, \
             a client, how they want something done), offer to keep it as a page with `knowledge_write`."
                .into(),
        );
    }
    let mut out = String::from(
        "\n\nKnowledge pages: the user's knowledge base. Pages relevant to this message are below; \
         read others with `knowledge_read`, search with `knowledge_search`, and create or update one \
         with `knowledge_write` when you learn something lasting. When an answer uses a page, cite it \
         inline as [Knowledge: Page title].",
    );
    for page in recalled {
        let body: String = crate::support::text::clip(&page.body, RECALL_CHARS);
        out.push_str(&format!(
            "\n\n<knowledge_page id=\"{}\" title=\"{}\">\n{}\n</knowledge_page>",
            &page.id[..8],
            page.title,
            body
        ));
    }
    let others: Vec<String> = pages
        .iter()
        .filter(|p| !recalled.iter().any(|r| r.id == p.id))
        .take(60)
        .map(|p| format!("{} ({})", p.title, &p.id[..8]))
        .collect();
    if !others.is_empty() {
        out.push_str(&format!("\nOther pages, by title: {}.", others.join("; ")));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_written_found_and_recalled_by_relevance() {
        let dir = tempfile::tempdir().unwrap();
        let acme = write(
            dir.path(),
            None,
            "Acme account",
            "Acme is our biggest client. Renewal is in March; contact is Rita.",
            "assistant",
            &["Chat: Q1 planning".into()],
        )
        .unwrap();
        write(
            dir.path(),
            None,
            "Report style",
            "Reports: short, bullet points, numbers first.",
            "user",
            &[],
        )
        .unwrap();
        write(
            dir.path(),
            None,
            "Garden",
            "Tomatoes go in the south bed in April.",
            "user",
            &[],
        )
        .unwrap();

        // Updating by title keeps the page and merges its sources.
        let updated = write(
            dir.path(),
            None,
            "acme account",
            "Acme renewal moved to April.",
            "assistant",
            &["Mail from Rita".into()],
        )
        .unwrap();
        assert_eq!(updated.id, acme.id);
        assert_eq!(updated.sources, ["Chat: Q1 planning", "Mail from Rita"]);
        let pages = load(dir.path());
        assert_eq!(pages.len(), 3);
        assert_eq!(find(&pages, &acme.id[..8]).unwrap().title, "acme account");

        let text = prompt(&pages, "When is the Acme renewal?").unwrap();
        assert!(text.contains("<knowledge_page") && text.contains("renewal moved to April"));
        assert!(
            !text.contains("Tomatoes"),
            "unrelated pages are listed, not recalled"
        );
        assert!(text.contains("Garden ("));
        assert!(rank(&pages, "zzz unrelated").is_empty());

        let pages = delete(dir.path(), &acme.id).unwrap();
        assert_eq!(pages.len(), 2);
        assert!(write(dir.path(), None, "  ", "x", "user", &[]).is_err());
    }
}
