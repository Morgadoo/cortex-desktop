//! Local syntax colours. Cache byte ranges only; the webview indexes its original text in UTF-16.
use arborium::{GrammarStore, Highlighter};
use arborium_highlight::{html_escape, spans_to_flat_tokens};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

#[derive(Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct HighlightBlock {
    pub language: String,
    pub code: String,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SyntaxKind {
    Keyword,
    Name,
    String,
    Value,
    Comment,
}

type Token = (u32, u32, SyntaxKind);

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct CodeHighlight {
    tokens: Vec<Token>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct HighlightHtml {
    html: String,
}

fn language(hint: &str) -> Option<&'static str> {
    let hint = hint.trim().trim_start_matches("language-");
    let ext = hint.rsplit('.').next()?.split_whitespace().next()?;
    Some(match ext.to_ascii_lowercase().as_str() {
        "python" | "py" | "python3" | "pyi" => "python",
        "md" | "markdown" | "mdx" => "markdown",
        "css" => "css",
        "html" | "htm" => "html",
        "c" | "h" => "c",
        "cpp" | "c++" | "cc" | "cxx" | "hpp" | "hxx" | "hh" => "cpp",
        "rs" | "rust" => "rust",
        "ts" | "tsx" | "mts" | "cts" | "typescript" => "typescript",
        "js" | "mjs" | "cjs" | "jsx" | "node" | "javascript" => "javascript",
        "json" => "json",
        "toml" => "toml",
        "yml" | "yaml" => "yaml",
        "bash" | "shell" | "sh" | "zsh" => "bash",
        "sql" | "postgresql" | "mysql" | "sqlite" => "sql",
        "go" | "golang" => "go",
        _ => return None,
    })
}

type Entry = ([u8; 32], Arc<[Token]>);
const CAPACITY: usize = 64;

#[derive(Default)]
pub struct Syntax {
    grammars: Arc<GrammarStore>,
    recent: Mutex<VecDeque<Entry>>,
}

impl Syntax {
    fn ranges(&self, parser: &mut Highlighter, block: &HighlightBlock) -> Arc<[Token]> {
        let code = &block.code;
        let Some(lang) = language(&block.language) else {
            return Arc::default();
        };
        if code.len() > 200 * 1024 || code.lines().nth(5000).is_some() {
            return Arc::default();
        }
        let key: [u8; 32] = Sha256::new()
            .chain_update(lang)
            .chain_update([0])
            .chain_update(code)
            .finalize()
            .into();
        {
            let mut cache = self.recent.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = cache.iter().position(|entry| entry.0 == key) {
                let entry = cache.remove(i).expect("index from this deque");
                let result = entry.1.clone();
                cache.push_front(entry);
                return result;
            }
        }
        let Ok(spans) = parser.highlight_spans(lang, code) else {
            return Arc::default();
        };
        let ranges: Arc<[Token]> = spans_to_flat_tokens(code, spans)
            .into_iter()
            .filter_map(|t| {
                let kind = match t.tag {
                    "k" | "tg" | "m" | "tt" | "st" => SyntaxKind::Keyword,
                    "f" | "t" | "pr" | "at" | "cr" | "ns" | "tu" => SyntaxKind::Name,
                    "s" | "tl" => SyntaxKind::String,
                    "n" | "co" | "em" => SyntaxKind::Value,
                    "c" => SyntaxKind::Comment,
                    _ => return None,
                };
                code.get(t.start as usize..t.end as usize)?;
                Some((t.start, t.end, kind))
            })
            .collect();
        let mut cache = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        cache.push_front((key, ranges.clone()));
        cache.truncate(CAPACITY);
        ranges
    }

    pub fn batch(&self, blocks: Vec<HighlightBlock>) -> Vec<CodeHighlight> {
        let mut parser = Highlighter::with_store(self.grammars.clone());
        blocks
            .into_iter()
            .map(|block| {
                let ranges = self.ranges(&mut parser, &block);
                let mut byte = 0;
                let mut units = 0;
                let mut offset = |end: u32| {
                    units += block.code[byte..end as usize].encode_utf16().count() as u32;
                    byte = end as usize;
                    units
                };
                let tokens = ranges
                    .iter()
                    .map(|&(a, b, k)| (offset(a), offset(b), k))
                    .collect();
                CodeHighlight { tokens }
            })
            .collect()
    }

    pub fn html(&self, block: HighlightBlock) -> HighlightHtml {
        let mut parser = Highlighter::with_store(self.grammars.clone());
        let mut html = String::new();
        let mut last = 0;
        for &(start, end, kind) in self.ranges(&mut parser, &block).iter() {
            html.push_str(&html_escape(&block.code[last..start as usize]));
            let class = match kind {
                SyntaxKind::Keyword => "keyword",
                SyntaxKind::String => "string",
                SyntaxKind::Comment => "comment",
                SyntaxKind::Name => "name",
                SyntaxKind::Value => "value",
            };
            html.push_str(&format!("<span class=\"hl-{class}\">"));
            html.push_str(&html_escape(&block.code[start as usize..end as usize]));
            html.push_str("</span>");
            last = end as usize;
        }
        html.push_str(&html_escape(&block.code[last..]));
        HighlightHtml { html }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(lang: &str, code: &str) -> HighlightBlock {
        HighlightBlock {
            language: lang.into(),
            code: code.into(),
        }
    }

    #[test]
    fn resolves_fences_extensions_and_installed_grammars() {
        let syntax = Syntax::default();
        for (alias, expected) in [
            ("py linenos", "python"),
            ("README.MD", "markdown"),
            ("a.css", "css"),
            ("htm", "html"),
            ("x.h", "c"),
            ("c++", "cpp"),
            ("src/lib.rs", "rust"),
            ("language-ts", "typescript"),
            ("js", "javascript"),
            ("json", "json"),
            ("Cargo.toml", "toml"),
            ("my file.yml", "yaml"),
            ("sh", "bash"),
            ("sql", "sql"),
            ("go", "go"),
        ] {
            assert_eq!(language(alias), Some(expected));
            assert!(syntax.grammars.get(expected).is_some(), "{expected}");
        }
        assert_eq!(language("plain.txt"), None);
    }

    #[test]
    fn escapes_html_and_uses_utf16_for_the_webview() {
        let syntax = Syntax::default();
        let code = "// 🌍 <script>\nfn main() {}\n";
        let html = syntax.html(block("rs", code)).html;
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("<span class=\"hl-keyword\">fn</span>"));
        assert!(html.ends_with('\n'));
        let result = syntax.batch(vec![block("rust", code)]);
        assert!(result[0].tokens.iter().any(|&(a, b, _)| (a, b) == (15, 17)));
        assert_eq!(
            syntax.html(block("unknown", "<script>")).html,
            "&lt;script&gt;"
        );
    }

    #[test]
    fn oversized_blocks_skip_parsing_and_cache() {
        let syntax = Syntax::default();
        let result = syntax.batch(vec![
            block("rs", &"fn f() {}\n".repeat(5001)),
            block("rs", &"é".repeat(102401)),
        ]);
        assert!(result.iter().all(|b| b.tokens.is_empty()));
        assert!(syntax.recent.lock().unwrap().is_empty());
    }

    #[test]
    fn aliases_share_hits_and_recent_entries_survive_eviction() {
        let syntax = Syntax::default();
        let mut parser = Highlighter::with_store(syntax.grammars.clone());
        let first = syntax.ranges(&mut parser, &block("rs", "fn main() {}"));
        for i in 1..CAPACITY {
            syntax.ranges(&mut parser, &block("rs", &format!("let n = {i};")));
        }
        let hit = || block("rust", "fn main() {}");
        assert!(Arc::ptr_eq(&first, &syntax.ranges(&mut parser, &hit())));
        syntax.ranges(&mut parser, &block("js", "fn main() {}"));
        assert_eq!(syntax.recent.lock().unwrap().len(), CAPACITY);
        assert!(Arc::ptr_eq(&first, &syntax.ranges(&mut parser, &hit())));
    }
}
