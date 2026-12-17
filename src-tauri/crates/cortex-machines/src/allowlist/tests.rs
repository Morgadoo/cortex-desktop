use super::*;

#[test]
fn entries_take_one_written_form() {
    for (raw, written) in [
        ("example.com", "example.com"),
        ("  Example.COM.  ", "example.com"),
        ("https://example.com/path?q=1", "example.com"),
        ("http://example.com:8080", "example.com"),
        ("*.Example.com", "*.example.com"),
        ("xn--bcher-kva.example", "xn--bcher-kva.example"),
        ("a-b.c-d.org", "a-b.c-d.org"),
    ] {
        assert_eq!(entry(raw), Ok(written.to_string()), "{raw}");
    }
}

#[test]
fn entries_that_name_addresses_or_too_much_are_refused() {
    for (raw, why) in [
        ("", EntryError::Empty),
        ("   ", EntryError::Empty),
        ("127.0.0.1", EntryError::Address),
        ("93.184.215.14", EntryError::Address),
        ("2130706433", EntryError::Address),
        ("0x7f.1", EntryError::Address),
        ("[::1]", EntryError::Address),
        ("::1", EntryError::Address),
        ("fe80::1", EntryError::Address),
        ("*", EntryError::TooBroad),
        ("*.", EntryError::TooBroad),
        ("*.com", EntryError::TooBroad),
        ("localhost", EntryError::TooBroad),
        ("intranet", EntryError::TooBroad),
        ("a.*.example.com", EntryError::Invalid),
        ("*example.com", EntryError::Invalid),
        ("**.example.com", EntryError::Invalid),
        ("user@example.com", EntryError::Invalid),
        ("exa mple.com", EntryError::Invalid),
        ("-bad.example.com", EntryError::Invalid),
        ("bad-.example.com", EntryError::Invalid),
        ("under_score.example.com", EntryError::Invalid),
        ("bücher.example", EntryError::Invalid),
        ("example.com:http", EntryError::Invalid),
    ] {
        assert_eq!(entry(raw), Err(why), "{raw:?}");
    }
    let long = format!("{}.com", "a".repeat(64));
    assert_eq!(entry(&long), Err(EntryError::Invalid));
}

#[test]
fn exact_entries_match_only_their_host() {
    assert!(matches("example.com", "example.com"));
    assert!(!matches("example.com", "www.example.com"));
    assert!(!matches("example.com", "notexample.com"));
    assert!(!matches("example.com", "example.com.evil.net"));
}

#[test]
fn wildcards_match_below_but_not_the_parent() {
    assert!(matches("*.example.com", "www.example.com"));
    assert!(matches("*.example.com", "a.b.example.com"));
    assert!(!matches("*.example.com", "example.com"));
    assert!(!matches("*.example.com", "badexample.com"));
    assert!(!matches("*.example.com", "www.example.com.evil.net"));
    assert!(!matches("*.example.com", ".example.com"));
}

#[test]
fn an_empty_list_approves_nothing() {
    let none: [&str; 0] = [];
    assert!(!listed(&none, "example.com"));
    assert!(listed(&["a.org", "*.example.com"], "x.example.com"));
}

#[test]
fn adding_keeps_one_copy_and_a_limit() {
    let (written, list) = add(&[], "Example.com").unwrap();
    assert_eq!((written.as_str(), list.len()), ("example.com", 1));
    let (_, again) = add(&list, "https://example.com/").unwrap();
    assert_eq!(again.len(), 1);
    let full: Vec<String> = (0..MAX_ENTRIES)
        .map(|i| format!("s{i}.example.com"))
        .collect();
    assert_eq!(add(&full, "new.example.com"), Err(EntryError::Full));
    // What is already there is not refused for the limit.
    assert!(add(&full, "s1.example.com").is_ok());
}

#[test]
fn numeric_names_read_as_addresses() {
    for name in ["1.2.3.4", "2130706433", "0x7f", "a.0x10", "example.123"] {
        assert!(numeric(name), "{name}");
    }
    for name in ["example.com", "0xford.ac.uk", "123.example.com"] {
        assert!(!numeric(name), "{name}");
    }
    assert!(domain_ok("123.example.com"));
    assert!(!domain_ok("localhost"));
}
