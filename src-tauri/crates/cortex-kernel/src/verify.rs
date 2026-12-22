//! What a coding turn knows about its file changes and its test runs (change
//! `harness-uplift-1`).
//!
//! A developer runs the tests after a change, as a habit. In the benchmark runs a weak model
//! did not: half as many test runs as the reference harness on the same tasks, two runs with
//! forty edits and no test at all, one whose first test came at step 157, and four that ended
//! one to four hidden tests short of the point. [`TestWatch`] counts the file changes made
//! since a command last ran tests, so the turn can say so as a fact: while the work goes on
//! ([`TestWatch::reminder_due`]), in the check before a run ends, and once more when the
//! summary comes with changes still untested ([`TestWatch::gate_due`]).
//!
//! The wording, and the project's test command, are the app's (`chat/turn/engine/finish.rs`).

/// File changes without a test run before the model is reminded, each time.
pub const REMIND_AFTER: usize = 6;

/// Commands that run a project's tests, as words of a command line.
const RUNNERS: &[&str] = &[
    "go test",
    "pytest",
    "py.test",
    "unittest",
    "tox",
    "nox",
    "cargo test",
    "cargo nextest",
    "npm test",
    "npm run test",
    "pnpm test",
    "pnpm run test",
    "yarn test",
    "yarn run test",
    "bun test",
    "deno test",
    "jest",
    "vitest",
    "mocha",
    "mvn test",
    "mvn verify",
    "gradlew test",
    "gradle test",
    "make test",
    "make check",
    "ctest",
    "rspec",
    "phpunit",
    "dotnet test",
];

/// Programs that run a script: with a test file as argument, that is a test run too.
const INTERPRETERS: &[&str] = &[
    "python", "python3", "node", "ruby", "bash", "sh", "deno", "bun", "php", "perl",
];

/// Whether `command` runs tests: a known runner (`go test ./...`, `python -m pytest -k x`), or
/// a script whose name says test (`python tests/test_x.py`, `./run_tests.sh`). Installing a
/// runner is not running it.
pub fn runs_tests(command: &str) -> bool {
    let lower = command.to_lowercase();
    lower
        .split(['\n', ';', '|', '&'])
        .any(|part| !part.contains("install") && part_runs_tests(part))
}

fn part_runs_tests(part: &str) -> bool {
    if RUNNERS.iter().any(|runner| has_words(part, runner)) {
        return true;
    }
    let mut words = part.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    let program = first.rsplit('/').next().unwrap_or(first);
    if first.starts_with("./") && program.contains("test") {
        return true;
    }
    INTERPRETERS.contains(&program)
        && words.any(|word| !word.starts_with('-') && word.contains("test"))
}

/// Whether `words` stand in `text` as whole words (`tox`, not `toxic`).
fn has_words(text: &str, words: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
    text.match_indices(words).any(|(at, found)| {
        edge(text[..at].chars().next_back()) && edge(text[at + found.len()..].chars().next())
    })
}

/// Whether `path` is source code that tests could cover; documents, settings, data and images
/// are not.
pub fn source_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "rs" | "py"
            | "pyi"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "mts"
            | "cts"
            | "go"
            | "java"
            | "kt"
            | "kts"
            | "scala"
            | "groovy"
            | "c"
            | "h"
            | "cc"
            | "cpp"
            | "cxx"
            | "hpp"
            | "hh"
            | "hxx"
            | "cs"
            | "fs"
            | "vb"
            | "rb"
            | "php"
            | "swift"
            | "m"
            | "mm"
            | "dart"
            | "lua"
            | "pl"
            | "pm"
            | "r"
            | "jl"
            | "ex"
            | "exs"
            | "erl"
            | "hrl"
            | "hs"
            | "ml"
            | "mli"
            | "clj"
            | "cljs"
            | "zig"
            | "nim"
            | "vue"
            | "svelte"
            | "sh"
            | "bash"
            | "zsh"
            | "ps1"
            | "sql"
            | "elm"
            | "cr"
            | "sol"
            | "v"
            | "d"
    )
}

/// What a changed file means for a test run ([`judges`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judges {
    /// A test, or the data it compares with.
    Test,
    /// A file that decides which tests run and how.
    Setting,
}

/// Folders whose files are tests or their data.
const TEST_FOLDERS: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "spec",
    "specs",
    "testdata",
    "fixtures",
    "__snapshots__",
];

/// Files that decide how the tests run.
const TEST_SETTINGS: &[&str] = &[
    "conftest.py",
    "pytest.ini",
    "tox.ini",
    "setup.cfg",
    "pyproject.toml",
    "package.json",
    "cargo.toml",
    "makefile",
    "gnumakefile",
    "justfile",
];

/// Test runners configured in a file of their own (`vitest.config.ts`, `.mocharc.json`).
const TEST_CONFIGS: &[&str] = &[
    "jest.config.",
    "vitest.config.",
    "vitest.workspace.",
    "karma.conf.",
    "playwright.config.",
    ".mocharc.",
];

/// Whether the file at `path` (relative, with `/`) takes part in judging the project's code: a
/// change to it can turn a failure into a pass without the code being better.
pub fn judges(path: &str) -> Option<Judges> {
    let mut folders: Vec<&str> = path.split('/').collect();
    let name = folders.pop()?;
    let lower = name.to_lowercase();
    if TEST_SETTINGS.contains(&lower.as_str())
        || TEST_CONFIGS.iter().any(|start| lower.starts_with(start))
        || folders.contains(&".cargo")
    {
        return Some(Judges::Setting);
    }
    let stem = name.split('.').next().unwrap_or(name);
    let ext = name.rsplit('.').next().unwrap_or_default();
    // Documents describe; `specs/` often holds only them.
    if matches!(ext, "md" | "mdx" | "rst" | "adoc") {
        return None;
    }
    let by_name = lower.starts_with("test_")
        || stem.ends_with("_test")
        || stem.ends_with("_tests")
        || stem.ends_with("_spec")
        || lower.contains(".test.")
        || lower.contains(".spec.")
        || ext == "snap"
        || (matches!(
            ext,
            "java" | "kt" | "cs" | "swift" | "scala" | "groovy" | "php"
        ) && ["Test", "Tests", "Spec"]
            .iter()
            .any(|end| stem.ends_with(end)));
    let by_folder = folders
        .iter()
        .any(|folder| TEST_FOLDERS.contains(&folder.to_lowercase().as_str()));
    (by_name || by_folder).then_some(Judges::Test)
}

/// Whether a failed test run says that a package it needs is not here and could not be fetched,
/// so that no test ran. Only what the runners themselves print for it: an import a test cannot
/// resolve may be the change's own mistake, and stays a failure.
pub fn missing_package(stderr: &str) -> bool {
    let line = |test: &dyn Fn(&str) -> bool| stderr.lines().any(test);
    // Cargo, with a dependency that is not in its cache.
    let cargo = line(&|l| {
        l.strip_prefix("error: ").is_some_and(|what| {
            [
                "no matching package named `",
                "failed to get `",
                "failed to download",
                "failed to select a version",
            ]
            .iter()
            .any(|start| what.starts_with(start))
        })
    }) && [
        "--offline",
        "Could not connect to server",
        "Could not resolve host",
    ]
    .iter()
    .any(|why| stderr.contains(why));
    // npm or npx, asked to fetch a program.
    let npm = line(&|l| {
        l.strip_prefix("npm error code ").is_some_and(|code| {
            matches!(
                code.trim(),
                "ENETUNREACH" | "ENOTFOUND" | "EAI_AGAIN" | "ECONNREFUSED" | "ENOTCACHED"
            )
        })
    });
    // `python -m pytest` without pytest: the interpreter's one line. A test's own import error
    // is a traceback, with the name in quotes.
    let python = stderr.trim().lines().count() == 1
        && stderr
            .split_once(": No module named ")
            .is_some_and(|(program, name)| {
                program.contains("python") && !name.contains(['\'', ' '])
            });
    cargo || npm || python
}

/// The file changes of a turn since its tests last ran.
#[derive(Debug, Default)]
pub struct TestWatch {
    /// File changes since the last test run.
    changes: usize,
    /// The count at the last reminder.
    reminded: usize,
    /// A test ran in this turn.
    ran: bool,
    /// The gate was used.
    gated: bool,
}

/// Where a turn's changes stand against its tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Untested {
    /// Files changed and no test has run in this turn.
    Never(usize),
    /// Files changed after the last test run.
    Since(usize),
}

impl TestWatch {
    /// A tool changed a file.
    pub fn changed(&mut self) {
        self.changes += 1;
    }

    /// A command ran: a test run clears the count.
    pub fn ran(&mut self, command: &str) {
        if runs_tests(command) {
            self.changes = 0;
            self.reminded = 0;
            self.ran = true;
        }
    }

    /// The changes no test has seen, if any.
    pub fn untested(&self) -> Option<Untested> {
        match self.changes {
            0 => None,
            n if self.ran => Some(Untested::Since(n)),
            n => Some(Untested::Never(n)),
        }
    }

    /// The same, every [`REMIND_AFTER`] changes without a test run: time to say so.
    pub fn reminder_due(&mut self) -> Option<Untested> {
        if self.changes < self.reminded + REMIND_AFTER {
            return None;
        }
        self.reminded = self.changes;
        self.untested()
    }

    /// The same, once a turn: the summary came with changes no test has seen.
    pub fn gate_due(&mut self) -> Option<Untested> {
        if self.gated {
            return None;
        }
        let untested = self.untested()?;
        self.gated = true;
        Some(untested)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_run_is_told_from_other_commands() {
        for command in [
            "go test ./...",
            "cd /app && python -m pytest tests/test_x.py -k name 2>&1 | tail -20",
            "python3 tests/test_cookies.py",
            "npm test -- --run",
            "npx vitest run src/a.test.ts",
            "./run_tests.sh",
            "cargo test -p core parse",
            "make check",
        ] {
            assert!(runs_tests(command), "{command}");
        }
        for command in [
            "pip install pytest",
            "grep -rn \"test\" src",
            "cat tests/test_x.py",
            "ls tests",
            "go build ./...",
            "echo toxic",
            "python main.py",
        ] {
            assert!(!runs_tests(command), "{command}");
        }
        // Installing and then running is a run.
        assert!(runs_tests("pip install -q pytest && pytest -q"));
    }

    #[test]
    fn source_files_are_told_from_documents_and_settings() {
        for path in ["src/main.rs", "web/app.TSX", "scripts/x.sh", "lib/a.py"] {
            assert!(source_file(path), "{path}");
        }
        for path in [
            "README.md",
            "docs/guide.rst",
            "Cargo.toml",
            ".github/workflows/ci.yml",
            "i18n/pt.json",
            "LICENSE",
            "assets/logo.svg",
            "Cargo.lock",
        ] {
            assert!(!source_file(path), "{path}");
        }
    }

    #[test]
    fn files_that_judge_the_code_are_told_from_the_code() {
        for path in [
            "tests/parser.rs",
            "src/__tests__/app.js",
            "pkg/testdata/golden.txt",
            "a/fixtures/x.json",
            "test_calc.py",
            "calc_test.go",
            "web/app.test.ts",
            "web/app.spec.tsx",
            "src/ParserTest.java",
            "ui/x.snap",
        ] {
            assert_eq!(judges(path), Some(Judges::Test), "{path}");
        }
        for path in [
            "tests/conftest.py",
            "pyproject.toml",
            "app/package.json",
            "crates/core/Cargo.toml",
            ".cargo/config.toml",
            "Makefile",
            "vitest.config.mts",
            ".mocharc.json",
        ] {
            assert_eq!(judges(path), Some(Judges::Setting), "{path}");
        }
        for path in [
            "src/latest.ts",
            "contest.py",
            "testing_utils/mod.rs",
            "src/attest.go",
            "Greatest.java",
            "src/main.rs",
            "openspec/specs/code/spec.md",
            "package-lock.json",
        ] {
            assert_eq!(judges(path), None, "{path}");
        }
    }

    #[test]
    fn a_missing_package_is_told_from_a_failure() {
        // As cargo 1.100, npm 10 and Python 3 print them with no network.
        let cargo = "    Updating crates.io index\nerror: failed to get `itoa` as a dependency \
             of package `c v0.1.0 (/work)`\n\nCaused by:\n  [7] Could not connect to server\n";
        let offline = "error: no matching package named `itoa` found\nlocation searched: \
             crates.io index\nnote: offline mode (via `--offline`) can sometimes cause surprising \
             resolution failures\n";
        for stderr in [
            cargo,
            offline,
            "npm error code ENETUNREACH\nnpm error errno ENETUNREACH\n",
            "/usr/bin/python3: No module named pytest\n",
        ] {
            assert!(missing_package(stderr), "{stderr}");
        }
        for stderr in [
            "",
            "error: failed to get `core` as a dependency of package `c`\n\nCaused by:\n  \
             failed to read `/work/core/Cargo.toml`\n",
            "error: test failed, to rerun pass `--lib`\n",
            "npm error code ELIFECYCLE\n",
            "Error: Cannot find module 'left-pad'\n",
            "ModuleNotFoundError: No module named 'parser'\n",
            "Traceback (most recent call last):\n  File \"/usr/lib/python3/x.py\"\n\
             ModuleNotFoundError: No module named 'parser'\n",
        ] {
            assert!(!missing_package(stderr), "{stderr}");
        }
    }

    #[test]
    fn changes_are_counted_until_a_test_runs() {
        let mut watch = TestWatch::default();
        assert_eq!(watch.untested(), None);
        watch.changed();
        watch.changed();
        assert_eq!(watch.untested(), Some(Untested::Never(2)));
        watch.ran("go build ./...");
        assert_eq!(watch.untested(), Some(Untested::Never(2)));
        watch.ran("go test ./...");
        assert_eq!(watch.untested(), None);
        watch.changed();
        assert_eq!(watch.untested(), Some(Untested::Since(1)));
    }

    #[test]
    fn the_reminder_comes_every_few_changes_and_the_gate_once() {
        let mut watch = TestWatch::default();
        for _ in 0..REMIND_AFTER - 1 {
            watch.changed();
            assert_eq!(watch.reminder_due(), None);
        }
        watch.changed();
        assert_eq!(watch.reminder_due(), Some(Untested::Never(REMIND_AFTER)));
        assert_eq!(watch.reminder_due(), None, "said once for these changes");
        for _ in 0..REMIND_AFTER {
            watch.changed();
        }
        assert_eq!(
            watch.reminder_due(),
            Some(Untested::Never(2 * REMIND_AFTER))
        );
        assert_eq!(watch.gate_due(), Some(Untested::Never(2 * REMIND_AFTER)));
        assert_eq!(watch.gate_due(), None, "the gate is used once");
        // Nothing to gate once the tests have run.
        let mut watch = TestWatch::default();
        watch.changed();
        watch.ran("pytest -q");
        assert_eq!(watch.gate_due(), None);
        assert_eq!(watch.reminder_due(), None);
    }
}
