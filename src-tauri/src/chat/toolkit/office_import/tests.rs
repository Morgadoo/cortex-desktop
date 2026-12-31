//! Tests of importing a file as an artifact: each format makes its type, keeps the original and
//! can be edited; a file the import refuses makes nothing.

use super::*;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::canvas::Owner;

fn docx() -> Vec<u8> {
    docx::tests::docx_of(
        "<w:p><w:r><w:t>Hello from Word</w:t></w:r></w:p>",
        "",
        &[(
            "docProps/core.xml",
            br#"<cp:coreProperties xmlns:cp="cp" xmlns:dc="dc"><dc:title>Shop plan</dc:title></cp:coreProperties>"#,
        )],
    )
}

fn imported(outcome: ImportOutcome) -> ImportedFile {
    match outcome {
        ImportOutcome::Imported(f) => f,
        ImportOutcome::Refused { reason } => panic!("refused: {reason:?}"),
    }
}

fn refusal(outcome: ImportOutcome) -> ImportRefusal {
    match outcome {
        ImportOutcome::Refused { reason } => reason,
        ImportOutcome::Imported(f) => panic!("imported {f:?}"),
    }
}

#[test]
fn a_word_file_becomes_an_editable_document_that_keeps_its_original() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let bytes = docx();
    let file = imported(
        import(
            &Readers::default(),
            d,
            "plan.docx",
            bytes.clone(),
            Owner::None,
        )
        .unwrap(),
    );
    assert_eq!(
        (file.kind.as_str(), file.title.as_str()),
        ("document", "Shop plan")
    );
    assert!(file.left.is_empty());
    let canvas = crate::chat::canvas::load(d, &file.id).unwrap();
    assert_eq!(canvas.content(), "Hello from Word\n");
    assert_eq!(
        canvas.conversation_id, "",
        "imported from the gallery: no chat"
    );

    let store = ArtifactStore::local(d);
    let envelope = store.load(&file.id.parse().unwrap()).unwrap();
    assert_eq!(
        envelope.provenance.created_by,
        cortex_artifacts::Actor::local_user()
    );
    let source = &envelope.provenance.sources.as_ref().unwrap()[0];
    assert_eq!(source.reference, "upload:plan.docx");
    assert_eq!(store.original(&envelope).unwrap(), Some(bytes.clone()));

    // No chat's model may change it; the person edits it like any document, and the original stays.
    assert!(
        crate::chat::canvas::write(d, "other-chat", Some(&file.id), None, "x", "assistant")
            .is_err()
    );
    crate::chat::canvas::write(d, "", Some(&file.id), None, "Hello, edited", "user").unwrap();
    let edited = store.load(&envelope.id).unwrap();
    assert_eq!(edited.versions.len(), 2);
    assert_eq!(store.original(&edited).unwrap(), Some(bytes));

    // It is listed in the gallery with where it came from.
    let item = crate::chat::gallery::list(d).remove(0);
    assert_eq!(item.imported.as_deref(), Some("plan.docx"));
}

#[test]
fn each_format_makes_its_type() {
    let dir = tempfile::tempdir().unwrap();
    let mut wb = rust_xlsxwriter::Workbook::new();
    wb.add_worksheet().write_string(0, 0, "Total").unwrap();
    let xlsx = wb.save_to_buffer().unwrap();
    let sheet = imported(
        import(
            &Readers::default(),
            dir.path(),
            "Budget 2027.xlsx",
            xlsx,
            Owner::None,
        )
        .unwrap(),
    );
    assert_eq!(
        (sheet.kind.as_str(), sheet.title.as_str()),
        ("sheet", "Budget 2027")
    );
    assert_eq!(
        crate::chat::canvas::load(dir.path(), &sheet.id)
            .unwrap()
            .content(),
        "Total"
    );

    let deck = pptx::tests::empty_deck();
    let slides = imported(
        import(
            &Readers::default(),
            dir.path(),
            "talk.PPTX",
            deck,
            Owner::None,
        )
        .unwrap(),
    );
    assert_eq!(
        (slides.kind.as_str(), slides.title.as_str()),
        ("slides", "talk")
    );
}

#[test]
fn a_file_imported_in_a_chat_belongs_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = imported(
        import(
            &Readers::default(),
            dir.path(),
            "plan.docx",
            docx(),
            Owner::Chat("chat-1"),
        )
        .unwrap(),
    );
    let canvas = crate::chat::canvas::load(dir.path(), &file.id).unwrap();
    assert_eq!(canvas.conversation_id, "chat-1");
}

/// A project "trip", as the projects file holds it.
fn with_project(dir: &std::path::Path) {
    let trip: crate::chat::store::Project = serde_json::from_value(
        serde_json::json!({"id": "trip", "name": "Lisbon trip", "libraryId": null}),
    )
    .unwrap();
    crate::chat::store::save_projects(dir, &[trip]).unwrap();
}

#[test]
fn a_file_imported_in_a_project_belongs_to_it() {
    // The Library scoped to a project (R4.8): the gallery lists the artifact under that project.
    let dir = tempfile::tempdir().unwrap();
    with_project(dir.path());
    let file = imported(
        import(
            &Readers::default(),
            dir.path(),
            "plan.docx",
            docx(),
            Owner::Project("trip"),
        )
        .unwrap(),
    );
    let item = crate::chat::gallery::list(dir.path())
        .into_iter()
        .find(|i| i.id == file.id)
        .unwrap();
    assert_eq!(item.project_id.as_deref(), Some("trip"));
    assert_eq!(item.chat_id, None);
    // A chat, when one is named too, wins: the artifact rides in that chat.
    assert_eq!(
        Owner::of(Some("chat-1"), Some("trip")),
        Owner::Chat("chat-1")
    );
    assert_eq!(Owner::of(None, Some("trip")), Owner::Project("trip"));
    assert_eq!(Owner::of(None, None), Owner::None);
}

#[test]
fn a_template_made_in_a_project_belongs_to_it_and_an_unknown_project_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    with_project(dir.path());
    let canvas = crate::chat::canvas::create_from_template(
        dir.path(),
        Owner::Project("trip"),
        cortex_artifacts::ArtifactType::Document,
        "Brief",
        "# Brief\n",
    )
    .unwrap();
    let item = crate::chat::gallery::list(dir.path())
        .into_iter()
        .find(|i| i.id == canvas.id)
        .unwrap();
    assert_eq!(item.project_id.as_deref(), Some("trip"));
    assert!(crate::chat::canvas::create_from_template(
        dir.path(),
        Owner::Project("gone"),
        cortex_artifacts::ArtifactType::Document,
        "Brief",
        "# Brief\n"
    )
    .is_err());
    assert!(
        crate::chat::gallery::list(dir.path()).len() == 1,
        "a refused template made something"
    );
}

#[test]
fn refused_files_make_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert_eq!(
        refusal(import(&Readers::default(), d, "macros.docm", docx(), Owner::None).unwrap()),
        ImportRefusal::Unsupported
    );
    assert_eq!(
        refusal(
            import(
                &Readers::default(),
                d,
                "notes.txt",
                b"hi".to_vec(),
                Owner::None
            )
            .unwrap()
        ),
        ImportRefusal::Unsupported
    );
    let bomb = zip_of(&[("word/document.xml", &vec![b' '; 20 * 1024 * 1024])]);
    assert_eq!(
        refusal(import(&Readers::default(), d, "bomb.docx", bomb, Owner::None).unwrap()),
        ImportRefusal::Unsafe
    );
    let entity = zip_of(&[
        (
            "_rels/.rels",
            br#"<Relationships><Relationship Id="r" Type="x/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "word/document.xml",
            br#"<?xml version="1.0"?><!DOCTYPE w [<!ENTITY x SYSTEM "file:///etc/passwd">]><w:document xmlns:w="w"><w:body><w:p><w:r><w:t>&x;</w:t></w:r></w:p></w:body></w:document>"#,
        ),
    ]);
    assert_eq!(
        refusal(import(&Readers::default(), d, "xxe.docx", entity, Owner::None).unwrap()),
        ImportRefusal::Unsafe
    );
    assert_eq!(
        refusal(
            import(
                &Readers::default(),
                d,
                "huge.xlsx",
                vec![0; 51 * 1024 * 1024],
                Owner::None
            )
            .unwrap()
        ),
        ImportRefusal::TooLarge
    );
    assert!(
        crate::chat::gallery::list(d).is_empty(),
        "nothing was created"
    );
}

#[test]
fn macros_are_reported_never_run() {
    let bytes = docx::tests::docx_of(
        "<w:p><w:r><w:t>x</w:t></w:r></w:p>",
        "",
        &[("word/vbaProject.bin", b"Attribute VB_Name")],
    );
    let (_, c) = convert(&Readers::default(), "m.docx", &bytes).unwrap();
    assert_eq!(
        c.left.list(),
        [LeftOut {
            what: LeftKind::Macros,
            count: 1
        }]
    );
}

#[test]
fn titles_fall_back_to_the_file_name() {
    assert_eq!(
        stem("C:\\Users\\ana\\Relatório final.docx"),
        "Relatório final"
    );
    assert_eq!(stem("dir/.docx"), "Imported file");
}

#[test]
fn a_workbook_that_ends_its_reader_makes_nothing() {
    // A whole package, whose list of sheets names a part that is not XML.
    let rels = br#"<Relationships><Relationship Id="r1" Type="x/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    let bytes = zip_of(&[("_rels/.rels", rels), ("xl/workbook.xml", b"<workbook")]);
    let dir = tempfile::tempdir().unwrap();
    let refused = import(
        &Readers::default(),
        dir.path(),
        "a.xlsx",
        bytes,
        Owner::None,
    )
    .unwrap();
    assert_eq!(refusal(refused), ImportRefusal::Unreadable);
    assert!(crate::chat::gallery::list(dir.path()).is_empty());
}

#[test]
fn a_workbook_whose_texts_are_marked_as_a_link_is_held_to_the_limits() {
    let rel = |id: &str, kind: &str, target: &str| {
        format!(
            r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#
        )
    };
    let root = rel("r1", "officeDocument", "xl/workbook.xml");
    let parts = rel("r1", "worksheet", "worksheets/sheet1.xml")
        + &rel("r2", "sharedStrings", "sharedStrings.xml");
    let rels = |all: String| format!("<Relationships>{all}</Relationships>");
    let texts = format!("<sst><si><t>{}</t></si></sst>", "a".repeat(2 << 20));
    let mut bytes = crate::support::archive::zip_of(&[
        ("_rels/.rels", rels(root).as_bytes()),
        ("xl/workbook.xml", br#"<workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="A" sheetId="1" r:id="r1"/></sheets></workbook>"#),
        ("xl/_rels/workbook.xml.rels", rels(parts).as_bytes()),
        ("xl/worksheets/sheet1.xml", br#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c></row></sheetData></worksheet>"#),
        ("xl/sharedStrings.xml", texts.as_bytes()),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let import = |bytes: &[u8]| {
        let readers = Readers::default();
        refusal(import(&readers, dir.path(), "a.xlsx", bytes.to_vec(), Owner::None).unwrap())
    };
    assert_eq!(import(&bytes), ImportRefusal::Unsafe);
    // The last entry of the central directory.
    let central = bytes.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
    bytes[central + 38..central + 42].copy_from_slice(&(0o120_777u32 << 16).to_le_bytes());
    assert_eq!(import(&bytes), ImportRefusal::Unsafe);
}
