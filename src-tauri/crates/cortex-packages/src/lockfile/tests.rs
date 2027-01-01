//! Small made-up files in the shape each tool writes, and damaged ones.

use super::*;
use crate::checksum::Checksum;
use LockfileKind::{Cargo, Npm, Pnpm, Poetry, Requirements, Uv, Yarn};

/// Each package as `name version origin chosen`.
fn said(kind: LockfileKind, text: &str) -> Vec<String> {
    let contents = read(kind, text.as_bytes()).unwrap();
    let line = |p: &Package| {
        let chosen = match p.chosen {
            Some(true) => "chosen",
            Some(false) => "brought",
            None => "?",
        };
        let version = p.version.as_deref().unwrap_or("?");
        format!("{} {version} {:?} {chosen}", p.name, p.origin)
    };
    contents.packages.iter().map(line).collect()
}

fn refused(kind: LockfileKind, text: &str) -> Unread {
    read(kind, text.as_bytes()).unwrap_err()
}

const NPM_3: &str = r#"{
  "name": "shop", "version": "1.0.0", "lockfileVersion": 3, "requires": true,
  "packages": {
    "": {"name": "shop", "workspaces": ["packages/*"], "dependencies": {"left": "^1.0.0", "old": "npm:real@^2.0.0"}, "devDependencies": {"@scope/tool": "1"}},
    "node_modules/@scope/tool": {"version": "1.0.0-beta.2", "resolved": "https://registry.npmjs.org/@scope/tool/-/tool-1.0.0-beta.2.tgz", "integrity": "sha512-a", "dev": true},
    "node_modules/cart": {"resolved": "packages/cart", "link": true},
    "node_modules/deep": {"version": "2.0.0", "resolved": "https://registry.npmjs.org/deep/-/deep-2.0.0.tgz"},
    "node_modules/from-git": {"version": "0.1.0", "resolved": "git+ssh://git@github.com/a/b.git#0123"},
    "node_modules/left": {"version": "1.2.0", "resolved": "https://registry.npmjs.org/left/-/left-1.2.0.tgz"},
    "node_modules/left/node_modules/deep": {"version": "1.0.0", "resolved": "https://registry.npmjs.org/deep/-/deep-1.0.0.tgz"},
    "node_modules/old": {"name": "real", "version": "2.1.0", "resolved": "https://registry.npmjs.org/real/-/real-2.1.0.tgz"},
    "node_modules/on-github": {"version": "1.0.0", "resolved": "https://npm.pkg.github.com/download/on-github/1.0.0/0123"},
    "node_modules/packed": {"version": "3.0.0", "resolved": "https://example.com/packed.tgz"},
    "node_modules/own": {"version": "1.0.0"},
    "packages/cart": {"version": "1.0.0", "dependencies": {"deep": "2", "own": "2", "packed": "https://example.com/packed.tgz"}},
    "packages/cart/node_modules/own": {"version": "2.0.0"}
  }
}"#;

#[test]
fn npm_says_what_each_folder_chose() {
    assert_eq!(
        said(Npm, NPM_3),
        [
            "@scope/tool 1.0.0-beta.2 Registry chosen",
            "deep 1.0.0 Registry brought",
            "deep 2.0.0 Registry chosen",
            "from-git 0.1.0 Git brought",
            "left 1.2.0 Registry chosen",
            "on-github 1.0.0 Registry brought",
            "own 1.0.0 Registry brought",
            "own 2.0.0 Registry chosen",
            "packed 3.0.0 Address chosen",
            "real 2.1.0 Registry chosen",
        ]
    );
    let second = NPM_3.replace("\"lockfileVersion\": 3", "\"lockfileVersion\": 2");
    assert_eq!(said(Npm, &second), said(Npm, NPM_3));
}

const NPM_1: &str = r#"{
  "name": "shop", "lockfileVersion": 1,
  "dependencies": {
    "left": {"version": "1.2.0", "resolved": "https://registry.npmjs.org/left/-/left-1.2.0.tgz",
      "requires": {"deep": "^1.0.0"},
      "dependencies": {"deep": {"version": "1.0.0", "resolved": "https://registry.npmjs.org/deep/-/deep-1.0.0.tgz"}}},
    "old": {"version": "npm:real@2.1.0"},
    "from-git": {"version": "github:a/b#0123", "from": "github:a/b"},
    "beside": {"version": "file:../beside"}
  }
}"#;

#[test]
fn the_first_layout_of_npm_does_not_say_what_was_chosen_at_the_top() {
    assert_eq!(
        said(Npm, NPM_1),
        [
            "beside ? Path ?",
            "deep 1.0.0 Registry brought",
            "from-git ? Git ?",
            "left 1.2.0 Registry ?",
            "real 2.1.0 Registry ?",
        ]
    );
}

const PNPM_9: &str = "---
lockfileVersion: '9.0'
importers:
  .:
    configDependencies: {}
    packageManagerDependencies:
      pnpm:
        specifier: 11.0.8
        version: 11.0.8
packages:
  pnpm@11.0.8:
    resolution: {integrity: sha512-a}
snapshots:
  pnpm@11.0.8: {}
---
lockfileVersion: '9.0'
settings:
  autoInstallPeers: true
importers:
  .:
    dependencies:
      '@scope/tool':
        specifier: ^1.0.0
        version: 1.0.0(left@1.2.0)
      old:
        specifier: npm:real@^2.0.0
        version: real@2.1.0
  packages/cart:
    dependencies:
      shop:
        specifier: workspace:*
        version: link:../..
packages:
  '@scope/tool@1.0.0':
    resolution: {integrity: sha512-a}
  from-git@https://codeload.github.com/a/b/tar.gz/0123:
    resolution: {tarball: https://codeload.github.com/a/b/tar.gz/0123, gitHosted: true}
    version: 0.1.0
  inner@work:1.5.0:
    resolution: {integrity: sha512-a}
  left@1.2.0:
    resolution: {integrity: sha512-a}
  packed@https://example.com/packed.tgz:
    resolution: {tarball: https://example.com/packed.tgz}
    version: 3.0.0
  real@2.1.0:
    resolution: {integrity: sha512-a}
snapshots:
  '@scope/tool@1.0.0(left@1.2.0)':
    dependencies:
      left: 1.2.0
";

#[test]
fn pnpm_is_read_in_both_documents() {
    assert_eq!(
        said(Pnpm, PNPM_9),
        [
            "@scope/tool 1.0.0 Registry chosen",
            "from-git 0.1.0 Git brought",
            "inner 1.5.0 Registry brought",
            "left 1.2.0 Registry brought",
            "packed 3.0.0 Address brought",
            "pnpm 11.0.8 Registry chosen",
            "real 2.1.0 Registry chosen",
        ]
    );
}

#[test]
fn the_older_layouts_of_pnpm_are_read() {
    let six = "lockfileVersion: '6.0'
dependencies:
  '@scope/tool':
    specifier: ^1.0.0
    version: 1.0.0(left@1.2.0)
packages:
  /@scope/tool@1.0.0(left@1.2.0):
    resolution: {integrity: sha512-a}
    dev: false
  /left@1.2.0:
    resolution: {integrity: sha512-a}
  github.com/a/b/0123:
    resolution: {tarball: https://codeload.github.com/a/b/tar.gz/0123}
    name: from-git
    version: 0.1.0
";
    let five = "lockfileVersion: 5.4
specifiers:
  '@scope/tool': ^1.0.0
dependencies:
  '@scope/tool': 1.0.0_left@1.2.0
packages:
  /@scope/tool/1.0.0_left@1.2.0:
    resolution: {integrity: sha512-a}
  /left/1.2.0:
    resolution: {integrity: sha512-a}
  github.com/a/b/0123:
    resolution: {tarball: https://codeload.github.com/a/b/tar.gz/0123}
    name: from-git
    version: 0.1.0
";
    let expected = [
        "@scope/tool 1.0.0 Registry chosen",
        "from-git 0.1.0 Git brought",
        "left 1.2.0 Registry brought",
    ];
    assert_eq!(said(Pnpm, six), expected);
    assert_eq!(said(Pnpm, five), expected);
}

const YARN_1: &str = r##"# THIS IS AN AUTOGENERATED FILE. DO NOT EDIT THIS FILE DIRECTLY.
# yarn lockfile v1


"@scope/tool@^1.0.0", "@scope/tool@^1.0.1":
  version "1.0.2"
  resolved "https://registry.yarnpkg.com/@scope/tool/-/tool-1.0.2.tgz#0123"
  integrity sha512-a
  dependencies:
    left "^1.0.0"

from-git@a/b:
  version "0.1.0"
  resolved "https://codeload.github.com/a/b/tar.gz/0123"

left@1.2.0, left@^1.0.0:
  version "1.2.0"
  resolved "https://registry.yarnpkg.com/left/-/left-1.2.0.tgz#0123"

"old@npm:real@^2.0.0":
  version "2.1.0"
  resolved "https://registry.yarnpkg.com/real/-/real-2.1.0.tgz#0123"
"##;

#[test]
fn classic_yarn_does_not_say_what_was_chosen() {
    assert_eq!(
        said(Yarn, YARN_1),
        [
            "@scope/tool 1.0.2 Registry ?",
            "from-git 0.1.0 Git ?",
            "left 1.2.0 Registry ?",
            "real 2.1.0 Registry ?",
        ]
    );
}

const YARN_BERRY: &str = r#"# This file is generated by running "yarn install" inside your project.

__metadata:
  version: 8
  cacheKey: 10

"@scope/tool@npm:^1.0.0":
  version: 1.0.2
  resolution: "@scope/tool@npm:1.0.2"
  dependencies:
    left: "npm:^1.0.0"
  checksum: 10/0123
  languageName: node
  linkType: hard

"from-git@https://github.com/a/b.git#commit=0123":
  version: 0.1.0
  resolution: "from-git@https://github.com/a/b.git#commit=0123"
  linkType: hard

"left@npm:^1.0.0":
  version: 1.2.0
  resolution: "left@npm:1.2.0"
  linkType: hard

"left@patch:left@npm%3A^1.0.0#~/.yarn/patches/left.patch":
  version: 1.2.0
  resolution: "left@patch:left@npm%3A1.2.0#~/.yarn/patches/left.patch::version=1.2.0&hash=0123"
  linkType: hard

"old@npm:real@^2.0.0":
  version: 2.1.0
  resolution: "real@npm:2.1.0"
  linkType: hard

"shop@workspace:.":
  version: 0.0.0-use.local
  resolution: "shop@workspace:."
  dependencies:
    "@scope/tool": "npm:^1.0.0"
    old: "npm:real@^2.0.0"
  languageName: unknown
  linkType: soft
"#;

#[test]
fn berry_says_what_the_project_chose() {
    let expected = [
        "@scope/tool 1.0.2 Registry chosen",
        "from-git 0.1.0 Git brought",
        "left 1.2.0 Registry brought",
        "real 2.1.0 Registry chosen",
    ];
    assert_eq!(said(Yarn, YARN_BERRY), expected);
    // Layout 6 left `npm:` out of what is asked for.
    let six = YARN_BERRY
        .replace("version: 8", "version: 6")
        .replace("\"npm:^1.0.0\"", "^1.0.0");
    assert_eq!(said(Yarn, &six), expected);
}

const UV: &str = r#"version = 1
revision = 3
requires-python = ">=3.12"

[[package]]
name = "from-git"
version = "0.1.0"
source = { git = "https://github.com/a/b?rev=0123#0123" }

[[package]]
name = "left"
version = "1.2.0"
source = { registry = "https://pypi.org/simple" }
sdist = { url = "https://files.pythonhosted.org/left-1.2.0.tar.gz", hash = "sha256:a", size = 1 }

[[package]]
name = "packed"
version = "3.0.0"
source = { url = "https://example.com/packed.whl" }

[[package]]
name = "shop"
version = "0.1.0"
source = { virtual = "." }
dependencies = [
    { name = "tool", marker = "sys_platform == 'linux'" },
]

[package.dev-dependencies]
dev = [{ name = "packed" }]

[package.metadata]
requires-dist = [{ name = "tool", specifier = ">=1" }]

[[package]]
name = "tool"
version = "1.0.2"
source = { registry = "https://pypi.org/simple" }
dependencies = [{ name = "left" }]
"#;

#[test]
fn uv_says_what_the_project_chose() {
    assert_eq!(
        said(Uv, UV),
        [
            "from-git 0.1.0 Git brought",
            "left 1.2.0 Registry brought",
            "packed 3.0.0 Address chosen",
            "tool 1.0.2 Registry chosen",
        ]
    );
}

const POETRY: &str = r#"[[package]]
name = "from-git"
version = "0.1.0"
description = ""
optional = false
python-versions = "*"
files = []

[package.source]
type = "git"
url = "https://github.com/a/b.git"
reference = "main"
resolved_reference = "0123"

[[package]]
name = "left"
version = "1.2.0"
files = [{file = "left-1.2.0.tar.gz", hash = "sha256:a"}]

[metadata]
lock-version = "2.1"
python-versions = "^3.12"
content-hash = "0123"
"#;

#[test]
fn poetry_does_not_say_what_was_chosen() {
    let expected = ["from-git 0.1.0 Git ?", "left 1.2.0 Registry ?"];
    assert_eq!(said(Poetry, POETRY), expected);
}

const CARGO: &str = r#"version = 4

[[package]]
name = "from-git"
version = "0.1.0"
source = "git+https://github.com/a/b?branch=main#0123"

[[package]]
name = "left"
version = "0.9.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "a"

[[package]]
name = "left"
version = "1.2.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = ["left 0.9.0"]

[[package]]
name = "shop"
version = "0.1.0"
dependencies = ["from-git", "left 1.2.0"]
"#;

#[test]
fn cargo_says_which_of_two_versions_was_chosen() {
    assert_eq!(
        said(Cargo, CARGO),
        [
            "from-git 0.1.0 Git chosen",
            "left 0.9.0 Registry brought",
            "left 1.2.0 Registry chosen",
        ]
    );
    let first = CARGO.replace("version = 4\n", "");
    assert_eq!(said(Cargo, &first), said(Cargo, CARGO));
}

const REQUIREMENTS: &str = "# what the shop needs
--index-url https://pypi.org/simple
Left==1.2.0  # pinned
tool[fast]>=1.0,<2 ; python_version >= '3.12'
exact == 2.0.post1; sys_platform == 'win32'
any-of==1.*
bare --config-settings=a
-r more.txt
-e .
-e git+https://github.com/a/b.git#egg=from-git
packed @ https://example.com/packed-3.0.0.whl
./vendor/thing.whl
";

#[test]
fn only_a_pin_is_a_known_version() {
    assert_eq!(
        said(Requirements, REQUIREMENTS),
        [
            "any-of ? Registry ?",
            "bare ? Registry ?",
            "exact 2.0.post1 Registry ?",
            "from-git ? Git chosen",
            "Left 1.2.0 Registry ?",
            "packed ? Address ?",
            "tool ? Registry ?",
        ]
    );
    let gaps = read(Requirements, REQUIREMENTS.as_bytes()).unwrap().gaps;
    let name = "more.txt".into();
    let expected = [
        Gap::OtherFile { name },
        Gap::Line { line: 12 },
        Gap::WhatTheyBring,
    ];
    assert_eq!(gaps, expected);
}

#[test]
fn a_requirements_file_made_by_a_tool_has_everything() {
    let made = "# This file was autogenerated by uv via the following command:\n\
        #    uv pip compile pyproject.toml\nleft==1.2.0\n    # via tool\n";
    let hashed = "left==1.2.0 \\\n    --hash=sha256:a \\\n    --hash=sha256:b\n";
    for text in [made, hashed] {
        let contents = read(Requirements, text.as_bytes()).unwrap();
        assert_eq!(contents.packages[0].version.as_deref(), Some("1.2.0"));
        assert_eq!(contents.gaps, []);
    }
}

#[test]
fn a_file_saved_by_powershell_is_read() {
    let mut wide = vec![0xff, 0xfe];
    wide.extend("left==1.2.0\r\n".encode_utf16().flat_map(u16::to_le_bytes));
    let contents = read(Requirements, &wide).unwrap();
    assert_eq!(contents.packages[0].version.as_deref(), Some("1.2.0"));
    assert_eq!(read(Requirements, &wide[..5]), Err(Unread::Damaged));
}

#[test]
fn a_layout_that_is_not_known_is_said() {
    let yarn_6 = r#"{"__metadata": {"version": 13}, "entries": {}}"#;
    for (kind, text) in [
        (Npm, r#"{"lockfileVersion": 4, "packages": {}}"#),
        (Npm, r#"{"name": "shop"}"#),
        (Npm, r#"{"lockfileVersion": 3}"#),
        (Npm, "[]"),
        (Pnpm, ""),
        (Pnpm, "lockfileVersion: '13.0'\npackages: {}\n"),
        (Pnpm, "packages: {}\n"),
        (Yarn, ""),
        (Yarn, yarn_6),
        (Yarn, "__metadata:\n  version: 11\n"),
        (Uv, "version = 2\npackage = []\n"),
        (Uv, "version = 1\n"),
        (Uv, "version = 1\npackage = [1]\n"),
        (Uv, ""),
        (Poetry, "package = []\n[metadata]\nlock-version = \"3.0\"\n"),
        (Poetry, "[metadata]\nlock-version = \"2.1\"\n"),
        (Poetry, ""),
        (Cargo, ""),
        (Cargo, "version = 5\n"),
        (Cargo, "version = 4\npackage = \"a\"\n"),
        (Requirements, "{\"a\": 1}\n"),
    ] {
        assert_eq!(
            refused(kind, text),
            Unread::UnknownLayout,
            "{kind:?} {text}"
        );
    }
}

#[test]
fn a_project_with_no_packages_has_an_empty_list() {
    for (kind, text) in [
        (Npm, r#"{"lockfileVersion": 3, "packages": {"": {}}}"#),
        (Pnpm, "lockfileVersion: '9.0'\nimporters:\n  .: {}\n"),
        (Poetry, "package = []\n[metadata]\nlock-version = \"2.1\"\n"),
        (Cargo, "version = 4\n"),
        (Requirements, "# nothing yet\n"),
    ] {
        let contents = read(kind, text.as_bytes()).unwrap();
        assert!(
            contents.packages.is_empty() && contents.gaps.is_empty(),
            "{kind:?}"
        );
    }
}

#[test]
fn a_file_says_which_folders_are_in_it() {
    let folders = |all: &[&str]| Members::Folders(all.iter().map(|f| f.to_string()).collect());
    for (kind, text, members) in [
        (Npm, NPM_3, folders(&["", "packages/cart"])),
        (Npm, NPM_1, folders(&[])),
        (Pnpm, PNPM_9, folders(&[".", "packages/cart"])),
        (Yarn, YARN_1, Members::NotSaid),
        (Yarn, YARN_BERRY, folders(&["."])),
        (Uv, UV, folders(&["."])),
        (Poetry, POETRY, folders(&[])),
        (Cargo, CARGO, Members::Names(vec!["shop".into()])),
        (Requirements, REQUIREMENTS, folders(&[])),
    ] {
        let found = read(kind, text.as_bytes()).unwrap().members;
        assert_eq!(found, members, "{kind:?}");
    }
}

#[test]
fn a_damaged_file_is_said_to_be() {
    let merge = |text: &str| format!("<<<<<<< HEAD\n{text}=======\n>>>>>>> other\n");
    for (kind, text) in [
        (Npm, "{"),
        (Npm, ""),
        (Pnpm, "a: [\n"),
        (Uv, "version = \n"),
        (Cargo, "[[package\n"),
        (Yarn, "# yarn lockfile v1\nleft@1:\n  resolved \"a\"\n"),
        (Yarn, &merge(YARN_1)),
        (Requirements, &merge("left==1.2.0\n")),
        (Requirements, "left==1.2.0\0\n"),
    ] {
        assert_eq!(refused(kind, text), Unread::Damaged, "{kind:?} {text}");
    }
    assert_eq!(read(Cargo, b"\xc3\x28"), Err(Unread::Damaged));
}

#[test]
fn a_file_past_the_limits_is_refused() {
    let large = vec![b' '; LARGEST + 1];
    assert_eq!(read(Npm, &large), Err(Unread::TooLarge));
    let many: String = (0..=MOST_PACKAGES).map(|n| format!("p{n}==1\n")).collect();
    assert_eq!(refused(Requirements, &many), Unread::TooMany);
    let lines = "left==1\n".to_owned() + &"?\n".repeat(MOST_PACKAGES + 1);
    assert_eq!(refused(Requirements, &lines), Unread::TooMany);
}

/// No property-testing library is in the repository, so this is a small one: whatever is cut,
/// changed or repeated in a good file, reading it ends, without a panic and within the limits.
#[test]
fn no_change_to_a_file_makes_reading_it_fail_badly() {
    let files = [
        (Npm, NPM_3),
        (Npm, NPM_1),
        (Pnpm, PNPM_9),
        (Yarn, YARN_1),
        (Yarn, YARN_BERRY),
        (Uv, UV),
        (Poetry, POETRY),
        (Cargo, CARGO),
        (Requirements, REQUIREMENTS),
    ];
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = move |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    let odd = b"{}[]\"':,=@/#-\\ \n\t&*!|>%~+.0\0\xc3\xff";
    for (kind, good) in files {
        for end in 0..good.len() {
            let _ = read(kind, &good.as_bytes()[..end]);
        }
        for _ in 0..3_000 {
            let mut bytes = good.as_bytes().to_vec();
            for _ in 0..=random(4) {
                let at = random(bytes.len());
                match random(4) {
                    0 => bytes[at] = odd[random(odd.len())],
                    1 => bytes.insert(at, odd[random(odd.len())]),
                    2 => drop(bytes.drain(at..(at + random(40)).min(bytes.len()))),
                    _ => {
                        let piece = bytes[at..(at + random(200)).min(bytes.len())].to_vec();
                        let to = random(bytes.len());
                        bytes.splice(to..to, piece);
                    }
                }
                if bytes.is_empty() {
                    break;
                }
            }
            for package in read(kind, &bytes).unwrap_or_default().packages {
                assert!(kind.ecosystem().normal(&package.name).is_some());
            }
        }
    }
}

const ONE: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const TWO: &str = "2222222222222222222222222222222222222222222222222222222222222222";
/// ONE and TWO as npm writes them.
const ONE_NPM: &str = "sha256-ERERERERERERERERERERERERERERERERERERERERERE=";
const TWO_NPM: &str = "sha256-IiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiI=";

/// Every kind of lockfile with `left 1.0.0`, whose checksum is SUM.
fn with_checksum() -> [(LockfileKind, &'static str, bool); 11] {
    [
        (Npm, r#"{"lockfileVersion": 3, "packages": {"node_modules/left": {"version": "1.0.0", "integrity": "SUM"}}}"#, true),
        (Npm, r#"{"lockfileVersion": 1, "dependencies": {"left": {"version": "1.0.0", "integrity": "SUM"}}}"#, true),
        (Npm, r#"{"lockfileVersion": 1, "dependencies": {"other": {"version": "npm:left@1.0.0", "integrity": "SUM"}}}"#, true),
        (Pnpm, "lockfileVersion: '9.0'\npackages:\n  left@1.0.0:\n    resolution: {integrity: SUM}\n", true),
        (Yarn, "# yarn lockfile v1\n\nleft@^1.0.0:\n  version \"1.0.0\"\n  resolved \"https://registry.yarnpkg.com/left/-/left-1.0.0.tgz#0123\"\n  integrity SUM\n", true),
        (Uv, "version = 1\n[[package]]\nname = \"left\"\nversion = \"1.0.0\"\nsource = { registry = \"https://pypi.org/simple\" }\nsdist = { url = \"x\", hash = \"sha256:0\" }\nwheels = [{ url = \"y\", hash = \"sha256:SUM\" }]\n", false),
        (Uv, "version = 1\n[[package]]\nname = \"left\"\nversion = \"1.0.0\"\nsource = { registry = \"https://pypi.org/simple\" }\nsdist = { url = \"x\", hash = \"sha256:SUM\" }\n", false),
        (Poetry, "[[package]]\nname = \"left\"\nversion = \"1.0.0\"\nfiles = [{file = \"x\", hash = \"sha256:SUM\"}]\n[metadata]\nlock-version = \"2.0\"\n", false),
        (Poetry, "[[package]]\nname = \"left\"\nversion = \"1.0.0\"\n[metadata]\nlock-version = \"1.1\"\n[metadata.files]\nleft = [{file = \"x\", hash = \"sha256:SUM\"}]\n", false),
        (Requirements, "left==1.0.0 \\\n    --hash=sha256:0 \\\n    --hash=sha256:SUM\n", false),
        (Cargo, "version = 4\n[[package]]\nname = \"left\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"SUM\"\n", false),
    ]
}

fn committed(kind: LockfileKind, text: &str) -> Committed {
    let mut committed = Committed::default();
    committed.add(read(kind, text.as_bytes()).unwrap());
    committed
}

#[test]
fn a_committed_version_counts_only_with_the_same_checksum() {
    let announced = |hex: &str| Checksum::sha256(hex).unwrap();
    for (kind, text, in_npms_form) in with_checksum() {
        let (one, two) = match in_npms_form {
            true => (ONE_NPM, TWO_NPM),
            false => (ONE, TWO),
        };
        let has = |text: &str, version: &str| {
            let committed = committed(kind, text);
            committed.has(kind.ecosystem(), "left", version, &announced(ONE))
        };
        assert!(has(&text.replace("SUM", one), "1.0.0"), "{text}");
        assert!(!has(&text.replace("SUM", two), "1.0.0"), "{text}");
        // One that is not understood is another one, and so is another version.
        assert!(!has(&text.replace("SUM", "md5:0"), "1.0.0"), "{text}");
        assert!(!has(&text.replace("SUM", one), "1.0.1"), "{text}");
    }
    // The oldest layout of Cargo.lock.
    let source = "registry+https://github.com/rust-lang/crates.io-index";
    let old = |sum: &str| {
        let package =
            format!("[[package]]\nname = \"left\"\nversion = \"1.0.0\"\nsource = \"{source}\"\n");
        let text = format!("{package}[metadata]\n\"checksum left 1.0.0 ({source})\" = \"{sum}\"\n");
        committed(Cargo, &text).has(Ecosystem::CratesIo, "left", "1.0.0", &announced(ONE))
    };
    assert!(old(ONE) && !old(TWO));
}

#[test]
fn a_committed_version_without_a_checksum_counts_by_its_version() {
    let announced = Checksum::sha256(ONE).unwrap();
    let python = committed(Requirements, "Left_Pad==1.0\nloose>=1.0\n");
    let has = |name, version| python.has(Ecosystem::PyPi, name, version, &announced);
    assert!(has("left-pad", "1.0") && has("left.pad", "1.0.0"));
    assert!(!has("left-pad", "1.0.1") && !has("loose", "1.0"));
    assert!(!python.has(Ecosystem::Npm, "left-pad", "1.0", &announced));
    // Yarn 2 and later write the checksum of an archive of their own.
    let berry = "__metadata:\n  version: 8\n\n\"left@npm:^1.0.0\":\n  version: 1.0.0\n  resolution: \"left@npm:1.0.0\"\n  checksum: 10c0/0123\n";
    assert!(committed(Yarn, berry).has(Ecosystem::Npm, "left", "1.0.0", &announced));
    // Before 1.10, Yarn wrote a SHA-1, which says nothing of the SHA-256 announced now.
    let old = "# yarn lockfile v1\n\nleft@^1.0.0:\n  version \"1.0.0\"\n  resolved \"https://registry.yarnpkg.com/left/-/left-1.0.0.tgz#SUM\"\n".replace("SUM", &ONE[..40]);
    let old = committed(Yarn, &old);
    assert!(!old.has(Ecosystem::Npm, "left", "1.0.0", &announced));
    let sha1 = Checksum::sha1(&ONE[..40]).unwrap();
    assert!(old.has(Ecosystem::Npm, "left", "1.0.0", &sha1));
    // What does not come from a registry is another package.
    let git = r#"{"lockfileVersion": 3, "packages": {"node_modules/left": {"version": "1.0.0", "resolved": "git+ssh://git@github.com/a/left.git#0"}}}"#;
    assert!(!committed(Npm, git).has(Ecosystem::Npm, "left", "1.0.0", &announced));
}

/// What is there and says nothing that is understood is not the same as nothing there.
#[test]
fn a_checksum_that_is_there_and_not_understood_does_not_count_by_the_version() {
    let announced = Checksum::sha256(ONE).unwrap();
    let has = |kind: LockfileKind, text: &str| {
        committed(kind, text).has(kind.ecosystem(), "left", "1.0.0", &announced)
    };
    let odd = ["5", "[1]", "{ a = 1 }"];
    for (kind, text, _) in with_checksum() {
        // As an object, a list or a number, in the way each file writes one.
        for odd in odd {
            let odd = match kind {
                Npm => odd.replace(" a = ", "\"a\": "),
                Pnpm => odd.replace(" =", ":"),
                _ => odd.to_owned(),
            };
            let quoted = text
                .replace("\"sha256:SUM\"", &odd)
                .replace("\"SUM\"", &odd);
            let text = quoted.replace("SUM", &odd);
            assert!(!has(kind, &text), "{text}");
        }
        let long = read(kind, text.replace("SUM", &"0".repeat(600)).as_bytes()).unwrap();
        let kept = long.packages.iter().flat_map(|p| &p.checksums);
        assert!(kept.clone().count() > 0 && kept.clone().all(|c| c.len() <= LONGEST_CHECKSUM));
        if kind != Requirements {
            assert!(!has(
                kind,
                &text.replace("SUM", &format!("{ONE}{}", "0".repeat(600)))
            ));
        }
    }
    let in_uv = |files: &str| {
        format!("version = 1\n[[package]]\nname = \"left\"\nversion = \"1.0.0\"\nsource = {{ registry = \"x\" }}\n{files}\n")
    };
    let in_poetry = |files: &str| {
        format!("[[package]]\nname = \"left\"\nversion = \"1.0.0\"\n[metadata]\nlock-version = \"1.1\"\n{files}\n")
    };
    let source = "registry+https://github.com/rust-lang/crates.io-index";
    for (kind, text) in [
        // In the place of what has it.
        (Uv, in_uv("wheels = \"x\"")),
        (Uv, in_uv("wheels = [\"x\"]")),
        (Uv, in_uv("sdist = 1")),
        (Poetry, in_poetry("files = \"x\"")),
        (Poetry, in_poetry("files = { left = \"x\" }")),
        (Poetry, in_poetry("files = { left = [1] }")),
        (Pnpm, "lockfileVersion: '9.0'\npackages:\n  left@1.0.0:\n    resolution: x\n".into()),
        (Yarn, "# yarn lockfile v1\n\nleft@^1.0.0:\n  version \"1.0.0\"\n  integrity:\n    a \"1\"\n".into()),
        (Requirements, "left==1.0.0 --hash\n".into()),
        (Cargo, format!("[[package]]\nname = \"left\"\nversion = \"1.0.0\"\nsource = \"{source}\"\n[metadata]\n\"checksum left 1.0.0 ({source})\" = 1\n")),
    ] {
        assert!(!has(kind, &text), "{text}");
    }
    // With none there at all, the version counts.
    assert!(has(Uv, &in_uv("")) && has(Poetry, &in_poetry("files = { other = [1] }")));
}

#[test]
fn a_hash_with_nothing_after_it_is_kept_once() {
    let announced = Checksum::sha256(ONE).unwrap();
    for empty in ["--hash".repeat(10_000), "--hash= ".repeat(10_000)] {
        let line = format!("left==1.0.0 {empty}");
        let kept = read(Requirements, line.as_bytes()).unwrap();
        assert_eq!(kept.packages[0].checksums, [""]);
        let has = |text: &str| {
            let committed = committed(Requirements, text);
            committed.has(Ecosystem::PyPi, "left", "1.0.0", &announced)
        };
        assert!(!has(&line) && has(&format!("{line} --hash=sha256:{ONE}")));
    }
}

/// npm can write one of each kind, and more than one of a kind.
#[test]
fn several_checksums_in_one_text_are_read() {
    let kinds = [("sha1", 28), ("sha256", 44), ("sha384", 64), ("sha512", 88)];
    let long = kinds
        .map(|(kind, length)| format!("{kind}-{}", "A".repeat(length)))
        .join(" ");
    let text = |sum: &str| with_checksum()[0].1.replace("SUM", sum);
    let both = format!("{long} {long}");
    for sum in [&long, &both] {
        let kept = read(Npm, text(sum).as_bytes()).unwrap();
        assert_eq!(kept.packages[0].checksums, [sum.as_str()]);
    }
}

#[test]
fn the_checksums_of_all_versions_have_one_limit() {
    let versions: String = (0..500)
        .map(|n| format!("[[package]]\nname = \"left\"\nversion = \"1.0.{n}\"\n"))
        .collect();
    let files = "{hash = \"0\"},".repeat(500);
    let text = format!(
        "{versions}[metadata]\nlock-version = \"1.1\"\n[metadata.files]\nleft = [{files}]\n"
    );
    assert_eq!(refused(Poetry, &text), Unread::TooMany);
}

#[test]
fn a_folder_name_over_its_limits_is_refused() {
    let read = |folder: &str| {
        let text = format!(r#"{{"lockfileVersion": 3, "packages": {{"{folder}": {{}}}}}}"#);
        read(Npm, text.as_bytes()).map(|c| c.packages.len())
    };
    let deep = |levels: usize| vec!["a"; levels].join("/");
    assert_eq!(read(&deep(32)), Ok(0));
    assert_eq!(read(&deep(33)), Err(Unread::TooMany));
    assert_eq!(read(&"a".repeat(1024)), Ok(0));
    assert_eq!(read(&"a".repeat(1025)), Err(Unread::TooMany));
}

#[test]
fn a_file_with_too_many_checksums_apart_is_refused() {
    let packages = "[[package]]\nname = \"left\"\nversion = \"1.0.0\"\n".repeat(1_000);
    let apart = |n: usize| (0..n).map(|n| format!("f{n} = []\n")).collect::<String>();
    let cargo = |n| format!("{packages}[metadata]\n{}", apart(n));
    let poetry = |n| {
        format!(
            "{packages}[metadata]\nlock-version = \"1.1\"\n[metadata.files]\n{}",
            apart(n)
        )
    };
    assert!(read(Cargo, cargo(1_000).as_bytes()).is_ok());
    assert!(read(Poetry, poetry(1_000).as_bytes()).is_ok());
    // What they are is not looked at: of these lists none is a checksum's place.
    assert_eq!(refused(Cargo, &cargo(100_001)), Unread::TooMany);
    assert_eq!(refused(Poetry, &poetry(100_000)), Unread::TooMany);
}
