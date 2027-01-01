//! Tests of reading documents that somebody else made: the limits, and what is said past them.

use super::*;
use crate::support::archive::zip_of;

const TOO_LARGE: &str = "The file is too large to read.";
const TEXT: &[u8] = b"<w:p><w:t>Hello</w:t></w:p>";

/// 2 MiB of one letter, which deflate to about 2 KiB.
fn bomb() -> Vec<u8> {
    vec![b'a'; 2 * 1024 * 1024]
}

fn refused(result: Result<String, ChatError>) -> String {
    String::from(result.unwrap_err())
}

#[test]
fn a_document_that_unpacks_to_far_more_than_it_weighs_is_refused() {
    for (ext, part) in [
        ("docx", "word/document.xml"),
        ("pptx", "ppt/slides/slide1.xml"),
        ("odt", "content.xml"),
        ("odp", "content.xml"),
    ] {
        let bytes = zip_of(&[(part, &bomb())]);
        assert!(bytes.len() < 10_000);
        assert_eq!(refused(office_text(&bytes, ext)), TOO_LARGE, "{ext}");
    }
    assert_eq!(
        refused(office_text(b"not a zip", "docx")),
        "The file is damaged."
    );
}

#[test]
fn the_parts_of_a_document_share_one_limit() {
    let slides = zip_of(&[
        ("ppt/slides/slide1.xml", b"<a:t>One</a:t>"),
        ("ppt/slides/slide2.xml", b"<a:t>Two</a:t>"),
    ]);
    assert!(office_text_within(&slides, "pptx", &mut 28).is_ok());
    let over = office_text_within(&slides, "pptx", &mut 27);
    assert_eq!(refused(over), TOO_LARGE);
}

#[test]
fn pictures_are_not_unpacked_for_the_text() {
    // Unpacking this picture would be refused, so the text comes only if it stays packed.
    let bytes = zip_of(&[("word/document.xml", TEXT), ("word/media/a.bmp", &bomb())]);
    assert_eq!(office_text(&bytes, "docx").unwrap(), "Hello");
}

#[test]
fn a_document_in_an_archive_is_read_under_the_same_limits() {
    let bad = zip_of(&[("word/document.xml", &bomb())]);
    let good = zip_of(&[("word/document.xml", TEXT)]);
    let archive = zip_of(&[
        ("bad.docx", &bad),
        ("good.docx", &good),
        ("huge.txt", &bomb()),
        ("note.txt", b"A note"),
    ]);
    let text = zip_text(&archive, 10_000).unwrap();
    assert!(text.contains("Hello") && text.contains("A note"), "{text}");
    assert!(text.ends_with("(Not read: bad.docx, huge.txt)"), "{text}");
}

#[test]
fn a_sync_goes_on_past_a_document_it_refuses_and_names_it() {
    let (config, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let bad = folder.path().join("a-bad.docx");
    std::fs::write(&bad, zip_of(&[("word/document.xml", &bomb())])).unwrap();
    let good = zip_of(&[("word/document.xml", TEXT)]);
    std::fs::write(folder.path().join("b-good.docx"), good).unwrap();
    std::fs::write(folder.path().join("c-note.md"), "A note").unwrap();
    let library = create(config.path(), "Shared", "").unwrap();
    let report = add_folder(config.path(), &library.id, folder.path()).unwrap();
    assert_eq!(report.added, 2);
    assert_eq!(report.errors, [format!("{}: {TOO_LARGE}", bad.display())]);
}

#[test]
fn a_changed_document_keeps_its_old_text_until_the_new_one_is_there() {
    let (config, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (config, file) = (config.path(), folder.path().join("plan.docx"));
    let mut time = std::time::UNIX_EPOCH;
    let mut put = |text: &[u8]| {
        std::fs::write(&file, zip_of(&[("word/document.xml", text)])).unwrap();
        time += std::time::Duration::from_secs(60);
        let open = std::fs::File::options().write(true).open(&file).unwrap();
        open.set_modified(time).unwrap();
    };
    put(b"<w:p><w:t>Rita orders laptops</w:t></w:p>");
    let id = create(config, "Shared", "").unwrap().id;
    add_folder(config, &id, folder.path()).unwrap();
    let docs = docs_dir(config, &id).unwrap();
    let old = docs.join(format!(
        "{}.txt",
        load(config, &id).unwrap().documents[0].id
    ));
    let vectors = old.with_extension("model.vec.json");
    std::fs::write(&vectors, "[]").unwrap();
    let finds = |word: &str| !search(config, &[], word, 3).is_empty();

    // Refused, and again at the next sync: the old text and its vectors stay.
    put(&bomb());
    for _ in 0..2 {
        let report = sync(config, &id).unwrap();
        assert_eq!((report.added, report.updated, report.removed), (0, 0, 0));
        assert_eq!(report.errors, [format!("{}: {TOO_LARGE}", file.display())]);
        assert!(finds("Rita") && vectors.exists());
    }

    // It ends before the library is saved: the library still names the old text.
    put(b"<w:p><w:t>Tomas orders laptops</w:t></w:p>");
    let blocked = docs.with_file_name("library.json.tmp");
    std::fs::create_dir(&blocked).unwrap();
    assert!(sync(config, &id).is_err());
    assert!(finds("Rita") && vectors.exists());

    std::fs::remove_dir(&blocked).unwrap();
    let report = sync(config, &id).unwrap();
    assert_eq!((report.added, report.updated), (0, 1));
    assert!(finds("Tomas") && !finds("Rita") && !old.exists() && !vectors.exists());

    // Without text it leaves, and nothing is said.
    put(b"<w:p></w:p>");
    let report = sync(config, &id).unwrap();
    assert_eq!((report.added, report.updated), (0, 1));
    assert!(report.errors.is_empty() && load(config, &id).unwrap().documents.is_empty());
}

#[test]
fn two_syncs_of_one_library_do_not_run_together() {
    use std::sync::{mpsc, Arc};
    let (config, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(folder.path().join("a.md"), "A note").unwrap();
    let config = config.path().to_path_buf();
    let [one, other] = ["One", "Other"].map(|name| {
        let mut library = create(&config, name, "").unwrap();
        library.folders = vec![folder.path().to_string_lossy().into_owned()];
        save(&config, &library).unwrap();
        library.id
    });
    let documents = |id: &str| load(&config, id).unwrap().documents.len();
    let state = Arc::new(crate::chat::ChatState::default());
    let running = tauri::async_runtime::block_on(state.syncing(&one));
    // Another library does not wait for this one.
    drop(tauri::async_runtime::block_on(state.syncing(&other)));
    let (done, ended) = mpsc::channel();
    let (dir, on) = (config.clone(), state.clone());
    std::thread::spawn(move || {
        sync_all(&dir, &on);
        done.send(()).unwrap();
    });
    let wait = std::time::Duration::from_millis(500);
    assert!(ended.recv_timeout(wait).is_err());
    assert_eq!(documents(&one), 0);
    drop(running);
    ended.recv_timeout(20 * wait).unwrap();
    assert_eq!((documents(&one), documents(&other)), (1, 1));
}

#[test]
fn a_file_in_a_folder_and_in_one_inside_it_is_one_document() {
    let (config, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (config, inside) = (config.path(), folder.path().join("inside"));
    std::fs::create_dir(&inside).unwrap();
    std::fs::write(inside.join("a.md"), "A note").unwrap();
    let id = create(config, "Shared", "").unwrap().id;
    let mut library = load(config, &id).unwrap();
    library.folders = [folder.path(), &inside]
        .map(|f| f.to_string_lossy().into_owned())
        .into();
    save(config, &library).unwrap();
    let report = sync(config, &id).unwrap();
    assert_eq!((report.added, report.updated), (1, 0));
    assert_eq!(load(config, &id).unwrap().documents.len(), 1);
}

#[test]
fn the_documents_in_an_archive_import_share_its_limit() {
    let config = tempfile::tempdir().unwrap();
    let id = create(config.path(), "Wiki", "").unwrap().id;
    // 110 MiB each, in parts too small for the ratio; the import may unpack 300.
    let notes: Vec<String> = (0..110).map(|i| format!("word/footnotes{i}.xml")).collect();
    let blank = vec![b'<'; 1024 * 1024];
    let mut parts: Vec<(&str, &[u8])> = vec![("word/document.xml", TEXT)];
    parts.extend(notes.iter().map(|n| (n.as_str(), &blank[..])));
    let page = zip_of(&parts);
    let export = zip_of(&[("a.docx", &page), ("b.docx", &page), ("c.docx", &page)]);
    let report = import_archive(config.path(), &id, &export).unwrap();
    assert_eq!(report.added, 2);
    assert_eq!(report.skipped, [format!("c.docx: {TOO_LARGE}")]);
}

#[test]
fn an_archive_import_names_what_it_refuses_and_counts_the_archives_inside() {
    let config = tempfile::tempdir().unwrap();
    let library = create(config.path(), "Wiki", "").unwrap();
    let inner = zip_of(&[("page.md", b"A page"), ("bad.md", &bomb())]);
    let export = zip_of(&[
        ("part.zip", &inner),
        ("broken.zip", b"not a zip"),
        ("home.md", b"Home"),
    ]);
    let report = import_archive(config.path(), &library.id, &export).unwrap();
    assert_eq!(report.added, 2);
    assert_eq!(
        report.skipped,
        [
            format!("bad.md: {TOO_LARGE}"),
            "broken.zip: The file is damaged.".to_string()
        ]
    );
    let small = zip_of(&[("page.md", b"A page")]);
    let nested = zip_of(&[("one.zip", &small), ("two.zip", &small)]);
    let all = 2 * (small.len() as u64 + 6);
    assert!(archive_files(&nested, 0, &mut all.clone()).is_ok());
    assert_eq!(
        archive_files(&nested, 0, &mut (all - 1)).unwrap_err(),
        Refusal::Full
    );
}

#[test]
fn a_text_full_of_ampersands_is_read_at_once() {
    assert_eq!(
        decode_entities("&lt;a&gt; &amp; b & c, and then &#8364; &#x41; &nbsp; &notanentity; &"),
        "<a> & b & c, and then \u{20ac} A &nbsp; &notanentity; &"
    );
    // A loose one just before an entity keeps both as written, as it always has.
    assert_eq!(decode_entities("a & b &amp; c"), "a & b &amp; c");
    // Each `&` used to look for its `;` to the end of the text: this took 16 seconds.
    let many = "&".repeat(1024 * 1024);
    let begun = std::time::Instant::now();
    assert_eq!(decode_entities(&many), many);
    assert!(begun.elapsed() < std::time::Duration::from_secs(4));
}
