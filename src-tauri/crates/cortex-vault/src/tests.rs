//! Synthetic Obsidian folder; all file operations stay under the fixture.
use super::*;
use tempfile::TempDir;

#[test]
#[ignore = "manual 5,000-note performance fixture"]
fn perf_vault_index() {
    use std::time::Instant;
    let root = TempDir::new().unwrap();
    for i in 0..5000 {
        fs::write(
            root.path().join(format!("note{i}.md")),
            format!("# Note {i}\nSee [[note0]] and [[note42]] #audit\n"),
        )
        .unwrap();
    }
    let file = root.path().join("note1.md");
    let dirty = BTreeSet::from([file.canonicalize().unwrap()]);
    for _ in 0..5 {
        let data = TempDir::new().unwrap();
        fs::write(&file, "# Before").unwrap();
        let start = Instant::now();
        let mut vault = Vault::open(root.path(), data.path()).unwrap();
        let open = start.elapsed();
        assert_eq!(vault.files().len(), 5000);
        fs::write(&file, "# Edited").unwrap();
        let start = Instant::now();
        let changes = vault.reconcile(Some(&dirty)).unwrap();
        let edit = start.elapsed();
        assert_eq!(changes, ["note1.md"]);
        let start = Instant::now();
        vault.persist().unwrap();
        println!("open={open:?} edit={edit:?} persist={:?}", start.elapsed());
        assert!(fs::read(&vault.cache).unwrap() == serde_json::to_vec(vault.files()).unwrap());
    }
}

#[test]
fn explicit_attachment_and_unique_suffix_round_trip() {
    let (_temp, root, mut v) = fixture();
    fs::write(root.join("folder/Image.png.md"), "[[Image.png]]").unwrap();
    fs::write(root.join("other/Two Words.md"), "[[b/Two Words]]").unwrap();
    v.refresh().unwrap();
    assert_eq!(v.shortest("folder/Image.png.md"), Some("Image.png.md"));
    assert_eq!(v.shortest("a/b/Two Words.md"), Some("b/Two Words"));
    assert_eq!(v.backlinks("folder/Image.png").count(), 2);
    assert_eq!(v.backlinks("a/b/Two Words.md").count(), 2);
}

#[test]
fn patch_keeps_unknown_yaml_bom_eol_and_last_byte() {
    let (_temp, root, mut v) = fixture();
    let name = "folder/Note.md";
    let base = v.read(name).unwrap();
    let i = base.text.find("true").unwrap();
    assert!(matches!(
        v.patch(name, &base, i..i + 4, "true").unwrap(),
        Save::Unchanged
    ));
    assert!(matches!(
        v.patch(name, &base, i..i + 4, "false").unwrap(),
        Save::Saved(_)
    ));
    assert_eq!(
        fs::read_to_string(root.join(name)).unwrap(),
        NOTE.replace("true", "false")
    );
    assert_eq!(fs::read_dir(root.join("folder")).unwrap().count(), 3);
    assert!(v.patch(name, &base, 1..2, "x").is_err());
    let home = v.read("Home.md").unwrap();
    v.patch("Home.md", &home, 0..0, "start").unwrap();
    assert_eq!(
        v.read("Home.md").unwrap().text,
        format!("start{}", home.text)
    );
}

#[test]
fn conflicts_keep_both_versions_even_if_range_is_now_invalid() {
    let (_temp, root, mut v) = fixture();
    let name = "folder/Note.md";
    let base = v.read(name).unwrap();
    let i = NOTE.find("Body").unwrap();
    fs::write(root.join(name), "theirs").unwrap();
    let Save::Conflict { mine, disk } = v.patch(name, &base, i..i + 4, "mine").unwrap() else {
        panic!()
    };
    assert_eq!(mine.text, NOTE.replace("Body", "mine"));
    assert_eq!(disk.unwrap(), v.read(name).unwrap());
    assert_eq!(v.read(name).unwrap().text, "theirs");
    fs::remove_file(root.join(name)).unwrap();
    assert!(matches!(
        v.patch(name, &base, 0..0, "mine").unwrap(),
        Save::Conflict { disk: None, .. }
    ));
    assert_eq!(fs::read_dir(root.join("folder")).unwrap().count(), 2);
}

#[test]
fn deny_hidden_and_escaping_paths() {
    let (_temp, root, mut v) = fixture();
    let base = v.read("Home.md").unwrap();
    for path in [
        ".obsidian/private.md",
        "../Home.md",
        "/Home.md",
        "folder/../Home.md",
        "folder\\Mine.md",
    ] {
        assert!(v.patch(path, &base, 0..0, "x").is_err());
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join(".obsidian"), root.join("link")).unwrap();
        assert!(v.read("link/private.md").is_err());
    }
    assert_eq!(
        fs::read(root.join(".obsidian/private.md")).unwrap().len(),
        0
    );
}

#[test]
fn watch_external_edits_and_ignore_own_save() {
    use std::time::{Duration, Instant};
    let (_temp, root, mut v) = fixture();
    let changes = v.watch().unwrap();
    let start = Instant::now();
    fs::write(root.join("Home.md"), "[[Note]]").unwrap();
    assert_eq!(
        changes.wait(&mut v, Duration::from_secs(2)).unwrap(),
        ["Home.md"]
    );
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(v.backlinks("folder/Note.md").count(), 1);
    let base = v.read("Home.md").unwrap();
    v.patch("Home.md", &base, 0..8, "[[Missing]]").unwrap();
    assert!(changes
        .wait(&mut v, Duration::from_millis(300))
        .unwrap()
        .is_empty());
    assert_eq!(v.backlinks("folder/Note.md").count(), 0);
}

const NOTE:&str="\u{feff}---\r\nunknown: {x: 2} # preserve\r\ntags: [Art/Ink, blue]\r\naliases:\r\n  - Canvas\r\nflag: true\r\n---\r\n# First\r\n> [!custom]- Title\r\n> #Green/Tea #123 `#ignored`\r\n\r\nBody ^b-1\r\n";

fn fixture() -> (TempDir, PathBuf, Vault) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("notes");
    for dir in [".obsidian", ".trash", "folder", "other", "a/b"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    for (name,data) in [
        (".obsidian/app.json",r#"{"attachmentFolderPath":"img","newFileLocation":"folder","newLinkFormat":"relative","useMarkdownLinks":true}"#),
        (".obsidian/types.json",r#"{"types":{"flag":"checkbox"}}"#),
        (".obsidian/daily-notes.json",r#"{"folder":"daily"}"#),
        (".obsidian/templates.json",r#"{"folder":"tpl"}"#),
        (".trash/deleted.md",""),(".obsidian/private.md",""),
        ("folder/Note.md",NOTE),("folder/Image.png","image"),("folder/Mine.md",""),("other/Mine.md",""),("a/b/Two Words.md",""),
        ("Home.md","[[Note]] [[note#First#Second]] [[Note#^b-1]] [[Note.md|alias]] ![[Note]] ![[Image.png|300]] [[#Here]] [[Canvas]] [words](a/b/Two%20Words.md#title) [[Mine]] [[missing]] [[Image]] [[folder/Mine]] `[[ignored]]` [web](https://example.invalid)")
    ]{fs::write(root.join(name),data).unwrap();}
    let before = fs::metadata(root.join("folder/Note.md"))
        .unwrap()
        .modified()
        .unwrap();
    let vault = Vault::open(&root, temp.path()).unwrap();
    assert_eq!(
        before,
        fs::metadata(root.join("folder/Note.md"))
            .unwrap()
            .modified()
            .unwrap()
    );
    (temp, root, vault)
}

#[test]
fn metadata_and_source_ranges() {
    let n = parse(NOTE);
    assert_eq!(
        n.properties.keys().collect::<Vec<_>>(),
        ["unknown", "tags", "aliases", "flag"]
    );
    assert_eq!(n.properties["unknown"]["x"], 2);
    assert!(NOTE[n.frontmatter.unwrap()].contains("# preserve\r\n"));
    assert_eq!(
        n.tags.into_iter().collect::<Vec<_>>(),
        ["art/ink", "blue", "green/tea"]
    );
    assert_eq!(n.headings[0].text, "First");
    assert_eq!(n.callouts[0].text, "custom");
    assert_eq!(&NOTE[n.blocks[0].range.clone()], "^b-1");
}

#[test]
fn links_and_settings() {
    let (_temp, root, v) = fixture();
    assert_eq!(v.settings.app["newLinkFormat"], "relative");
    assert_eq!(v.settings.types["types"]["flag"], "checkbox");
    assert_eq!(v.settings.templates["folder"], "tpl");
    assert_eq!(v.settings.daily_notes["folder"], "daily");
    assert_eq!(v.files().len(), 6);
    let links = &v.files()["Home.md"].note.as_ref().unwrap().links;
    assert_eq!(links.len(), 13, "{links:?}");
    assert_eq!(links[1].fragment.as_deref(), Some("First#Second"));
    assert_eq!(links[2].fragment.as_deref(), Some("^b-1"));
    assert_eq!(links[3].alias.as_deref(), Some("alias"));
    assert!(links[4].embed && links[5].embed);
    assert_eq!(v.backlinks("folder/Note.md").count(), 6);
    assert_eq!(v.backlinks("Home.md").count(), 1);
    assert_eq!(v.backlinks("folder/Image.png").count(), 1);
    assert_eq!(v.backlinks("a/b/Two Words.md").count(), 1);
    assert_eq!(v.shortest("folder/Mine.md"), Some("folder/Mine"));
    assert_eq!(v.shortest("folder/Note.md"), Some("Note"));
    assert!(matches!(
        v.resolve("Home.md", &links[9]),
        Resolution::Ambiguous(_)
    ));
    assert_eq!(v.unresolved().count(), 3);
    assert_eq!(
        fs::read_to_string(root.join("folder/Note.md")).unwrap(),
        NOTE
    );
}

#[test]
fn persistent_index_reconciles_deletion_and_relative_links() {
    let (temp, root, v) = fixture();
    assert!(v.cache.exists() && !v.cache.starts_with(&root));
    assert!(Vault::open(&root, &root.join("other")).is_err());
    let mut v = Vault::open(&root, temp.path()).unwrap();
    assert!(v.refresh().unwrap().is_empty());
    fs::remove_file(root.join("other/Mine.md")).unwrap();
    assert_eq!(v.refresh().unwrap(), ["other/Mine.md"]);
    assert_eq!(v.backlinks("folder/Mine.md").count(), 2);
    let n = parse("[x](../folder/Note.md) ![pic](../folder/Image.png)");
    assert_eq!(
        v.resolve("other/A.md", &n.links[0]),
        Resolution::Found("folder/Note.md")
    );
    assert!(n.links[1].embed);
}

#[test]
fn daily_is_exclusive_and_mentions_use_markdown_lines() {
    let root = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let original = "é\r\n[[Topic|alias]]\r\n`Topic`\r\nTopicExtra\r\nOther!\r\n";
    fs::write(root.path().join("A.md"), original).unwrap();
    let mut vault = Vault::open(root.path(), data.path()).unwrap();
    let name = "Daily/2026/Topic.md";
    let template = "---\naliases: [Other]\n---\n";
    assert!(vault.daily("bad/../x.md", "").is_err());
    assert!(!root.path().join("bad").exists());
    assert_eq!(vault.daily(name, template).unwrap().text, template);
    assert_eq!(vault.daily(name, "overwrite").unwrap().text, template);
    assert_eq!(
        vault.mentions(name).unwrap(),
        [("A.md".into(), 2, true), ("A.md".into(), 5, false)]
    );
    assert_eq!(
        fs::read(root.path().join("A.md")).unwrap(),
        original.as_bytes()
    );
}
