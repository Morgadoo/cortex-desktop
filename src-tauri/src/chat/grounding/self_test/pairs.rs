//! The questions and answers of the retrieval self-test, taken from the documents themselves:
//! each heading is a question, and the passages of its section are the answer.
//!
//! A heading and its section are two views of one subject written for different jobs, so they
//! test search the way a person's question does (JEPA analysis §2 idea 2). The heading must
//! never be part of any passage, or every search would find it by its own words: headings are
//! cut out of the text before it is split into passages.
//!
//! Headings are Markdown's (`#` lines and underlined ones), which is also what the import layer
//! keeps from other formats (Docling returns Markdown). Generic headings ("Introdução", "Notes")
//! and short ones say nothing about their section and are left out.

use crate::chat::libraries::{passage_spans, tokens};

/// Words, besides generic ones, a heading needs to be a question.
pub(crate) const MIN_WORDS: usize = 3;
/// A section shorter than this (characters) has too little to find.
const MIN_BODY: usize = 200;
/// How much of a passage (characters) must be the section for it to count as the answer.
const MIN_OVERLAP: usize = 100;

/// Heading words that name a kind of section, not its subject, in the interface's languages
/// (written as [`tokens`] writes them: lowercase, without accents).
const GENERIC: &[&str] = &[
    // English
    "introduction",
    "intro",
    "overview",
    "summary",
    "notes",
    "note",
    "conclusion",
    "conclusions",
    "references",
    "appendix",
    "contents",
    "index",
    "background",
    "abstract",
    "acknowledgements",
    "acknowledgments",
    "faq",
    "example",
    "examples",
    "other",
    "misc",
    "sources",
    "links",
    "context",
    "goal",
    "goals",
    "description",
    "general",
    "details",
    // Português
    "introducao",
    "notas",
    "nota",
    "resumo",
    "conclusao",
    "conclusoes",
    "referencias",
    "anexo",
    "anexos",
    "indice",
    "sumario",
    "apendice",
    "bibliografia",
    "glossario",
    "agradecimentos",
    "observacoes",
    "outros",
    "exemplo",
    "exemplos",
    "fontes",
    "ligacoes",
    "contexto",
    "objetivo",
    "objetivos",
    "visao",
    "geral",
    "descricao",
    "enquadramento",
    // Español
    "introduccion",
    "resumen",
    "conclusion",
    "conclusiones",
    "glosario",
    "observaciones",
    "otros",
    "ejemplo",
    "ejemplos",
    "fuentes",
    "enlaces",
    "descripcion",
    // Français
    "resume",
    "annexe",
    "annexes",
    "sommaire",
    "table",
    "matieres",
    "bibliographie",
    "glossaire",
    "remerciements",
    "remarques",
    "autres",
    "exemple",
    "liens",
    "contexte",
    "objectif",
    "objectifs",
    "apercu",
    "generale",
    // Deutsch
    "einleitung",
    "einfuhrung",
    "anmerkungen",
    "notizen",
    "zusammenfassung",
    "fazit",
    "schluss",
    "literatur",
    "quellen",
    "anhang",
    "inhalt",
    "inhaltsverzeichnis",
    "glossar",
    "danksagung",
    "sonstiges",
    "beispiel",
    "beispiele",
    "hintergrund",
    "ziel",
    "ziele",
    "ubersicht",
    "beschreibung",
    "allgemeines",
    // العربية
    "مقدمة",
    "المقدمة",
    "ملاحظات",
    "ملخص",
    "الملخص",
    "خاتمة",
    "الخاتمة",
    "مراجع",
    "المراجع",
    "ملحق",
    "فهرس",
    "المحتويات",
    "مثال",
    "أمثلة",
    "مصادر",
    "روابط",
    "نظرة",
    "عامة",
    "خلاصة",
    "الخلاصة",
];

/// A section: its heading, cleaned, and where its text is in the document without headings.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Section {
    pub heading: String,
    /// Characters, in [`Outline::body`].
    pub start: usize,
    pub end: usize,
}

/// A document with its headings cut out, and where each section is.
#[derive(Debug, Default)]
pub(crate) struct Outline {
    pub body: String,
    pub sections: Vec<Section>,
}

/// The heading a line is, if it is one: `#` to `######`, at most three spaces in.
fn atx(line: &str) -> Option<&str> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[indent..];
    let hashes = rest.len() - rest.trim_start_matches('#').len();
    if indent > 3 || !(1..=6).contains(&hashes) {
        return None;
    }
    let after = &rest[hashes..];
    (after.is_empty() || after.starts_with([' ', '\t']))
        .then(|| after.trim().trim_end_matches('#').trim())
}

/// Whether `line` underlines the line above into a heading (`===` or `---`).
fn underline(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 3 && (t.chars().all(|c| c == '=') || t.chars().all(|c| c == '-'))
}

/// Whether `line` can be an underlined heading's text: plain words, not a list, table or quote.
fn setext_text(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty()
        && t.chars().count() <= 120
        && !t.starts_with(['#', '|', '-', '*', '+', '>', '`', '~', '='])
}

/// The words of a heading without numbering ("2.1", "R9.16 —") and inline markup.
pub(crate) fn clean(heading: &str) -> String {
    let plain: String = heading
        .chars()
        .filter(|c| !matches!(c, '*' | '`' | '_'))
        .collect();
    let mut words = plain.split_whitespace().peekable();
    let numbering = |w: &str| {
        let w = w.trim_end_matches([')', '.', ':']);
        let mut chars = w.chars();
        let first = chars.next();
        !w.is_empty()
            && (w
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == '§')
                || (first.is_some_and(|c| c.is_ascii_uppercase())
                    && w.len() > 1
                    && chars.all(|c| c.is_ascii_digit() || c == '.')))
    };
    if words.peek().is_some_and(|w| numbering(w)) {
        words.next();
        if words
            .peek()
            .is_some_and(|w| matches!(*w, "—" | "–" | "-" | ":" | "·"))
        {
            words.next();
        }
    }
    words.collect::<Vec<_>>().join(" ")
}

/// Whether a cleaned heading says enough about its section to be a question.
pub(crate) fn telling(heading: &str) -> bool {
    tokens(heading)
        .iter()
        .filter(|w| !GENERIC.contains(&w.as_str()))
        .count()
        >= MIN_WORDS
}

/// Cuts the headings out of `text` and notes where each section's text lies. A section runs to
/// the next heading of any level; code blocks are text, never headings.
pub(crate) fn outline(text: &str) -> Outline {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Outline::default();
    let mut chars = 0;
    let mut open: Option<(String, usize)> = None;
    let mut fenced = false;
    let mut i = 0;
    fn close(open: &mut Option<(String, usize)>, out: &mut Outline, at: usize) {
        if let Some((heading, start)) = open.take() {
            out.sections.push(Section {
                heading,
                start,
                end: at,
            });
        }
    }
    while i < lines.len() {
        let line = lines[i];
        let fence = line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~");
        let heading = if fenced || fence {
            None
        } else if let Some(h) = atx(line) {
            Some((h.to_string(), 1))
        } else if setext_text(line)
            && (i == 0 || lines[i - 1].trim().is_empty())
            && lines.get(i + 1).is_some_and(|next| underline(next))
        {
            Some((line.trim().to_string(), 2))
        } else {
            None
        };
        if fence {
            fenced = !fenced;
        }
        if let Some((h, used)) = heading {
            close(&mut open, &mut out, chars);
            open = Some((clean(&h), chars));
            i += used;
            continue;
        }
        out.body.push_str(line);
        out.body.push('\n');
        chars += line.chars().count() + 1;
        i += 1;
    }
    close(&mut open, &mut out, chars);
    out
}

/// One question of the self-test: a heading and the passages (by index) that hold its section.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pair {
    pub heading: String,
    pub gold: Vec<usize>,
}

/// The passages of a set of documents, with headings cut out, and the questions on them.
#[derive(Debug, Default, Clone)]
pub(crate) struct Set {
    pub passages: Vec<String>,
    pub pairs: Vec<Pair>,
}

impl Set {
    /// Adds a document; only one with questions adds its passages, and none once the set holds
    /// `max_passages` (the embedding work is bounded).
    pub(crate) fn add(&mut self, text: &str, max_passages: usize) {
        let outline = outline(text);
        let chars: Vec<char> = outline.body.chars().collect();
        let spans = passage_spans(&chars);
        let base = self.passages.len();
        let mut pairs = Vec::new();
        for s in &outline.sections {
            let body: String = chars[s.start..s.end].iter().collect();
            if body.trim().chars().count() < MIN_BODY || !telling(&s.heading) {
                continue;
            }
            let need = MIN_OVERLAP.min((s.end - s.start) / 2);
            let gold: Vec<usize> = spans
                .iter()
                .enumerate()
                .filter(|(_, (a, b))| (*b).min(s.end).saturating_sub((*a).max(s.start)) >= need)
                .map(|(i, _)| base + i)
                .collect();
            if !gold.is_empty() {
                pairs.push(Pair {
                    heading: s.heading.clone(),
                    gold,
                });
            }
        }
        if pairs.is_empty() || base + spans.len() > max_passages {
            return;
        }
        self.passages.extend(
            spans
                .iter()
                .map(|(a, b)| chars[*a..*b].iter().collect::<String>().trim().to_string()),
        );
        self.pairs.extend(pairs);
    }

    /// Drops headings that appear more than once (each would have several right answers), then
    /// keeps at most `max` questions, evenly spread over the documents.
    pub(crate) fn settle(&mut self, max: usize) {
        let key = |h: &str| {
            h.to_lowercase()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut seen = std::collections::HashMap::new();
        for p in &self.pairs {
            *seen.entry(key(&p.heading)).or_insert(0) += 1;
        }
        self.pairs.retain(|p| seen[&key(&p.heading)] == 1);
        if self.pairs.len() > max && max > 0 {
            let n = self.pairs.len();
            let pairs = std::mem::take(&mut self.pairs);
            self.pairs = pairs
                .into_iter()
                .enumerate()
                .filter(|(i, _)| i * max / n != (i + 1) * max / n)
                .map(|(_, p)| p)
                .collect();
        }
    }
}
