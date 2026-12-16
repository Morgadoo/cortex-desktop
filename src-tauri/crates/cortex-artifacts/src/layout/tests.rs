//! Folder names: readable for Portuguese titles, safe on Windows, unique per id, and free of
//! the title in sealed stores.

use super::*;

fn id(s: &str) -> Uuid7 {
    s.parse().expect("uuid v7")
}

fn time(s: &str) -> Timestamp {
    Timestamp::try_from(s.to_string()).expect("time")
}

#[test]
fn the_design_example_folder() {
    let path = folder_path(
        StoreKind::Plain,
        "Conformidade com o Regulamento da IA: obrigações para 2027",
        &id("01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0"),
        &time("2026-12-16T10:02:11Z"),
    );
    assert_eq!(path, "2026/conformidade-com-o-regulamento-da-ia-7b4cc1d0");
}

#[test]
fn accents_and_cedillas_become_ascii_letters() {
    assert_eq!(title_slug("Ação de formação"), "acao-de-formacao");
    assert_eq!(title_slug("Orçamento é útil"), "orcamento-e-util");
    assert_eq!(title_slug("ÁGUA"), "agua");
}

#[test]
fn slugs_are_at_most_40_characters_without_a_trailing_hyphen() {
    let slug = title_slug("Relatório anual de atividades da associação de pais e encarregados");
    assert!(slug.len() <= 40, "{slug}");
    assert!(!slug.ends_with('-'), "{slug}");
    assert!(slug.is_ascii());
    assert_eq!(slug, "relatorio-anual-de-atividades-da");
    assert_eq!(
        title_slug(&"a".repeat(50)),
        "a".repeat(40),
        "one long word is cut"
    );
}

#[test]
fn an_empty_title_gives_the_id_suffix_alone() {
    let i = id("01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0");
    let t = time("2026-12-16T10:02:11Z");
    assert_eq!(folder_path(StoreKind::Plain, "", &i, &t), "2026/7b4cc1d0");
    assert_eq!(
        folder_path(StoreKind::Plain, "!!! ???", &i, &t),
        "2026/7b4cc1d0"
    );
}

#[test]
fn windows_reserved_names_are_avoided() {
    assert_eq!(title_slug("con"), "con-x");
    assert_eq!(title_slug("NUL"), "nul-x");
    assert_eq!(title_slug("COM1"), "com1-x");
    assert_eq!(title_slug("console"), "console");
    let path = folder_path(
        StoreKind::Plain,
        "con",
        &id("01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0"),
        &time("2026-12-16T10:02:11Z"),
    );
    assert_eq!(path, "2026/con-x-7b4cc1d0");
}

#[test]
fn ids_made_in_the_same_second_get_different_suffixes() {
    let t = Timestamp::now();
    let a = Uuid7::new();
    let b = Uuid7::new();
    // Ids from the same moment share their start (the timestamp), which is why the suffix is
    // taken from the end.
    assert_eq!(a.to_string()[..8], b.to_string()[..8]);
    assert_ne!(
        folder_path(StoreKind::Plain, "Notas", &a, &t),
        folder_path(StoreKind::Plain, "Notas", &b, &t)
    );
}

#[test]
fn sealed_stores_use_the_id_alone() {
    let i = id("01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0");
    let path = folder_path(
        StoreKind::Sealed,
        "Segredo",
        &i,
        &time("2026-12-16T10:02:11Z"),
    );
    assert_eq!(path, "2026/01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0");
}
