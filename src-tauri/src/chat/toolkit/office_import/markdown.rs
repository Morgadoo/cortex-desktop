//! Text with its marks, as Markdown a person would have typed: what the Word and PowerPoint
//! converters share.
//!
//! A paragraph arrives as pieces (runs of text with bold, italic, strikethrough and a link,
//! line breaks, images). Neighbouring runs with the same marks are written as one, marks open
//! and close only where they change, and spaces are kept outside them (`** word**` is not
//! bold in Markdown). Text is escaped wherever Markdown would read it as syntax, so a `#` or
//! `*` typed in Word stays a character.

use base64::Engine as _;

/// The marks a run of text can carry, in the order they nest (outermost first).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Strike,
    Bold,
    Italic,
}

impl Mark {
    fn token(self) -> &'static str {
        match self {
            Mark::Strike => "~~",
            Mark::Bold => "**",
            Mark::Italic => "*",
        }
    }
}

impl Marks {
    fn list(self) -> Vec<Mark> {
        [
            (self.strike, Mark::Strike),
            (self.bold, Mark::Bold),
            (self.italic, Mark::Italic),
        ]
        .into_iter()
        .filter_map(|(on, m)| on.then_some(m))
        .collect()
    }
}

/// One piece of a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    Text {
        text: String,
        marks: Marks,
        /// An `http(s):` or `mailto:` address the text links to.
        link: Option<String>,
    },
    Break,
    Image {
        alt: String,
        url: String,
    },
}

impl Piece {
    pub(super) fn text(text: impl Into<String>, marks: Marks, link: Option<String>) -> Self {
        Piece::Text {
            text: text.into(),
            marks,
            link,
        }
    }
}

/// Whether Markdown may link to `url`: web and mail addresses only.
pub(super) fn linkable(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

/// Characters escaped wherever they are.
fn always_escaped(c: char) -> bool {
    matches!(c, '\\' | '*' | '`' | '[' | ']' | '<' | '>' | '~')
}

/// `text` with Markdown's syntax characters escaped; `in_table` escapes `|` too.
pub(super) fn escape(text: &str, in_table: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|j| chars.get(j)).copied();
        let next = chars.get(i + 1).copied();
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        // Inside a word `_` is plain text in CommonMark (snake_case, file_names).
        let underscore = c == '_' && !(word(prev) && word(next));
        // `&amp;` would be read as an entity.
        let entity = c == '&'
            && chars[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == '#')
                .count()
                > 0
            && chars[i + 1..]
                .iter()
                .find(|c| !(c.is_ascii_alphanumeric() || **c == '#'))
                == Some(&';');
        if always_escaped(c) || underscore || entity || (in_table && c == '|') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A line's start escaped where Markdown would read it as a block (`# `, `- `, `1. `, `>`,
/// a `---` or `===` underline) and its indentation dropped (four spaces are a code block).
pub(super) fn escape_line_start(line: &str) -> String {
    let line = line.trim_start();
    let first = line.chars().next();
    if matches!(first, Some('#' | '-' | '+' | '=' | '>' | '|')) {
        return format!("\\{line}");
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && matches!(line[digits..].chars().next(), Some('.' | ')')) {
        return format!("{}\\{}", &line[..digits], &line[digits..]);
    }
    line.to_string()
}

/// Leading whitespace, the rest, and trailing whitespace.
fn split_space(text: &str) -> (&str, &str, &str) {
    let core = text.trim();
    if core.is_empty() {
        return (text, "", "");
    }
    let start = text.len() - text.trim_start().len();
    let end = start + core.len();
    (&text[..start], core, &text[end..])
}

/// Runs of text with their marks (no links, breaks or images), with marks opened and closed
/// only where they change.
fn marked(runs: &[(&str, Marks)], in_table: bool) -> String {
    let mut out = String::new();
    let mut open: Vec<Mark> = Vec::new();
    let mut pending = String::new();
    for (text, marks) in runs {
        let (lead, core, trail) = split_space(text);
        pending.push_str(lead);
        if core.is_empty() {
            continue;
        }
        let wanted = marks.list();
        let keep = open.iter().take_while(|m| wanted.contains(m)).count();
        while open.len() > keep {
            out.push_str(open.pop().expect("longer than keep").token());
        }
        out.push_str(&std::mem::take(&mut pending));
        for m in wanted {
            if !open.contains(&m) {
                out.push_str(m.token());
                open.push(m);
            }
        }
        out.push_str(&escape(core, in_table));
        pending.push_str(trail);
    }
    while let Some(m) = open.pop() {
        out.push_str(m.token());
    }
    out.push_str(&pending);
    out
}

/// A paragraph's pieces as Markdown on one line (a break is `\` and a new line, or `<br>` in a
/// table). Runs with the same marks and link are merged first. The line starts are not
/// escaped here: see [`escape_line_start`].
pub(super) fn inline(pieces: &[Piece], in_table: bool) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < pieces.len() {
        match &pieces[i] {
            Piece::Break => {
                out.push_str(if in_table { "<br>" } else { "\\\n" });
                i += 1;
            }
            Piece::Image { alt, url } => {
                out.push_str(&format!(
                    "![{}]({url})",
                    escape(&alt.replace('\n', " "), in_table)
                ));
                i += 1;
            }
            Piece::Text { link, .. } => {
                let link = link.clone();
                let mut runs = Vec::new();
                while let Some(Piece::Text {
                    text,
                    marks,
                    link: l,
                }) = pieces.get(i)
                {
                    if *l != link {
                        break;
                    }
                    runs.push((text.as_str(), *marks));
                    i += 1;
                }
                let text = marked(&runs, in_table);
                match link {
                    Some(url) if !text.trim().is_empty() => {
                        let (lead, core, trail) = split_space(&text);
                        let url = url.replace(' ', "%20").replace(')', "%29");
                        out.push_str(&format!("{lead}[{core}]({url}){trail}"));
                    }
                    _ => out.push_str(&text),
                }
            }
        }
    }
    out
}

/// The open list while paragraphs are read: each level's marker width, for the indentation
/// of the next level, and each numbered level's next number.
#[derive(Default)]
pub(super) struct Lists {
    open: Vec<usize>,
    counters: std::collections::HashMap<(String, usize), u64>,
}

impl Lists {
    /// Ends the open list: a paragraph that is not an item came.
    pub(super) fn close(&mut self) {
        self.open.clear();
    }

    /// `text` as an item at `level` of list `list` (`ordered` from `start`), indented under the
    /// open items above it; a shallower item restarts the numbering of the deeper levels.
    pub(super) fn item(
        &mut self,
        list: &str,
        level: usize,
        ordered: Option<u64>,
        text: &str,
    ) -> String {
        let level = level.min(self.open.len());
        self.open.truncate(level);
        self.counters
            .retain(|(l, depth), _| l != list || *depth <= level);
        let marker = match ordered {
            Some(start) => {
                let n = self
                    .counters
                    .entry((list.to_string(), level))
                    .or_insert(start);
                let marker = format!("{n}. ");
                *n += 1;
                marker
            }
            None => "- ".to_string(),
        };
        let indent = " ".repeat(self.open.iter().sum());
        self.open.push(marker.len());
        let inner = " ".repeat(self.open.iter().sum());
        let mut lines = text.lines();
        let mut out = format!(
            "{indent}{marker}{}",
            escape_line_start(lines.next().unwrap_or_default())
        );
        for l in lines {
            out.push('\n');
            out.push_str(&inner);
            out.push_str(&escape_line_start(l));
        }
        out
    }
}

/// A table as GitHub Markdown, its first row the header; short rows are padded.
pub(super) fn table(rows: &[Vec<String>]) -> String {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 {
        return String::new();
    }
    let line = |cells: &[String]| {
        let mut parts: Vec<&str> = cells.iter().map(|c| c.trim()).collect();
        parts.resize(width, "");
        format!("| {} |", parts.join(" | "))
    };
    let mut out = vec![line(&rows[0]), format!("|{}", " --- |".repeat(width))];
    out.extend(rows[1..].iter().map(|r| line(r)));
    out.join("\n")
}

/// Images embedded in one import: each at most [`IMAGE_BYTES`], [`IMAGES_BYTES`] together.
const IMAGE_BYTES: usize = 5 * 1024 * 1024;
const IMAGES_BYTES: usize = 20 * 1024 * 1024;

/// What an import embedded and left out of its images.
#[derive(Default)]
pub(super) struct Images {
    used: usize,
    pub embedded: u32,
    /// Too large, past the budget, or in a format the window does not show.
    pub skipped: u32,
}

impl Images {
    /// `bytes` as a `data:` URL, or `None` (counted) when it cannot be embedded.
    pub(super) fn embed(&mut self, bytes: &[u8]) -> Option<String> {
        let mime = sniff(bytes);
        if mime.is_none() || bytes.len() > IMAGE_BYTES || self.used + bytes.len() > IMAGES_BYTES {
            self.skipped += 1;
            return None;
        }
        self.used += bytes.len();
        self.embedded += 1;
        Some(format!(
            "data:{};base64,{}",
            mime?,
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ))
    }
}

/// The image formats every webview shows, by their first bytes.
fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: Marks = Marks {
        bold: true,
        italic: false,
        strike: false,
    };
    const I: Marks = Marks {
        bold: false,
        italic: true,
        strike: false,
    };
    const N: Marks = Marks {
        bold: false,
        italic: false,
        strike: false,
    };

    fn t(text: &str, marks: Marks) -> Piece {
        Piece::text(text, marks, None)
    }

    #[test]
    fn marks_merge_and_keep_spaces_outside() {
        let pieces = [
            t("A ", N),
            t("bold", B),
            t(" word ", B),
            t("and ", N),
            t("italic", I),
            t(".", N),
        ];
        assert_eq!(inline(&pieces, false), "A **bold word** and *italic*.");
    }

    #[test]
    fn nested_marks_open_and_close_where_they_change() {
        let bi = Marks {
            bold: true,
            italic: true,
            strike: false,
        };
        let pieces = [t("all ", B), t("both", bi), t(" end", B)];
        assert_eq!(inline(&pieces, false), "**all *both* end**");
    }

    #[test]
    fn links_breaks_and_images() {
        let pieces = [
            t("See ", N),
            Piece::text("the site", B, Some("https://x.pt/a b".into())),
            Piece::Break,
            Piece::Image {
                alt: "A [map]".into(),
                url: "data:image/png;base64,AA==".into(),
            },
        ];
        assert_eq!(
            inline(&pieces, false),
            "See [**the site**](https://x.pt/a%20b)\\\n![A \\[map\\]](data:image/png;base64,AA==)"
        );
        assert!(inline(&[Piece::Break], true).contains("<br>"));
        assert!(linkable("HTTPS://a") && linkable("mailto:a@b") && !linkable("file:///etc"));
        assert!(!linkable("javascript:alert(1)"));
    }

    #[test]
    fn syntax_characters_are_escaped() {
        assert_eq!(
            escape("2*3 [x] <b> a_b _c_ `k` ~", false),
            "2\\*3 \\[x\\] \\<b\\> a_b \\_c\\_ \\`k\\` \\~"
        );
        assert_eq!(escape("a|b &amp; & c", true), "a\\|b \\&amp; & c");
        assert_eq!(escape_line_start("# not a heading"), "\\# not a heading");
        assert_eq!(escape_line_start("---"), "\\---");
        assert_eq!(escape_line_start("1. not a list"), "1\\. not a list");
        assert_eq!(escape_line_start("    code?"), "code?");
        assert_eq!(escape_line_start("Plain"), "Plain");
    }

    #[test]
    fn list_items_nest_and_number() {
        let mut lists = Lists::default();
        assert_eq!(lists.item("1", 0, None, "one"), "- one");
        assert_eq!(lists.item("1", 1, Some(1), "sub"), "  1. sub");
        assert_eq!(lists.item("1", 1, Some(1), "sub two"), "  2. sub two");
        assert_eq!(lists.item("1", 2, None, "deep"), "     - deep");
        assert_eq!(lists.item("1", 0, None, "two"), "- two");
        assert_eq!(
            lists.item("1", 1, Some(1), "again"),
            "  1. again",
            "restarts"
        );
        // A level deeper than the open list is the next level.
        lists.close();
        assert_eq!(lists.item("2", 3, Some(3), "# x"), "3. \\# x");
    }

    #[test]
    fn tables_pad_short_rows() {
        let rows = vec![
            vec!["Item".to_string(), "Cost".into()],
            vec!["Rent".to_string()],
        ];
        assert_eq!(table(&rows), "| Item | Cost |\n| --- | --- |\n| Rent |  |");
        assert_eq!(table(&[]), "");
    }

    #[test]
    fn only_known_images_within_the_budget_are_embedded() {
        let mut images = Images::default();
        let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
        assert!(images
            .embed(&png)
            .unwrap()
            .starts_with("data:image/png;base64,"));
        assert!(images.embed(b"<svg/>").is_none());
        assert!(images.embed(&vec![0xFF; IMAGE_BYTES + 1]).is_none());
        assert_eq!((images.embedded, images.skipped), (1, 2));
    }
}
