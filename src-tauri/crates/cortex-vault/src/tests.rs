//! Synthetic Obsidian folder; all file operations stay under the fixture.
use super::*;
use tempfile::TempDir;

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
        n.properties.as_object().unwrap().keys().collect::<Vec<_>>(),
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
