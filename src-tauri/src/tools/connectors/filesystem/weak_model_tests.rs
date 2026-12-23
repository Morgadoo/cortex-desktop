//! The file tools as a weaker model meets them (change `dogfood-fixes-1`): an ambiguous edit is
//! refused and changes nothing, a miss shows the closest lines, a done edit shows its lines,
//! reads go by numbered lines, and a search looks in contents first and never answers a bare 0.

use super::*;
use serde_json::json;
use tempfile::tempdir;

fn core_with(files: &[(&str, &str)]) -> (tempfile::TempDir, FilesystemCore) {
    let root = tempdir().unwrap();
    for (name, text) in files {
        let path = root.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let core = FilesystemCore::new(vec![root.path().into()], vec![], true);
    (root, core)
}

const CODE: &str = "fn a() {\n    one();\n}\n\nfn b() {\n    one();\n}\n";

#[tokio::test]
async fn an_ambiguous_edit_is_refused_and_changes_nothing() {
    let (root, core) = core_with(&[("lib.rs", CODE)]);
    let reach = core.global();
    let edit = |input| core.fs_edit(input, &reach);
    let got =
        edit(json!({ "path": "lib.rs", "old_string": "one();", "new_string": "two();" })).await;
    let Err(ToolError::InvalidInput(told)) = got else {
        panic!("{got:?}")
    };
    assert!(told.contains("lines 2, 6"), "{told}");
    assert_eq!(
        std::fs::read_to_string(root.path().join("lib.rs")).unwrap(),
        CODE
    );
    // Asked for every one, it changes both.
    let done = edit(json!({ "path": "lib.rs", "old_string": "one();", "new_string": "two();", "replace_all": true }))
        .await
        .unwrap();
    assert_eq!(done["replacements"], 2);
    assert!(!std::fs::read_to_string(root.path().join("lib.rs"))
        .unwrap()
        .contains("one"));
}

#[tokio::test]
async fn a_done_edit_shows_its_lines_and_a_miss_the_closest() {
    let (_root, core) = core_with(&[("lib.rs", CODE)]);
    let done = core
        .fs_edit(
            json!({ "path": "lib.rs", "old_string": "fn b() {\n    one();", "new_string": "fn b() {\n    three();" }),
            &core.global(),
        )
        .await
        .unwrap();
    let snippet = done["snippet"].as_str().unwrap();
    assert!(snippet.contains("     6\t    three();"), "{snippet}");
    let missed = core
        .fs_edit(
            json!({ "path": "lib.rs", "old_string": "fn a() {\n    one();\n} } }", "new_string": "x" }),
            &core.global(),
        )
        .await;
    let Err(ToolError::InvalidInput(told)) = missed else {
        panic!("{missed:?}")
    };
    assert!(told.contains("     1\tfn a() {"), "{told}");
    assert!(told.contains("     2\t    one();"), "{told}");
}

#[tokio::test]
async fn code_reads_page_wide_lines_without_skipping_any() {
    let wide = format!("{}\n{}\nlast", "x".repeat(6000), "y".repeat(6000));
    let (_root, core) = core_with(&[("wide.txt", &wide)]);
    let mut reach = core.global();
    reach.code = true;
    let first = core
        .fs_read(json!({"path":"wide.txt"}), &reach)
        .await
        .unwrap();
    assert_eq!(first["next_line"], 2);
    let rest = core
        .fs_read(
            json!({"path":"wide.txt", "start_line":first["next_line"]}),
            &reach,
        )
        .await
        .unwrap();
    assert_eq!(rest["start_line"], 2);
    assert_eq!(rest["end_line"], 3);
    assert!(rest.get("next_line").is_none());
}

#[tokio::test]
async fn reads_go_by_numbered_lines() {
    let long: String = (1..=2500).map(|i| format!("line {i}\n")).collect();
    let (_root, core) = core_with(&[("lib.rs", CODE), ("long.txt", &long)]);
    let reach = core.global();
    let read = |input| core.fs_read(input, &reach);
    // A whole short file comes back as it is.
    let whole = read(json!({ "path": "lib.rs" })).await.unwrap();
    assert_eq!(whole["content"]["content"], CODE);
    assert_eq!(whole["total_lines"], 8);
    // A window, by any of the names models use, numbered.
    for input in [
        json!({ "path": "lib.rs", "start_line": 5, "end_line": 6 }),
        json!({ "path": "lib.rs", "start": 5, "end": 6 }),
        json!({ "path": "lib.rs", "offset": 5, "limit": 2 }),
    ] {
        let got = read(input.clone()).await.unwrap();
        assert_eq!(
            got["content"]["content"], "     5\tfn b() {\n     6\t    one();",
            "{input}"
        );
        assert_eq!(got["next_line"], 7, "{input}");
    }
    // A file too long to send whole comes in a numbered window that says where to go on.
    let first = read(json!({ "path": "long.txt" })).await.unwrap();
    assert_eq!(first["end_line"], 2000);
    assert_eq!(first["next_line"], 2001);
    let rest = read(json!({ "path": "long.txt", "start_line": 2001 }))
        .await
        .unwrap();
    assert!(rest["content"]["content"]
        .as_str()
        .unwrap()
        .starts_with("  2001\tline 2001"));
    assert!(
        read(json!({ "path": "lib.rs", "start_line": 5, "end_line": 2 }))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_search_for_one_text_or_another_finds_either() {
    let (_root, core) = core_with(&[
        ("contas.py", "def dividir(total):\n    return total\n"),
        ("test_contas.py", "self.assertEqual(1, 1)\n"),
        ("pipe.sh", "ls | wc\n"),
    ]);
    let reach = core.global();
    let search = |input| core.fs_search(input, &reach);
    // Four of ten questions in a Code chat began so, and were told that nothing matched.
    let found = search(json!({ "query": "def dividir|assertEqual\\(" }))
        .await
        .unwrap();
    assert_eq!(found["count"], 2, "{found}");
    let names = search(json!({ "query": "Makefile|*.sh", "mode": "name" }))
        .await
        .unwrap();
    assert_eq!(names["results"][0]["name"], "pipe.sh", "{names}");
    // The text as it is written comes first.
    let pipe = search(json!({ "query": "ls | wc" })).await.unwrap();
    assert_eq!(pipe["count"], 1, "{pipe}");
    let none = search(json!({ "query": "pytest|tox.ini" })).await.unwrap();
    assert!(none["note"].as_str().unwrap().contains("Nothing matches"));
}

#[tokio::test]
async fn a_search_by_name_ignores_case_and_takes_brackets_as_written() {
    let (_root, core) = core_with(&[
        ("README.md", "# House\n"),
        ("Orçamento [final].csv", "a,b\n"),
        ("ÁGUA.txt", "12\n"),
    ]);
    let reach = core.global();
    for (query, name) in [
        ("readme", "README.md"),
        ("*.MD", "README.md"),
        ("orçamento [final]", "Orçamento [final].csv"),
        ("água", "ÁGUA.txt"),
    ] {
        let found = core
            .fs_search(json!({ "query": query, "mode": "name" }), &reach)
            .await
            .unwrap();
        assert_eq!(found["count"], 1, "{query}: {found}");
        assert_eq!(found["results"][0]["name"], name);
    }
}

#[tokio::test]
async fn a_search_looks_in_contents_and_never_answers_a_bare_zero() {
    let (_root, core) = core_with(&[
        ("src/agents.ts", "const x = this.runs;\n"),
        ("node_modules/dep/index.js", "this.runs\n"),
        ("src/runs-model.ts", "export {};\n"),
    ]);
    let reach = core.global();
    let search = |input| core.fs_search(input, &reach);
    let hits = search(json!({ "query": "this.runs" })).await.unwrap();
    assert_eq!(
        hits["count"], 1,
        "contents, and not in node_modules: {hits}"
    );
    assert_eq!(hits["results"][0]["line"], 1);
    // A name search with no hit says the text is in a file's contents.
    let names = search(json!({ "query": "this.runs", "mode": "name" }))
        .await
        .unwrap();
    assert_eq!(names["count"], 0);
    assert!(
        names["note"].as_str().unwrap().contains("mode: content"),
        "{names}"
    );
    // And the other way round.
    let content = search(json!({ "query": "runs-model" })).await.unwrap();
    assert!(
        content["note"].as_str().unwrap().contains("mode: name"),
        "{content}"
    );
}
