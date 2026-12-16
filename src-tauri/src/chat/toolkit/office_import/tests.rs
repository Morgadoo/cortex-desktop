//! Tests of importing a file as an artifact: each format makes its type, keeps the original and
//! can be edited; a file the import refuses makes nothing.

use super::*;
use crate::chat::artifacts::ArtifactStore;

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
    let file = imported(import(d, "plan.docx", bytes.clone(), None).unwrap());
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
    let sheet = imported(import(dir.path(), "Budget 2027.xlsx", xlsx, None).unwrap());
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
    let slides = imported(import(dir.path(), "talk.PPTX", deck, None).unwrap());
    assert_eq!(
        (slides.kind.as_str(), slides.title.as_str()),
        ("slides", "talk")
    );
}

#[test]
fn a_file_imported_in_a_chat_belongs_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = imported(import(dir.path(), "plan.docx", docx(), Some("chat-1")).unwrap());
    let canvas = crate::chat::canvas::load(dir.path(), &file.id).unwrap();
    assert_eq!(canvas.conversation_id, "chat-1");
}

#[test]
fn refused_files_make_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert_eq!(
        refusal(import(d, "macros.docm", docx(), None).unwrap()),
        ImportRefusal::Unsupported
    );
    assert_eq!(
        refusal(import(d, "notes.txt", b"hi".to_vec(), None).unwrap()),
        ImportRefusal::Unsupported
    );
    let bomb = zip_of(&[("word/document.xml", &vec![b' '; 20 * 1024 * 1024])]);
    assert_eq!(
        refusal(import(d, "bomb.docx", bomb, None).unwrap()),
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
        refusal(import(d, "xxe.docx", entity, None).unwrap()),
        ImportRefusal::Unsafe
    );
    assert_eq!(
        refusal(import(d, "huge.xlsx", vec![0; 51 * 1024 * 1024], None).unwrap()),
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
    let (_, c) = convert("m.docx", &bytes).unwrap();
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
