//! The tree hash is reproducible outside Cortex, independent of file order and Unicode
//! spelling, and identical files share one blob.

use std::collections::HashSet;

use super::*;

/// Computed with coreutils, not with this crate: `sha256sum` of each file, the canonical
/// tree JSON written by hand, then `printf '%s' "$tree" | sha256sum`.
const KNOWN_TREE_JSON: &str = concat!(
    r#"{"files":[{"hash":"sha256:cd1fafe3cc7f06f55ead3f0dce39300aca7a8911793e76fcdd327799c0709ac2","#,
    r#""path":"assets/logo.svg","size":7},"#,
    r#"{"hash":"sha256:289c7b251e21f65799a2a4ad6767b1b413e5b815f854744da5c14cca3c5debfd","#,
    r#""path":"source/document.md","size":7}]}"#
);
const KNOWN_TREE_HASH: &str =
    "sha256:4cf2f02ae78ea20e48f21c98438d1b712045e4414911782be6590d7687335b01";

const DOC: &[u8] = "# Olá\n".as_bytes();
const LOGO: &[u8] = b"<svg/>\n";

#[test]
fn the_tree_hash_matches_an_independent_computation() {
    let tree =
        Tree::from_files([("source/document.md", DOC), ("assets/logo.svg", LOGO)]).expect("tree");
    assert_eq!(
        String::from_utf8(tree.canonical_json()).expect("utf-8"),
        KNOWN_TREE_JSON
    );
    assert_eq!(tree.hash().as_str(), KNOWN_TREE_HASH);
}

#[test]
fn file_order_does_not_change_the_hash() {
    let a =
        Tree::from_files([("source/document.md", DOC), ("assets/logo.svg", LOGO)]).expect("tree");
    let b =
        Tree::from_files([("assets/logo.svg", LOGO), ("source/document.md", DOC)]).expect("tree");
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn nfd_and_nfc_spellings_of_a_path_give_the_same_hash() {
    let nfc = Tree::from_files([("source/cora\u{e7}\u{e3}o.md", DOC)]).expect("tree");
    let nfd = Tree::from_files([("source/corac\u{327}a\u{303}o.md", DOC)]).expect("tree");
    assert_eq!(nfc.hash(), nfd.hash());
}

#[test]
fn content_changes_change_the_hash() {
    let a = Tree::from_files([("source/document.md", DOC)]).expect("tree");
    let b = Tree::from_files([("source/document.md", b"# Ola\n".as_slice())]).expect("tree");
    let c = Tree::from_files([("source/doc.md", DOC)]).expect("tree");
    assert_ne!(a.hash(), b.hash());
    assert_ne!(a.hash(), c.hash());
}

#[test]
fn a_path_twice_or_outside_the_content_folders_is_refused() {
    assert!(Tree::from_files([("source/a.md", DOC), ("source/a.md", LOGO)]).is_err());
    assert!(Tree::from_files([("exports/a.docx", DOC)]).is_err());
    assert!(Tree::from_files([("source/../a.md", DOC)]).is_err());
}

#[test]
fn blob_keys_follow_the_oci_layout() {
    let key = BlobKey::of(&ContentHash::of(LOGO));
    assert_eq!(
        key.as_str(),
        "blobs/sha256/cd/cd1fafe3cc7f06f55ead3f0dce39300aca7a8911793e76fcdd327799c0709ac2"
    );
}

#[test]
fn identical_files_in_two_trees_share_a_blob_key() {
    let one = Tree::from_files([("source/a.md", DOC), ("assets/logo.svg", LOGO)]).expect("tree");
    let two = Tree::from_files([
        ("source/b.md", b"other".as_slice()),
        ("assets/emblem.svg", LOGO),
    ])
    .expect("tree");
    let shared: Vec<_> = one
        .blob_keys()
        .intersection(&two.blob_keys())
        .cloned()
        .collect();
    assert_eq!(shared, vec![BlobKey::of(&ContentHash::of(LOGO))]);
}

#[test]
fn a_tree_needs_its_files_and_itself() {
    let tree = Tree::from_files([("source/a.md", DOC), ("assets/same.svg", DOC)]).expect("tree");
    // Two files with the same bytes are one blob, plus the tree blob.
    assert_eq!(tree.blob_keys().len(), 2);
    assert!(tree.blob_keys().contains(&BlobKey::of(&tree.hash())));
}

#[test]
fn a_second_artifact_with_the_same_image_writes_no_blob_for_it() {
    let first = Tree::from_files([("source/a.md", DOC), ("assets/logo.svg", LOGO)]).expect("tree");
    let present: HashSet<BlobKey> = first.blobs_to_write(&HashSet::new()).into_iter().collect();
    assert_eq!(present.len(), 3);

    let second = Tree::from_files([
        ("source/b.md", b"another text".as_slice()),
        ("assets/logo.svg", LOGO),
    ])
    .expect("tree");
    let to_write = second.blobs_to_write(&present);
    let logo = BlobKey::of(&ContentHash::of(LOGO));
    assert!(!to_write.contains(&logo));
    assert_eq!(to_write.len(), 2, "the new text and the new tree");

    // Saving the first again writes nothing at all.
    assert!(first.blobs_to_write(&present).is_empty());
}
