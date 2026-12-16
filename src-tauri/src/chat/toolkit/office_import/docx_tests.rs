//! Tests of the Word import: a round trip through the app's own Word export, and hand-written
//! packages for what the export never writes (images, comments, notes, tracked changes, macros).

use super::*;
use crate::chat::toolkit::office_import::package::LIMITS;
use crate::chat::toolkit::office_import::zip_of;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR tiny";

/// A Word package around `body` (the inside of `w:body`), with `rels` as the document's
/// relationships and `extra` parts.
pub(in crate::chat::toolkit::office_import) fn docx_of(
    body: &str,
    rels: &str,
    extra: &[(&str, &[u8])],
) -> Vec<u8> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>{body}</w:body></w:document>"#
    );
    let doc_rels = format!(
        r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
    );
    let root_rels = br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let mut files: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", b"<Types/>"),
        ("_rels/.rels", root_rels),
        ("word/document.xml", document.as_bytes()),
        ("word/_rels/document.xml.rels", doc_rels.as_bytes()),
    ];
    files.extend_from_slice(extra);
    zip_of(&files)
}

fn convert_bytes(bytes: &[u8]) -> Converted {
    convert(&Package::open(bytes, &LIMITS).unwrap()).unwrap()
}

#[test]
fn a_document_exported_to_word_imports_back_with_its_structure() {
    let markdown = "# Annual report\n\n\
        ## Sales\n\n\
        A paragraph with **bold**, *italic*, ~~gone~~ and [a link](https://example.com/a).\n\n\
        - First point\n  - Nested point\n- Second point\n\n\
        3. Third\n4. Fourth\n\n\
        | Item | Cost |\n| --- | --- |\n| Rent | 1200 |\n| Food | 350 |\n";
    let dir = tempfile::tempdir().unwrap();
    let doc =
        crate::chat::canvas::write(dir.path(), "c", None, Some("R"), markdown, "user").unwrap();
    let target = dir.path().join("r.docx");
    crate::chat::document_export::export_to(
        dir.path(),
        &doc.id,
        crate::chat::document_export::DocumentFormat::Docx,
        &target,
    )
    .unwrap();
    let c = convert_bytes(&std::fs::read(&target).unwrap());
    let md = c.content;
    for expected in [
        "# Annual report\n",
        "## Sales\n",
        "A paragraph with **bold**, *italic*, ~~gone~~ and [a link](https://example.com/a).",
        "- First point\n  - Nested point\n- Second point",
        "3. Third\n4. Fourth",
        "| Item | Cost |\n| --- | --- |\n| Rent | 1200 |\n| Food | 350 |",
    ] {
        assert!(md.contains(expected), "missing {expected:?} in:\n{md}");
    }
    assert!(c.left.list().is_empty(), "{:?}", c.left);
}

#[test]
fn headings_follow_style_names_not_ids_and_runs_merge() {
    let styles = br#"<w:styles xmlns:w="w">
 <w:style w:type="paragraph" w:styleId="Ttulo1"><w:name w:val="heading 1"/></w:style>
 <w:style w:type="paragraph" w:styleId="Meu"><w:name w:val="My heading"/><w:basedOn w:val="Ttulo2"/></w:style>
 <w:style w:type="paragraph" w:styleId="Ttulo2"><w:name w:val="heading 2"/></w:style>
 <w:style w:type="character" w:styleId="Forte"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style>
</w:styles>"#;
    let body = r#"
<w:p><w:pPr><w:pStyle w:val="Ttulo1"/></w:pPr><w:r><w:t>Relatório</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="Meu"/></w:pPr><w:r><w:t>Vendas</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Um </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Forte"/></w:rPr><w:t>texto</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve"> forte</w:t></w:r><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t xml:space="preserve"> e # 2*3.</w:t></w:r></w:p>
<w:p><w:r><w:t># not a heading</w:t></w:r></w:p>"#;
    let bytes = docx_of(body, "", &[("word/styles.xml", styles)]);
    assert_eq!(
        convert_bytes(&bytes).content,
        "# Relatório\n\n## Vendas\n\nUm **texto forte** e # 2\\*3.\n\n\\# not a heading\n"
    );
}

#[test]
fn images_notes_comments_and_changes_are_embedded_or_reported() {
    let rels = r#"<Relationship Id="rId5" Type="http://x/image" Target="media/image1.png"/>
<Relationship Id="rId6" Type="http://x/image" Target="https://example.com/a.png" TargetMode="External"/>
<Relationship Id="rId7" Type="http://x/image" Target="media/image2.emf"/>"#;
    let picture = |attr: &str, descr: &str| {
        format!(
            r#"<w:r><w:drawing><wp:inline><wp:docPr id="1" name="P" descr="{descr}"/><a:graphic><a:graphicData><pic:pic><pic:blipFill><a:blip {attr}/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        )
    };
    let body = format!(
        r#"<w:p>{}</w:p><w:p>{}</w:p><w:p>{}</w:p>
<w:p><w:r><w:t xml:space="preserve">Kept </w:t></w:r><w:ins w:id="1"><w:r><w:t>added</w:t></w:r></w:ins><w:del w:id="2"><w:r><w:delText>removed</w:delText></w:r></w:del></w:p>"#,
        picture(r#"r:embed="rId5""#, "A chart of sales"),
        picture(r#"r:link="rId6""#, "Remote"),
        picture(r#"r:embed="rId7""#, "Vector"),
    );
    let comments = br#"<w:comments xmlns:w="w"><w:comment w:id="0"><w:p/></w:comment><w:comment w:id="1"><w:p/></w:comment></w:comments>"#;
    let notes = br#"<w:footnotes xmlns:w="w"><w:footnote w:type="separator" w:id="-1"/><w:footnote w:type="continuationSeparator" w:id="0"/><w:footnote w:id="1"><w:p><w:r><w:t>A note</w:t></w:r></w:p></w:footnote></w:footnotes>"#;
    let header = br#"<w:hdr xmlns:w="w"><w:p><w:r><w:t>Company</w:t></w:r></w:p></w:hdr>"#;
    let bytes = docx_of(
        &body,
        rels,
        &[
            ("word/media/image1.png", PNG),
            ("word/media/image2.emf", b"EMF data"),
            ("word/comments.xml", comments),
            ("word/footnotes.xml", notes),
            ("word/header1.xml", header),
            ("word/vbaProject.bin", b"macros"),
        ],
    );
    let package = Package::open(&bytes, &LIMITS).unwrap();
    let c = convert(&package).unwrap();
    assert!(
        c.content
            .starts_with("![A chart of sales](data:image/png;base64,"),
        "{}",
        c.content
    );
    assert!(c.content.ends_with("Kept added\n"), "{}", c.content);
    assert!(!c.content.contains("removed") && !c.content.contains("example.com"));
    let left: Vec<(LeftKind, u32)> = c.left.list().iter().map(|l| (l.what, l.count)).collect();
    assert_eq!(
        left,
        [
            (LeftKind::Comments, 2),
            (LeftKind::Footnotes, 1),
            (LeftKind::HeadersFooters, 1),
            (LeftKind::TrackedChanges, 2),
            (LeftKind::LinkedImages, 1),
            (LeftKind::Images, 1),
        ]
    );
}

#[test]
fn numbering_definitions_give_bullets_numbers_and_starts() {
    let numbering = br#"<w:numbering xmlns:w="w">
 <w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl><w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum>
 <w:num w:numId="7"><w:abstractNumId w:val="0"/></w:num>
</w:numbering>"#;
    let item = |level: u8, text: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="7"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let body = [
        item(0, "Fruit"),
        item(1, "Apple"),
        item(1, "Pear"),
        item(0, "Bread"),
        "<w:p><w:r><w:t>After.</w:t></w:r></w:p>".to_string(),
    ]
    .concat();
    let bytes = docx_of(&body, "", &[("word/numbering.xml", numbering)]);
    assert_eq!(
        convert_bytes(&bytes).content,
        "- Fruit\n  1. Apple\n  2. Pear\n- Bread\n\nAfter.\n"
    );
}

#[test]
fn a_link_to_a_file_or_script_is_text() {
    let rels = r#"<Relationship Id="rId1" Type="http://x/hyperlink" Target="file:///etc/passwd" TargetMode="External"/>
<Relationship Id="rId2" Type="http://x/hyperlink" Target="mailto:ana@example.pt" TargetMode="External"/>"#;
    let body = r#"<w:p><w:hyperlink r:id="rId1"><w:r><w:t>local</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> and </w:t></w:r><w:hyperlink r:id="rId2"><w:r><w:t>mail</w:t></w:r></w:hyperlink></w:p>"#;
    assert_eq!(
        convert_bytes(&docx_of(body, rels, &[])).content,
        "local and [mail](mailto:ana@example.pt)\n"
    );
}
