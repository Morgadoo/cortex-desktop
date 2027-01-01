//! Reads every page from outside (`scripts/check-layers.py`). Nested tags cost far more than their
//! size, and a very deep tree ends the app: past a limit tags are left out, and the text stays.

use std::cell::Cell;
use std::time::{Duration, Instant};

use html5ever::tokenizer::{BufferQueue, CharacterTokens, StartTag, TagToken};
use html5ever::tokenizer::{Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerResult};
use html5ever::tree_builder::{Tracer, TreeBuilder, TreeSink};
use scraper::{node::Text, Html, HtmlTreeSink, Node, Selector};

type Id = <HtmlTreeSink as TreeSink>::Handle;

/// Tags open at once. Browsers stop at 512; the deepest of thirty real pages has 43.
const DEEP: usize = 128;
/// What these hold is not text of the page, so they are left out later than the others.
const RAW: [&str; 6] = ["script", "style", "title", "textarea", "noscript", "iframe"];

struct Bounded {
    builder: TreeBuilder<Id, HtmlTreeSink>,
    /// Tags open now, how many of them the last token opened, and the newest.
    open: Cell<(usize, usize, Option<Id>)>,
    /// The most attributes of a tag, and what the tags may still cost.
    attributes: Cell<usize>,
    left: Cell<usize>,
}

impl Tracer for Bounded {
    type Handle = Id;

    fn trace_handle(&self, id: &Id) {
        let (open, new, newest) = self.open.get();
        let new = new + usize::from(Some(*id) > newest);
        self.open.set((open + 1, new, newest.max(Some(*id))));
    }
}

impl TokenSink for Bounded {
    type Handle = Id;

    fn process_token(&self, mut token: Token, line: u64) -> TokenSinkResult<Id> {
        let (open, _, newest) = self.open.get();
        if let TagToken(tag) = &token {
            let raw = RAW.contains(&&*tag.name);
            let deep = open > if raw { 2 * DEEP } else { DEEP };
            if deep && tag.kind == StartTag || !raw && self.left.get() == 0 {
                token = CharacterTokens(" ".into());
            } else {
                self.attributes.update(|most| most.max(tag.attrs.len()));
            }
        }
        let result = self.builder.process_token(token, line);
        self.open.set((0, 0, newest));
        self.builder.trace_handles(self);
        // One token can open again, with their attributes, all the tags that were left open.
        let (open, new, _) = self.open.get();
        let cost = open.pow(2) + new.saturating_sub(1) * (500 + 200 * self.attributes.get());
        self.left.update(|left| left.saturating_sub(cost));
        result
    }

    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.builder
            .adjusted_current_node_present_but_not_in_html_namespace()
    }
}

/// `html` read as a document, exactly as `scraper` reads it when it is within the limits.
pub fn document(html: &str) -> Html {
    let begun = Instant::now();
    // For what `left` does not count. The largest of those pages takes 3 seconds in a debug build.
    read(html, || begun.elapsed() < Duration::from_secs(10))
}

fn read(html: &str, mut time: impl FnMut() -> bool) -> Html {
    let bounded = Bounded {
        builder: TreeBuilder::new(HtmlTreeSink::new(Html::new_document()), Default::default()),
        open: Cell::default(),
        attributes: Cell::default(),
        left: Cell::new(200_000_000 + 50 * html.len()),
    };
    let tokenizer = Tokenizer::new(bounded, Default::default());
    let (input, mut rest) = (BufferQueue::default(), html);
    while !rest.is_empty() && time() {
        let (piece, after) = rest.split_at(rest.floor_char_boundary(4096));
        input.push_back(piece.into());
        while let TokenizerResult::Script(_) = tokenizer.feed(&input) {}
        rest = after;
    }
    tokenizer.end();
    let mut page = tokenizer.sink.builder.sink.finish();
    let body = Selector::parse("body").expect("selector");
    let body = page.select(&body).next().map(|b| b.id());
    if let Some(id) = body.filter(|_| !rest.is_empty()) {
        // First, so that it stays when only the beginning of the text is used.
        let text = "(Only a part of this page was read: the rest took too long.) ".into();
        let mut body = page.tree.get_mut(id).expect("the body");
        body.prepend(Node::Text(Text { text }));
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(page: &Html) -> String {
        let text = page.root_element().text().collect::<Vec<_>>().join(" ");
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Without a clock: a slow computer changes nothing.
    fn whole(html: &str) -> Html {
        read(html, || true)
    }

    fn elements(page: &Html) -> impl Iterator<Item = scraper::ElementRef<'_>> {
        page.tree.nodes().filter_map(scraper::ElementRef::wrap)
    }

    #[test]
    fn an_ordinary_page_is_read_as_scraper_reads_it() {
        let table = "<table><tr><td>One<td>Two<p>moved</table>";
        let nested = format!("{}deep{}", "<div>".repeat(100), "</div>".repeat(100));
        for page in [
            "",
            "Only text &amp; no tag",
            "<!doctype html><title>T &eacute;</title><p class=a id=b>One<p>Two<br>Three<script>if (a<b) {}</script>",
            "<b><i>crossed</b> tags</i><a href=/x>link<a>another</a><svg><path d=M0><title>Drawing</title></svg>",
            "<ul><li>a<li>b</ul><template><p>held</p></template><select><option>1<option>2</select>",
            "<frameset><frame></frameset>",
            table,
            &nested,
            // Over a piece's end, in the middle of a letter, of a tag and of an entity.
            &"<p title='\u{e9}\u{4e2d}'>\u{e9}\u{4e2d}\u{1f600}&amp;</p>".repeat(2_000),
        ] {
            assert!(whole(page) == Html::parse_document(page), "{page:.60}");
        }
    }

    #[test]
    fn a_page_with_very_deep_tags_keeps_its_text() {
        let deep = 20_000;
        let page = whole(&format!(
            "<p>before</p>{}deep<script>code()</script><b>bold</b>{}<p>after</p>",
            "<div>".repeat(deep),
            "</div>".repeat(deep)
        ));
        let most = elements(&page).map(|e| e.ancestors().count()).max();
        assert!(most.unwrap() < 140, "{most:?}");
        let script = Selector::parse("script").unwrap();
        assert_eq!(text(&page), "before deep code() bold after");
        assert_eq!(page.select(&script).count(), 1);
    }

    #[test]
    fn tags_left_open_are_not_opened_again_without_end() {
        // Each paragraph opens again all the tags before it: two million elements.
        let many: String = (0..2_000).map(|i| format!("<p><b id={i}>x</p>")).collect();
        let page = whole(&many);
        assert!(elements(&page).count() < 200_000);
        assert_eq!(text(&page).matches('x').count(), 2_000);
        // And with a thousand attributes each: ten million of them.
        let names: String = (0..1_000).map(|i| format!(" a{i}")).collect();
        let many: String = (0..10).map(|i| format!("<p><b id={i}{names}>")).collect();
        let page = whole(&(many + &"</p><p>x".repeat(1_000)));
        let attributes: usize = elements(&page).map(|e| e.value().attrs().count()).sum();
        assert!(attributes < 2_000_000, "{attributes}");
        assert_eq!(text(&page).matches('x').count(), 1_000);
    }

    #[test]
    fn a_page_that_was_not_read_to_its_end_says_so_first() {
        let said = "(Only a part of this page was read: the rest took too long.)";
        // It stops in a paragraph, and in a script, where nothing would be seen.
        for begin in ["<title>T</title><p>", "<title>T</title><p>Seen</p><script>"] {
            let html = format!("{begin}{}</script><p>The end", "word ".repeat(2_000));
            let mut pieces = 0;
            let cut = read(&html, || {
                pieces += 1;
                pieces < 2
            });
            let body = Selector::parse("body").unwrap();
            let body = cut.select(&body).next().unwrap();
            let first = body.text().next().unwrap();
            assert_eq!(first.trim_end(), said);
            assert!(!text(&cut).contains("The end"));
            assert!(!text(&whole(&html)).contains(said));
        }
    }
}
