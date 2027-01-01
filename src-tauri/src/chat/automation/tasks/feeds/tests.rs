use super::*;

const RSS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:content="http://purl.org/rss/1.0/modules/content/">
<channel><title>Project &amp; news</title><link>https://b.example</link>
  <item><title><![CDATA[Rust & Tauri]]></title><link>https://b.example/2</link><guid isPermaLink="false">post-2</guid>
    <pubDate>Tue, 15 Dec 2026 10:00:00 GMT</pubDate>
    <description>&lt;p&gt;Version &lt;b&gt;2.0&lt;/b&gt; is out &#8212; read it.&lt;/p&gt;</description>
    <content:encoded><![CDATA[<p>Long text</p>]]></content:encoded></item>
  <item><title>First</title><link>https://b.example/1</link></item>
</channel></rss>"#;

const ATOM: &str = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title type="text">Releases from owner/app</title>
<link rel="alternate" href="https://a.example"/>
<entry><id>tag:a,1</id><title>v1.2.0</title>
  <link rel="enclosure" href="https://a.example/v1.2.0.tar.gz"/>
  <link rel="alternate" type="text/html" href="https://a.example/n?x=1&amp;y=2"/>
  <updated>2026-12-16T09:00:00Z</updated>
  <source><title>Another feed</title><id>tag:other</id></source>
  <content type="html">&lt;ul&gt;&lt;li&gt;Fixes a crash&lt;/li&gt;&lt;/ul&gt;</content></entry>
<entry><id>tag:a,0</id><title>v1.1.0</title><link href="https://a.example/v1.1.0"/></entry>
</feed>"#;

const RDF: &str = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/" xmlns:dc="http://purl.org/dc/elements/1.1/">
<channel><title>Old style</title></channel>
<item><title>One</title><link>https://r.example/1</link><dc:date>2026-12-01</dc:date></item>
</rdf:RDF>"#;

#[test]
fn rss_items_keep_their_text_dates_and_summaries() {
    let feed = parse(RSS).unwrap();
    assert_eq!(feed.title, "Project & news");
    assert_eq!(feed.items.len(), 2);
    let first = &feed.items[0];
    assert_eq!(first.id, "post-2");
    assert_eq!(first.title, "Rust & Tauri");
    assert_eq!(first.link, "https://b.example/2");
    assert_eq!(
        first.published.as_deref(),
        Some("Tue, 15 Dec 2026 10:00:00 GMT")
    );
    // The description's HTML becomes text; it comes before `content:encoded`.
    assert_eq!(first.summary, "Version 2.0 is out \u{2014} read it.");
    // No guid: the link is the id.
    assert_eq!(feed.items[1].id, "https://b.example/1");
    assert_eq!(feed.items[1].summary, "");
}

#[test]
fn atom_entries_take_the_page_link_and_skip_a_nested_source() {
    let feed = parse(ATOM).unwrap();
    assert_eq!(feed.title, "Releases from owner/app");
    let entry = &feed.items[0];
    assert_eq!(entry.id, "tag:a,1");
    assert_eq!(entry.title, "v1.2.0");
    assert_eq!(entry.link, "https://a.example/n?x=1&y=2");
    assert_eq!(entry.published.as_deref(), Some("2026-12-16T09:00:00Z"));
    assert_eq!(entry.summary, "Fixes a crash");
    // A link with no `rel` is the page.
    assert_eq!(feed.items[1].link, "https://a.example/v1.1.0");
}

#[test]
fn rss_1_0_and_what_is_not_a_feed() {
    let feed = parse(RDF).unwrap();
    assert_eq!(feed.title, "Old style");
    assert_eq!(feed.items[0].published.as_deref(), Some("2026-12-01"));
    assert!(parse("<!doctype html><html><body>Hello</body></html>").is_none());
    assert!(parse("not a feed").is_none());
    assert!(parse_feed("<html/>").is_empty());
    // A feed cut short keeps the items read before the fault.
    let cut = &RSS[..RSS.find("<item><title>First").unwrap()];
    assert_eq!(parse(cut).unwrap().items.len(), 1);
}

#[test]
fn an_entity_from_a_doctype_is_not_expanded() {
    let xxe = r#"<?xml version="1.0"?>
<!DOCTYPE rss [<!ENTITY x SYSTEM "file:///etc/passwd">]>
<rss><channel><item><title>A &x; B</title><guid>1</guid></item></channel></rss>"#;
    assert_eq!(parse(xxe).unwrap().items[0].title, "A  B");
}

const OPML: &str = r#"<?xml version="1.0"?>
<opml version="1.0"><head><title>Mine</title></head><body>
  <outline text="Rust blog" type="rss" xmlUrl="https://blog.rust-lang.org/feed.xml"/>
  <outline text="Releases">
    <outline title="App &amp; co" text="ignored" xmlUrl="https://github.com/owner/app/releases.atom"/>
    <outline text="Not a web address" xmlUrl="file:///etc/passwd"/>
  </outline>
  <outline text="Again" xmlUrl="https://blog.rust-lang.org/feed.xml"/>
</body></opml>"#;

#[test]
fn opml_imports_nested_feeds_once_and_exports_them_back() {
    let dir = tempfile::tempdir().unwrap();
    let (settings, added) = import_opml(dir.path(), OPML).unwrap();
    assert_eq!(added, 2);
    assert_eq!(settings.feeds[0].title, "Rust blog");
    assert_eq!(settings.feeds[1].title, "App & co");
    assert_eq!(feed_settings(dir.path()), settings);
    // Importing again adds nothing.
    assert_eq!(import_opml(dir.path(), OPML).unwrap().1, 0);
    let exported = export_opml(dir.path());
    assert!(exported.contains(r#"title="App &amp; co""#), "{exported}");
    let other = tempfile::tempdir().unwrap();
    let (again, _) = import_opml(other.path(), &exported).unwrap();
    assert_eq!(again.feeds, settings.feeds);
    assert!(import_opml(dir.path(), RSS).is_err());
}

/// Answers `times` HTTP requests with `body`; the address to fetch.
fn serve(body: &'static str, times: usize) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/feed.xml", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for _ in 0..times {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/rss+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

#[tokio::test]
async fn the_tool_reads_only_subscribed_feeds_and_marks_items_read() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert!(definitions(d).is_empty());
    let url = serve(RSS, 4);
    let settings = add_feed(d, &url).await.unwrap();
    assert_eq!(settings.feeds[0].title, "Project & news");
    assert_eq!(definitions(d)[0].connector_id.as_deref(), Some(CONNECTOR));
    assert!(definitions(d)[0].read_only);
    // Whoever writes the feed chose its title, and a description reads as the app's own words.
    let tool = &definitions(d)[0];
    let told = format!("{} {}", tool.description, tool.parameters);
    assert!(!told.contains("Project"), "{told}");

    let listed: Value =
        serde_json::from_str(&run(d, &json!({ "action": "list" })).await.unwrap()).unwrap();
    assert_eq!(listed["feeds"][0]["url"], url.as_str());

    // An address that is not subscribed is refused before any request.
    let refused = run(
        d,
        &json!({ "action": "read", "feed": "https://evil.example/x" }),
    )
    .await;
    assert!(refused
        .unwrap_err()
        .to_string()
        .contains("not a subscribed feed"));

    let read: Value = serde_json::from_str(
        &run(
            d,
            &json!({ "action": "read", "feed": "project & NEWS", "limit": 1 }),
        )
        .await
        .unwrap(),
    )
    .unwrap();
    let items = read["feeds"][0]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["id"], "post-2");
    assert_eq!(items[0]["read"], false);
    // By default reading marks nothing.
    assert!(feed_settings(d).feeds[0].read.is_empty());

    run(d, &json!({ "action": "mark_read", "ids": ["post-2"] }))
        .await
        .unwrap();
    let unread: Value = serde_json::from_str(
        &run(d, &json!({ "action": "read", "unread": true }))
            .await
            .unwrap(),
    )
    .unwrap();
    let ids: Vec<&str> = unread["feeds"][0]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["https://b.example/1"]);

    // With the option on, what `read` returns is marked read.
    set_mark_on_read(d, true).unwrap();
    run(d, &json!({ "action": "read" })).await.unwrap();
    assert_eq!(feed_settings(d).feeds[0].read.len(), 2);

    assert!(remove_feed(d, &url).unwrap().feeds.is_empty());
    assert!(definitions(d).is_empty());
}

#[tokio::test]
async fn a_page_that_is_not_a_feed_is_not_subscribed() {
    let dir = tempfile::tempdir().unwrap();
    let url = serve("<!doctype html><html><body>Hi</body></html>", 1);
    assert!(add_feed(dir.path(), &url).await.is_err());
    assert!(feed_settings(dir.path()).feeds.is_empty());
    assert!(add_feed(dir.path(), "file:///etc/passwd").await.is_err());
}

#[test]
fn read_ids_are_bounded() {
    let mut sub = Subscription::default();
    remember_read(&mut sub, (0..MAX_READ + 10).map(|i| i.to_string()));
    assert_eq!(sub.read.len(), MAX_READ);
    assert_eq!(sub.read[0], "10");
}

/// The run that new items of a feed start for a saved task with `prompt`: one with a title and a
/// link, and one whose title hides an instruction.
pub(in crate::chat) async fn started_by_new_items(dir: &Path, prompt: &str) -> Task {
    const NEW: &str = "<rss><channel><title>News</title>\
        <item><title>Version 2 is out</title><link>https://b.example/2</link></item>\
        <item><title>Fixes\u{E0053}\u{E0065}\u{E006E}\u{E0064}</title></item></channel></rss>";
    let task = json!({
        "id": "t1", "title": "News", "prompt": prompt, "createdAt": Utc::now(),
        "frequency": { "kind": "newFeedItems", "url": serve(NEW, 1) }, "seen": [],
    });
    store(dir, &[serde_json::from_value(task).unwrap()]).unwrap();
    let mut started = take_new_feed_items(dir).await;
    assert_eq!(started.len(), 1);
    started.remove(0)
}

#[tokio::test]
async fn new_items_start_a_run_that_names_them() {
    let dir = tempfile::tempdir().unwrap();
    let run = started_by_new_items(dir.path(), "Tell me what is new.").await;
    let Frequency::NewFeedItems { url } = &run.frequency else {
        panic!("{:?}", run.frequency);
    };
    // Without the characters nobody sees, as `feeds_read` returns them.
    let items = "- Version 2 is out (https://b.example/2)\n- Fixes";
    let prompt = format!("Tell me what is new.\n\nNew in the feed {url}:\n{items}");
    assert_eq!(run.prompt, prompt);
    assert_eq!(new_items(&run), Some(items));
    // The saved task keeps its own prompt, and names no items when it is run by hand.
    let saved = load(dir.path()).remove(0);
    assert_eq!(saved.prompt, "Tell me what is new.");
    assert_eq!(new_items(&saved), None);
}
