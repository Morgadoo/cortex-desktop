use super::*;
use Ecosystem::{CratesIo, Npm, PyPi};

const HASH: &str = "b2c673351809dca68a0e064b6af791aa332cf192da575fd474ed7d6f16a2";

fn get(host: &str, path: &str) -> Result<Asked, Refused> {
    asked("GET", host, path)
}

fn metadata(ecosystem: Ecosystem, name: &str) -> Result<Asked, Refused> {
    let name = name.to_owned();
    Ok(Asked::Metadata { ecosystem, name })
}

fn file(ecosystem: Ecosystem, name: &str, version: &str, file: &str) -> Result<Asked, Refused> {
    Ok(Asked::File(AskedFile {
        ecosystem,
        name: name.into(),
        version: version.into(),
        file: file.into(),
        only_metadata: false,
    }))
}

#[test]
fn what_npm_asks_for_is_read() {
    let npm = |path| get(NPM, path);
    for (path, name) in [
        ("/is-number", "is-number"),
        ("/@types%2fnode", "@types/node"),
        ("/@types%2Fnode", "@types/node"),
        ("/@types/node", "@types/node"),
        ("/JSONStream", "JSONStream"),
        ("/lodash.merge", "lodash.merge"),
        ("/_", "_"),
    ] {
        assert_eq!(npm(path), metadata(Npm, name), "{path}");
    }
    let number = "is-number-7.0.0.tgz";
    assert_eq!(
        npm("/is-number/-/is-number-7.0.0.tgz"),
        file(Npm, "is-number", "7.0.0", number)
    );
    assert_eq!(
        npm("/@types/node/-/node-1.0.0-beta.2.tgz"),
        file(Npm, "@types/node", "1.0.0-beta.2", "node-1.0.0-beta.2.tgz")
    );
}

#[test]
fn what_pip_and_uv_ask_for_is_read() {
    assert_eq!(get(PYPI, "/simple/six/"), metadata(PyPi, "six"));
    assert_eq!(
        get(PYPI, "/simple/Zope.Interface"),
        metadata(PyPi, "zope-interface")
    );
    for (asked, name, version) in [
        ("six-1.17.0.tar.gz", "six", "1.17.0"),
        ("six-1.17.0-py2.py3-none-any.whl", "six", "1.17.0"),
        (
            "zope.interface-7.0-1-cp312-cp312-manylinux_2_17_x86_64.whl",
            "zope-interface",
            "7.0",
        ),
        ("Flask-SQLAlchemy-2.0.zip", "flask-sqlalchemy", "2.0"),
        (
            "torch-2.1.0+cu118-cp311-cp311-linux_x86_64.whl",
            "torch",
            "2.1.0+cu118",
        ),
        ("a-1!2.0.tar.bz2", "a", "1!2.0"),
    ] {
        let path = format!("/packages/94/e7/{HASH}/{asked}");
        assert_eq!(
            get(PYPI_FILES, &path),
            file(PyPi, name, version, asked),
            "{asked}"
        );
    }
    let path = format!("/packages/94/e7/{HASH}/six-1.17.0-py2.py3-none-any.whl.metadata");
    let Ok(Asked::File(found)) = get(PYPI_FILES, &path) else {
        panic!("not a file");
    };
    assert!(found.only_metadata);
    assert_eq!(found.file, "six-1.17.0-py2.py3-none-any.whl");
}

#[test]
fn what_cargo_asks_for_is_read() {
    let index = |path| get(CRATES_INDEX, path);
    assert_eq!(index("/config.json"), Ok(Asked::CratesConfig));
    for (path, name) in [
        ("/1/a", "a"),
        ("/2/io", "io"),
        ("/3/h/hex", "hex"),
        ("/se/rd/serde_json", "serde_json"),
        ("/cf/g-/cfg-if", "cfg-if"),
    ] {
        assert_eq!(index(path), metadata(CratesIo, name), "{path}");
    }
    let crates = |path: &str| get(CRATES_FILES, path);
    assert_eq!(
        crates("/crates/itoa/1.0.19/download"),
        file(CratesIo, "itoa", "1.0.19", "itoa-1.0.19.crate")
    );
    for version in ["1.2.3+spec-1.1.0", "1.2.3%2Bspec-1.1.0"] {
        assert_eq!(
            crates(&format!("/crates/toml/{version}/download")),
            file(
                CratesIo,
                "toml",
                "1.2.3+spec-1.1.0",
                "toml-1.2.3+spec-1.1.0.crate"
            )
        );
    }
}

#[test]
fn only_reading_from_the_listed_hosts_is_served() {
    for method in [
        "HEAD", "POST", "PUT", "DELETE", "PATCH", "OPTIONS", "CONNECT", "get", "",
    ] {
        assert_eq!(
            asked(method, NPM, "/left"),
            Err(Refused::Method),
            "{method}"
        );
    }
    for host in [
        "",
        "example.com",
        "npmjs.org",
        "registry.npmjs.org.example.com",
        "registry.npmjs.org:443",
        "Registry.npmjs.org",
        "registry.npmjs.org.",
        "user@registry.npmjs.org",
        "crates.io",
        "127.0.0.1",
    ] {
        assert_eq!(get(host, "/left"), Err(Refused::Host), "{host}");
    }
}

#[test]
fn a_connection_is_only_for_a_listed_host() {
    for host in HOSTS {
        assert_eq!(connects_to(&format!("{host}:443")), Ok(host));
        for odd in ["", ":80", ":4430", ".:443", ":443:443", "@a:443"] {
            let target = format!("{host}{odd}");
            assert_eq!(connects_to(&target), Err(Refused::Host), "{target}");
        }
    }
    assert_eq!(connects_to("example.com:443"), Err(Refused::Host));
}

#[test]
fn a_request_goes_on_only_to_the_same_package_or_file() {
    let goes = |fetch: &Fetch, to: &str| fetch.clone().gone_on_to(to.to_owned());
    let python = Fetch::metadata(PyPi, "zope-interface");
    for same in ["zope-interface", "Zope.Interface", "zope_interface/"] {
        let to = format!("https://pypi.org/simple/{same}");
        let on = goes(&python, &to).unwrap();
        assert_eq!(
            (on.address, on.accept, on.most),
            (to, python.accept, python.most)
        );
    }
    let digits = "0".repeat(60);
    let file = Fetch {
        address: format!("https://files.pythonhosted.org/packages/ab/cd/{digits}/a-1.0.tar.gz"),
        accept: "*/*",
        most: 1,
    };
    assert!(goes(&file, &file.address).is_some());
    for (fetch, to) in [
        (&python, "https://pypi.org/simple/zope-interfaces/"),
        (&python, "https://registry.npmjs.org/zope-interface"),
        (&python, "https://pypi.org/simple/zope-interface/?a"),
        (&python, "https://pypi.org/simple/zope-interface/#a"),
        (&python, "https://pypi.org:443/simple/zope-interface/"),
        (&python, "https://me@pypi.org/simple/zope-interface/"),
        (&python, "http://pypi.org/simple/zope-interface/"),
        (&python, "https://pypi.org"),
        (&python, "https://pypi.org/"),
        (&python, "https://example.com/simple/zope-interface/"),
        (&python, ""),
        (&file, &file.address.replace("a-1.0", "a-1.1")),
        (&file, &format!("{}.metadata", file.address)),
    ] {
        assert!(goes(fetch, to).is_none(), "{to}");
    }
}

#[test]
fn the_store_asks_only_what_it_would_serve_itself() {
    for (ecosystem, name) in [
        (Npm, "left"),
        (Npm, "@types/node"),
        (PyPi, "zope-interface"),
        (CratesIo, "a"),
        (CratesIo, "io"),
        (CratesIo, "hex"),
        (CratesIo, "serde_json"),
    ] {
        let fetch = Fetch::metadata(ecosystem, name);
        let place = fetch.address.strip_prefix("https://").unwrap();
        let (host, path) = place.split_once('/').unwrap();
        assert_eq!(get(host, &format!("/{path}")), metadata(ecosystem, name));
        assert!(fetch.clone().gone_on_to(fetch.address.clone()).is_some());
    }
    // The name of a crate's file has its capitals, and the index has none.
    let fetch = Fetch::metadata(CratesIo, "Inflector");
    assert_eq!(fetch.address, "https://index.crates.io/in/fl/inflector");
}

#[test]
fn an_address_with_anything_else_in_it_is_refused() {
    // For every host: what is around the address, and odd ways to write it.
    let good = [
        (NPM, "/left"),
        (NPM, "/left/-/left-1.0.0.tgz"),
        (PYPI, "/simple/six/"),
        (CRATES_INDEX, "/3/h/hex"),
        (CRATES_FILES, "/crates/hex/1.0.0/download"),
    ];
    for (host, path) in good {
        assert!(get(host, path).is_ok(), "{path}");
        let last = path.trim_end_matches('/').rsplit('/').next().unwrap();
        for odd in [
            format!("{path}?a=secret"),
            format!("{path}#a"),
            format!("{path};a"),
            format!("{path}%3Fa=secret"),
            format!("{path}%00"),
            format!("{path}\r\nX-A: b"),
            format!("{path} HTTP/1.1"),
            format!("{path}//"),
            format!("{path}/.."),
            format!("{path}/extra"),
            format!("/{path}"),
            format!("/.{path}"),
            format!("/a/..{path}"),
            format!("/%2e%2e{path}"),
            format!("https://{host}{path}"),
            path[1..].to_owned(),
            path.replace(last, &format!("%{:x}{}", last.as_bytes()[0], &last[1..])),
            path.replace('/', "\\"),
            path.replace('/', "%2f"),
            path.replace(last, &format!("{last}é")),
            path.replace(last, &format!("{last}{}", "a".repeat(LONGEST))),
        ] {
            assert_eq!(get(host, &odd), Err(Refused::Address), "{host} {odd:?}");
        }
    }
}

/// The grammar of each registry would refuse most of these too. Here none of it helps.
#[test]
fn a_path_is_taken_apart_only_when_it_is_plain() {
    assert_eq!(parts("/@a%2fb/c%2B1").unwrap(), ["@a", "b", "c+1"]);
    let long = format!("/{}", "a".repeat(LONGEST));
    assert!(parts(&long[..LONGEST]).is_some());
    for odd in [
        "a",
        "/a?b",
        "/a b",
        "/a\0",
        "/é",
        "/a%41",
        "/a%",
        "/a%2f",
        "/b/@a%2fb",
        "/@a%2fb%2fc",
        "/@a%252fb",
        "/.",
        "/..",
        "/a/../b",
        "/a/./b",
        "/@a%2f..",
        &long,
    ] {
        assert_eq!(parts(odd), None, "{odd:?}");
    }
}

#[test]
fn addresses_of_the_registries_that_are_no_package_are_refused() {
    for path in [
        "/",
        "",
        "/-/whoami",
        "/-/npm/v1/security/audits",
        "/-/v1/search",
        "/-",
        "/.hidden",
        "/left/1.0.0",
        "/left/latest",
        "/@scope",
        "/@scope/",
        "/@/left",
        "/@a%2fb%2fc",
        "/a%2fb",
        "/left/-/right-1.0.0.tgz",
        "/left/-/left-text-of-a-file.tgz",
        "/left/-/left-1.0.0.tar.gz",
        "/left/-/left-1.0.tgz",
        "/@scope/left/-/@scope/left-1.0.0.tgz",
        "/left/-/@scope%2fleft-1.0.0.tgz",
    ] {
        assert_eq!(get(NPM, path), Err(Refused::Address), "{path}");
    }
    let long = format!("/{}", "a".repeat(215));
    assert_eq!(get(NPM, &long), Err(Refused::Address));
    for path in [
        "/simple/",
        "/simple",
        "/pypi/six/json",
        "/simple/six/1.0/",
        "/simple/-six/",
        "/simple/@six/",
        "/legacy/",
    ] {
        assert_eq!(get(PYPI, path), Err(Refused::Address), "{path}");
    }
    let of = |file: &str| format!("/packages/94/e7/{HASH}/{file}");
    for path in [
        of("six.tar.gz"),
        of("six-text.tar.gz"),
        of("six-1.0.exe"),
        of("six-1.0-any.whl"),
        of("six-1.0.tar.gz.asc"),
        of(".metadata"),
        of("six-1.0.tar.gz.metadata.metadata"),
        of("six-1.0.tar.gz").replace("e7", "e"),
        of("six-1.0.tar.gz").replace("e7", "E7"),
        of("six-1.0.tar.gz").replace(HASH, "text"),
        "/packages/source/s/six/six-1.0.tar.gz".into(),
    ] {
        assert_eq!(get(PYPI_FILES, &path), Err(Refused::Address), "{path}");
    }
    for path in [
        "/config.json/a",
        "/se/rd/other",
        "/serde",
        "/3/x/hex",
        "/2/hex",
        "/Se/rd/Serde",
        "/1/1",
        "/me/versions",
    ] {
        assert_eq!(get(CRATES_INDEX, path), Err(Refused::Address), "{path}");
    }
    for path in [
        "/crates/itoa/1.0/download",
        "/crates/itoa/download",
        "/crates/itoa/itoa-1.0.0.crate",
        "/crates/i.toa/1.0.0/download",
        "/readmes/itoa/itoa-1.0.0.html",
        "/db-dump.tar.gz",
    ] {
        assert_eq!(get(CRATES_FILES, path), Err(Refused::Address), "{path}");
    }
}

#[test]
fn no_text_makes_it_fail_and_what_is_accepted_is_only_a_name_and_a_version() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = move |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    let pieces = [
        "/",
        "-",
        "@",
        "%2f",
        "%2B",
        "%",
        "..",
        ".",
        "left",
        "1.0.0",
        ".tgz",
        "simple",
        "packages",
        "94",
        HASH,
        ".whl",
        ".tar.gz",
        ".metadata",
        "crates",
        "download",
        "se",
        "rd",
        "serde",
        "é",
        "?",
        "#",
        "\0",
        "A",
        "_",
        "+",
        "3",
        "h",
        "hex",
        "config.json",
        "-py3-none-any",
        "~",
        "!",
    ];
    let mut accepted = 0;
    for _ in 0..200_000 {
        let path: String = (0..random(9))
            .map(|_| pieces[random(pieces.len())])
            .collect();
        let host = HOSTS[random(HOSTS.len())];
        let (ecosystem, name) = match get(host, &format!("/{path}")) {
            Ok(Asked::Metadata { ecosystem, name }) => (ecosystem, name),
            Ok(Asked::File(asked)) => {
                assert!(Version::read(asked.ecosystem, &asked.version).is_some());
                assert!(!asked.file.contains(['/', '%', '\0']), "{path}");
                (asked.ecosystem, asked.name)
            }
            _ => continue,
        };
        accepted += 1;
        assert!(ecosystem.normal(&name).is_some(), "{path}");
        assert!(!name.contains(['%', '\0', '?', '#', 'é']), "{path}");
        assert!(name.matches('/').count() <= usize::from(name.starts_with('@')));
    }
    assert!(accepted > 1_000, "{accepted}");
}
