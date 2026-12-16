//! Tests of the PowerPoint import, on decks written by the tests.

use super::*;
use crate::chat::toolkit::office_import::package::LIMITS;
use crate::chat::toolkit::office_import::zip_of;

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR tiny";

fn rels(items: &[(&str, &str, &str)]) -> String {
    let body: String = items
        .iter()
        .map(|(id, kind, target)| {
            format!(r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#)
        })
        .collect();
    format!(
        r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}

fn sp(ph: Option<&str>, paragraphs: &str) -> String {
    let ph = ph.map_or(String::new(), |t| {
        format!(r#"<p:nvPr><p:ph type="{t}"/></p:nvPr>"#)
    });
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="S"/><p:cNvSpPr/>{ph}</p:nvSpPr><p:txBody><a:bodyPr/>{paragraphs}</p:txBody></p:sp>"#
    )
}

fn para(text: &str) -> String {
    format!("<a:p><a:r><a:t>{text}</a:t></a:r></a:p>")
}

fn slide(shapes: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr/><p:grpSpPr/>{shapes}</p:spTree></p:cSld></p:sld>"#
    )
}

/// A three-slide deck whose slide parts are not in the order the presentation lists them.
fn deck() -> Vec<u8> {
    let cover = slide(
        &[
            sp(Some("ctrTitle"), &para("Quarterly review")),
            sp(Some("subTitle"), &para("Shop team")),
        ]
        .concat(),
    );
    let bullets = slide(&[
        sp(Some("title"), &para("Plan")),
        sp(
            Some("body"),
            r#"<a:p><a:r><a:rPr b="1"/><a:t>Open</a:t></a:r><a:r><a:t xml:space="preserve"> the new shop</a:t></a:r></a:p>
<a:p><a:pPr lvl="1"/><a:r><a:t>In May</a:t></a:r></a:p>
<a:p><a:r><a:rPr><a:hlinkClick r:id="rId9"/></a:rPr><a:t>Read more</a:t></a:r></a:p>"#,
        ),
        sp(None, &para("A note box")),
        r#"<p:pic><p:nvPicPr><p:cNvPr id="4" name="Pic" descr="Shop front"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId2"/></p:blipFill></p:pic>"#.to_string(),
    ]
    .concat());
    let table = slide(&[
        sp(Some("title"), &para("Numbers")),
        r#"<p:graphicFrame><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tr><a:tc><a:txBody>"#.to_string()
            + &para("Item")
            + "</a:txBody></a:tc><a:tc><a:txBody>"
            + &para("Cost")
            + "</a:txBody></a:tc></a:tr><a:tr><a:tc><a:txBody>"
            + &para("Rent | May")
            + "</a:txBody></a:tc><a:tc><a:txBody>"
            + &para("1200")
            + "</a:txBody></a:tc></a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>",
        r#"<p:graphicFrame><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart xmlns:c="c" r:id="rId4"/></a:graphicData></a:graphic></p:graphicFrame>"#.to_string(),
    ]
    .concat());
    let notes = format!(
        r#"<?xml version="1.0"?><p:notes {NS}><p:cSld><p:spTree>{}{}</p:spTree></p:cSld></p:notes>"#,
        sp(Some("sldImg"), ""),
        sp(Some("body"), &para("Say the total --> twice")),
    );
    let presentation = format!(
        r#"<?xml version="1.0"?><p:presentation {NS}><p:sldIdLst><p:sldId id="256" r:id="rId12"/><p:sldId id="257" r:id="rId10"/><p:sldId id="258" r:id="rId11"/></p:sldIdLst></p:presentation>"#
    );
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", b"<Types/>".to_vec()),
        (
            "_rels/.rels",
            rels(&[("rId1", "officeDocument", "ppt/presentation.xml")]).into_bytes(),
        ),
        ("ppt/presentation.xml", presentation.into_bytes()),
        (
            "ppt/_rels/presentation.xml.rels",
            rels(&[
                ("rId10", "slide", "slides/slide1.xml"),
                ("rId11", "slide", "slides/slide3.xml"),
                ("rId12", "slide", "slides/slide2.xml"),
            ])
            .into_bytes(),
        ),
        ("ppt/slides/slide2.xml", cover.into_bytes()),
        ("ppt/slides/slide1.xml", bullets.into_bytes()),
        ("ppt/slides/slide3.xml", table.into_bytes()),
        (
            "ppt/slides/_rels/slide1.xml.rels",
            rels(&[("rId2", "image", "../media/image1.png")]).into_bytes(),
        ),
        (
            "ppt/slides/_rels/slide3.xml.rels",
            rels(&[("rId3", "notesSlide", "../notesSlides/notesSlide1.xml")]).into_bytes(),
        ),
        ("ppt/notesSlides/notesSlide1.xml", notes.into_bytes()),
        ("ppt/media/image1.png", PNG.to_vec()),
    ];
    let borrowed: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    zip_of(&borrowed)
}

#[test]
fn a_deck_becomes_marp_slides_in_the_presentations_order() {
    let bytes = deck();
    let c = convert(&Package::open(&bytes, &LIMITS).unwrap()).unwrap();
    let md = c.content;
    assert!(
        md.starts_with(
            "---\nmarp: true\n---\n\n# Quarterly review\n\nShop team\n\n---\n\n## Plan\n\n"
        ),
        "{md}"
    );
    assert!(md.contains("- **Open** the new shop\n  - In May\n- Read more\n\nA note box\n\n![Shop front](data:image/png;base64,"), "{md}");
    assert!(md.contains("---\n\n## Numbers\n\n| Item | Cost |\n| --- | --- |\n| Rent \\| May | 1200 |\n\n<!--\nSay the total - -> twice\n-->\n"), "{md}");
    assert_eq!(c.title.as_deref(), Some("Quarterly review"));
    // The link's relationship is missing: its text stays.
    assert!(!md.contains("[Read more]"), "{md}");
    let left: Vec<(LeftKind, u32)> = c.left.list().iter().map(|l| (l.what, l.count)).collect();
    assert_eq!(left, [(LeftKind::Objects, 1)]);
    // The panel splits it into three slides.
    assert_eq!(
        md.matches("\n---\n").count(),
        3,
        "front matter end and two breaks"
    );
}

/// A deck with no slides.
pub(in crate::chat::toolkit::office_import) fn empty_deck() -> Vec<u8> {
    let presentation = format!(r#"<p:presentation {NS}/>"#);
    let root = rels(&[("rId1", "officeDocument", "ppt/presentation.xml")]);
    zip_of(&[
        ("_rels/.rels", root.as_bytes()),
        ("ppt/presentation.xml", presentation.as_bytes()),
    ])
}

#[test]
fn an_empty_deck_is_one_empty_slide() {
    let bytes = empty_deck();
    let c = convert(&Package::open(&bytes, &LIMITS).unwrap()).unwrap();
    assert_eq!(c.content, "---\nmarp: true\n---\n\n\n");
}
