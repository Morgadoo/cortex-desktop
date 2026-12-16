//! Each checked value accepts what the examples hold and refuses the invalid forms of the
//! fixtures in `tests/fixtures/invalid/`.

use super::*;

#[test]
fn uuidv7_accepts_lower_case_v7_only() {
    let id: Uuid7 = "01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0".parse().expect("v7");
    assert_eq!(id.to_string(), "01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0");
    assert_eq!(id.last8(), "7b4cc1d0");
    for bad in [
        "3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3b",   // version 4
        "01A27E4D-64B8-73CC-A3FA-52B87B4CC1D0",   // upper case
        "01a27e4d64b873cca3fa52b87b4cc1d0",       // simple form
        "{01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0}", // braces
        "01a27e4d-64b8-73cc-c3fa-52b87b4cc1d0",   // wrong variant
        "",
    ] {
        assert!(bad.parse::<Uuid7>().is_err(), "{bad}");
    }
}

#[test]
fn new_ids_are_v7_and_distinct() {
    let a = Uuid7::new();
    let b = Uuid7::new();
    assert_ne!(a, b);
    assert!(a.to_string().parse::<Uuid7>().is_ok());
}

#[test]
fn hashes_are_full_lower_case_sha256() {
    let h = ContentHash::of(b"abc");
    assert_eq!(
        h.as_str(),
        "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(ContentHash::try_from(h.as_str().to_string()).is_ok());
    for bad in [
        "sha256:4be1",
        "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        "md5:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    ] {
        assert!(ContentHash::try_from(bad.to_string()).is_err(), "{bad}");
    }
}

#[test]
fn principals_accept_only_their_kinds() {
    assert!(AuthorId::try_from("agent:conformidade").is_ok());
    assert!(AuthorId::try_from("model:sonnet-5.5").is_ok());
    assert_eq!(
        AuthorId::try_from("user:local").map(|a| a.kind()),
        Ok(PrincipalKind::User)
    );
    assert!(
        AuthorId::try_from("group:regulacao").is_err(),
        "a group does not author"
    );
    assert!(OwnerId::try_from("group:juridico").is_ok());
    assert!(OwnerId::try_from("agent:x").is_err());
    assert!(GranteeId::try_from("group:regulacao").is_ok());
    assert!(GranteeId::try_from("model:x").is_err());
    assert!(ModelId::try_from("model:sonnet-5.5").is_ok());
    assert!(UserId::try_from("user:local").is_ok());
    for bad in ["user:", "user:two words", "local", "robot:x", ""] {
        assert!(AuthorId::try_from(bad).is_err(), "{bad}");
    }
    assert!(
        AuthorId::try_from(format!("user:{}", "a".repeat(252))).is_err(),
        "over 256"
    );
}

#[test]
fn paths_stay_inside_their_role_folder() {
    assert!(SourcePath::try_from("source/document.md").is_ok());
    assert!(ContentPath::try_from("assets/calendario-obrigacoes.svg").is_ok());
    assert!(ContentPath::try_from("source/app/index.html").is_ok());
    assert!(ExportPath::try_from("exports/conformidade-regulamento-ia.docx").is_ok());
    for bad in [
        "source/../../etc/passwd",
        "source\\doc.md",
        "source/./doc.md",
        "/source/doc.md",
        "source//doc.md",
        "source/",
        "assets/doc.md",
        "source/doc?.md",
        "source/a:b.md",
        "source/tab\there.md",
        "doc.md",
    ] {
        assert!(SourcePath::try_from(bad).is_err(), "{bad}");
    }
    assert!(ContentPath::try_from("exports/x.docx").is_err());
    assert!(ExportPath::try_from("source/x.md").is_err());
    assert!(
        SourcePath::try_from(format!("source/{}", "a".repeat(240))).is_err(),
        "over 240"
    );
}

#[test]
fn paths_are_stored_as_nfc() {
    let nfd = "source/cora\u{0063}\u{0327}a\u{0303}o.md";
    let p = SourcePath::try_from(nfd).expect("valid");
    assert_eq!(p.as_str(), "source/cora\u{00e7}\u{00e3}o.md");
}

#[test]
fn slugs_language_tags_and_media_types() {
    assert!(Slug::try_from("scheduled-task").is_ok());
    for bad in ["Report", "a--b", "-a", "a-", "", "um_dois"] {
        assert!(Slug::try_from(bad).is_err(), "{bad}");
    }
    assert!(Slug::try_from("a".repeat(65)).is_err());
    for good in ["pt-PT", "en", "zh-Hant-TW"] {
        assert!(LanguageTag::try_from(good).is_ok(), "{good}");
    }
    for bad in ["p", "pt_PT", "portugues", "pt-"] {
        assert!(LanguageTag::try_from(bad).is_err(), "{bad}");
    }
    for good in [
        "text/markdown",
        "image/svg+xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "text/plain; charset=utf-8",
    ] {
        assert!(MediaType::try_from(good).is_ok(), "{good}");
    }
    for bad in ["text", "Text/Markdown", "/x", "text/"] {
        assert!(MediaType::try_from(bad).is_err(), "{bad}");
    }
}

#[test]
fn local_ids_licenses_tags_and_extension_keys() {
    assert!(LocalId::try_from("run-88a1c4").is_ok());
    assert!(LocalId::try_from("p/loja").is_err());
    assert!(License::try_from("GPL-3.0-or-later OR MIT").is_ok());
    assert!(License::try_from("GPL;3").is_err());
    assert!(Tag::try_from("topic:legislacao-de-ia").is_ok());
    assert!(Tag::try_from("a,b").is_err());
    assert!(Tag::try_from(" a").is_err());
    assert!(ExtensionKey::try_from("hub:canonicalUrl").is_ok());
    assert!(ExtensionKey::try_from("org:costCenter").is_ok());
    for bad in [
        "costCenter",
        "Org:costCenter",
        ":x",
        "org:",
        "org:1x",
        "org:a b",
    ] {
        assert!(ExtensionKey::try_from(bad).is_err(), "{bad}");
    }
}

#[test]
fn timestamps_are_utc_with_z() {
    for good in ["2026-12-16T10:02:11Z", "2026-12-16T10:02:11.123456789Z"] {
        assert!(Timestamp::try_from(good.to_string()).is_ok(), "{good}");
    }
    for bad in [
        "2026-12-10T10:14:03+01:00",
        "2026-12-16t10:02:11z",
        "2026-12-16 10:02:11Z",
        "2026-13-16T10:02:11Z",
        "2026-12-16T10:02:11.Z",
        "2026-12-16",
    ] {
        assert!(Timestamp::try_from(bad.to_string()).is_err(), "{bad}");
    }
    let now = Timestamp::now();
    assert!(
        Timestamp::try_from(now.as_str().to_string()).is_ok(),
        "{now}"
    );
}

#[test]
fn capabilities_are_a_closed_set() {
    assert_eq!(
        Capability::try_from("storage".to_string()),
        Ok(Capability::Storage)
    );
    assert_eq!(
        Capability::try_from("connection:gmail".to_string()),
        Ok(Capability::Connection("gmail".into()))
    );
    assert_eq!(
        Capability::Connection("gmail".into()).to_string(),
        "connection:gmail"
    );
    for bad in ["network", "connection:", "connection:a b"] {
        assert!(Capability::try_from(bad.to_string()).is_err(), "{bad}");
    }
}
