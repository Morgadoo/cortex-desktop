//! Fixtures use separate private storage and vault roots.
use super::*;
#[test]
fn terms() {
    let s = "- Porto | Port, Old town: City\n- Portico: Door\n- Missing\n- : invalid";
    assert_eq!(
        glossary(s, "PORT and Old Town"),
        ["Porto | Port, Old town: City"]
    );
    assert!(glossary(s, "airport missing").is_empty());
}
#[test]
fn refresh_and_rules() -> io::Result<()> {
    let data = tempfile::tempdir()?;
    let root = tempfile::tempdir()?;
    let repo = tempfile::tempdir()?;
    let write = |p: &str, s: &str| fs::write(root.path().join(p), s);
    fs::create_dir(root.path().join("Regras"))?;
    for (i, s) in [
        "kind: required\non: Module\nproperty: name",
        "kind: allowed\non: Module\nproperty: status\nvalues: [ready]",
        "kind: exactly\non: Module\nrelation: owner\ncount: 1",
        "kind: at_most\non: Module\nrelation: owner\ncount: 1",
        "kind: target\non: Module\nrelation: owner\ntarget: Person",
        "kind: extension\nunder: src/\nextension: rs",
        "kind: forbidden_dependency\ndependency: bad",
        "kind: unknown",
    ]
    .iter()
    .enumerate()
    {
        write(
            &format!("Regras/{i}.md"),
            &format!("---\n{s}\n---\nCheck it."),
        )?;
    }
    write(
        "A.md",
        "---\ntype: Module\nowner: ['[[Ada]]', '[[Other]]']\nstatus: draft\n---\n[[Ada]]",
    )?;
    write("Ada.md", "---\ntype: Person\n---")?;
    write("Other.md", "---\ntype: Team\n---")?;
    fs::create_dir(repo.path().join("src"))?;
    fs::write(repo.path().join("src/a.ts"), "")?;
    fs::write(
        repo.path().join("Cargo.toml"),
        "[dependencies]\nx={package='bad',version='1'}",
    )?;
    let repos = [("repo".into(), repo.path().to_owned())];
    let mut vault = Vault::open(root.path(), data.path())?;
    let first = vault.check_rules(&repos)?;
    assert_eq!(first.len(), 8, "{first:?}");
    assert_eq!(first, vault.check_rules(&repos)?);
    assert!(first[2].explanation.contains("found 2"));
    assert!(first[4].explanation.ends_with("Other"));
    write(
        "A.md",
        "---\ntype: Module\nowner: '[[Ada]]'\nstatus: ready\nname: A\n---",
    )?;
    vault.refresh()?;
    assert_eq!(vault.check_rules(&repos)?.len(), 3);
    fs::create_dir(root.path().join("nested"))?;
    write("nested/Ada.md", "duplicate")?;
    fs::remove_file(root.path().join("Ada.md"))?;
    vault.refresh()?;
    assert_eq!(vault.check_rules(&repos)?.len(), 4);
    fs::create_dir(root.path().join("duplicate"))?;
    write("duplicate/Ada.md", "---\ntype: Person\n---")?;
    vault.refresh()?;
    assert!(vault.check_rules(&repos)?[0]
        .explanation
        .contains("unresolved"));
    let other = Vault::open(repo.path(), data.path())?;
    assert!(other.check_rules(&[])?.is_empty());
    assert_ne!(vault.cache, other.cache);
    assert!(!valid_rule(
        "---\nkind: extension\nunder: ../\nextension: rs\n---\nEscape"
    ));
    Ok(())
}
