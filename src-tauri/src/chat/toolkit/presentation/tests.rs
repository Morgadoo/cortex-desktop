use super::*;
use crate::chat::canvas;

const DECK: &str = "---\nmarp: true\npaginate: true\n---\n\n# Plano trimestral\n\n- Objetivos\n- Equipa\n\n---\n\n# Números\n\n| Mês | Vendas |\n|---|---|\n| Jan | 10 |\n\n---\n\n# Riscos\n\n<!-- Nota do orador: falar devagar. -->\n\n---\n\n# Próximos passos\n";

fn titles(slides: &[Slide]) -> Vec<&str> {
    slides
        .iter()
        .map(|s| s.markdown.lines().next().unwrap_or(""))
        .collect()
}

#[test]
fn a_deck_splits_at_top_level_breaks() {
    let slides = split(DECK);
    assert_eq!(
        titles(&slides),
        [
            "# Plano trimestral",
            "# Números",
            "# Riscos",
            "# Próximos passos"
        ]
    );
    // The front matter is not a slide's text, and comments are not either.
    assert!(!slides[0].markdown.contains("marp"));
    assert_eq!(slides[2].markdown, "# Riscos");
    assert!(slides.iter().all(|s| s.look.paginate));
}

#[test]
fn other_rules_split_too() {
    assert_eq!(split("# A\n\n***\n\n# B\n\n___\n\n# C").len(), 3);
}

#[test]
fn breaks_inside_blocks_and_setext_headings_do_not_split() {
    let code = "# A\n\n```\nx\n---\ny\n```\n\n- item\n\n  ---\n\nTitle\n---\n\nText";
    let slides = split(code);
    assert_eq!(slides.len(), 1, "{slides:?}");
    // No front matter and no break: one slide.
    assert_eq!(split("Just text.").len(), 1);
}

#[test]
fn an_empty_deck_is_one_empty_slide() {
    let slides = split("");
    assert_eq!(slides.len(), 1);
    assert_eq!(slides[0].markdown, "");
    assert_eq!(split("---\nmarp: true\n---\n").len(), 1);
}

#[test]
fn directives_colour_and_number_slides() {
    let deck = "---\nbackgroundColor: \"#123\"\ncolor: '#ffffff'\n---\n# One\n\n---\n\n<!-- _class: invert -->\n<!-- _backgroundColor: black -->\n# Two\n\n---\n\n<!-- paginate: true -->\n# Three\n\n---\n\n# Four";
    let slides = split(deck);
    assert_eq!(slides.len(), 4);
    let navy = [17.0 / 255.0, 34.0 / 255.0, 51.0 / 255.0];
    assert_eq!(slides[0].look.paper(), navy);
    assert_eq!(slides[0].look.ink(), [1.0; 3]);
    assert!(!slides[0].look.paginate);
    // A local directive (with `_`) is for its slide only.
    assert!(slides[1].look.invert);
    assert_eq!(slides[1].look.paper(), [0.0; 3]);
    assert!(!slides[2].look.invert);
    assert_eq!(slides[2].look.paper(), navy);
    // One without `_` holds from its slide on.
    assert!(slides[2].look.paginate && slides[3].look.paginate);
    assert_eq!(colour("#zzz"), None);
    assert_eq!(colour("rebeccapurple"), None);
}

#[test]
fn the_markdown_export_is_marked_as_marp() {
    assert_eq!(marp_markdown("# A"), "---\nmarp: true\n---\n\n# A");
    assert_eq!(
        marp_markdown("---\ntheme: gaia\n---\n# A"),
        "---\nmarp: true\ntheme: gaia\n---\n# A"
    );
    assert_eq!(marp_markdown(DECK), DECK);
}

fn create(dir: &Path, content: &str) -> canvas::Canvas {
    canvas::write_kind(
        dir,
        "c",
        None,
        Some("Plano"),
        content,
        "assistant",
        Some("slides"),
    )
    .unwrap()
}

#[test]
fn a_pdf_export_has_a_page_per_slide_and_is_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let deck = create(dir.path(), DECK);
    let target = out.path().join("plano.pdf");
    let done = export_to(dir.path(), &deck.id, PresentationFormat::Pdf, &target).unwrap();
    assert_eq!(done.replaced, 0);
    let bytes = std::fs::read(&target).unwrap();
    let pdf = lopdf::Document::load_mem(&bytes).unwrap();
    assert_eq!(pdf.get_pages().len(), 4);
    let third = pdf.extract_text(&[3]).unwrap();
    assert!(third.contains("Riscos"), "{third}");
    assert!(!third.contains("Nota do orador"));
    assert!(pdf.extract_text(&[2]).unwrap().contains("Vendas"));

    let store = ArtifactStore::local(dir.path());
    let envelope = store.load(&deck.id.parse().unwrap()).unwrap();
    let export = envelope.exports.clone().unwrap().remove(0);
    assert_eq!(export.format.as_str(), "pdf");
    assert_eq!(export.path.as_str(), "exports/slides.pdf");
    assert_eq!(export.media_type.as_str(), "application/pdf");
    assert_eq!(export.tool.as_deref(), Some("cortex lopdf"));
    assert_eq!(export.from_version, envelope.head);
    assert!(!envelope.is_out_of_date(&export));

    // Markdown beside it; exporting the PDF again keeps one entry per format.
    let md = out.path().join("plano.md");
    export_to(dir.path(), &deck.id, PresentationFormat::Markdown, &md).unwrap();
    assert_eq!(std::fs::read_to_string(&md).unwrap(), DECK);
    export_to(dir.path(), &deck.id, PresentationFormat::Pdf, &target).unwrap();
    let exports = store.load(&envelope.id).unwrap().exports.unwrap();
    assert_eq!(exports.len(), 2);
    assert!(exports
        .iter()
        .any(|e| e.path.as_str() == "exports/slides.md" && e.format.as_str() == "markdown"));

    // An edit leaves the records out of date.
    canvas::edit(
        dir.path(),
        "c",
        &deck.id,
        None,
        &[crate::chat::canvas_edits::Edit::Replace {
            find: "# Riscos".into(),
            with: "# Riscos e mitigação".into(),
        }],
    )
    .unwrap();
    let edited = store.load(&envelope.id).unwrap();
    for export in edited.exports.as_ref().unwrap() {
        assert!(edited.is_out_of_date(export));
    }
}

#[test]
fn only_presentations_export_here() {
    let dir = tempfile::tempdir().unwrap();
    let doc = canvas::write(dir.path(), "c", None, Some("D"), "# Doc", "assistant").unwrap();
    let target = dir.path().join("x.pdf");
    assert!(export_to(dir.path(), &doc.id, PresentationFormat::Pdf, &target).is_err());
    assert!(export_to(dir.path(), "nope", PresentationFormat::Markdown, &target).is_err());
    assert!(!target.exists());
    assert_eq!(
        title(dir.path(), &create(dir.path(), DECK).id).unwrap(),
        "Plano"
    );
}
