//! Shell commands that only read, which never need an approval card (change `dogfood-fixes-1`):
//! in the dogfood, 45 cards in a row asked about `grep`, `sed -n` and `git diff`.
//!
//! The check is an allowlist over a strict parse, never a denylist: a command reads only when
//! every word is known. It refuses anything it cannot see through: variables and command
//! substitution (`$`, backquotes), redirections other than to `/dev/null`, `;`, background `&`,
//! subshells and braces, assignments before a command (`PAGER=…`), and a program given by path.
//! Pipes and `&&`/`||` are allowed only between commands that are each read-only themselves.
//! Each program has its own rules: `find` without `-exec` or `-delete`, `sed` only printing
//! lines, `git` only its reading subcommands with no options before them (`git -c` can run a
//! program), `sort` without `-o`, `rg` without `--pre`. A pattern (`*`) that could become an option
//! or one file more is refused too: the names it stands for are whoever's made the files.
//!
//! Where a command runs on this computer rather than in a task's sandbox, [`confined`] also
//! checks that it names no path outside its folder: no absolute path, no `~`, no `..`. There
//! `git` does not count as reading: what it reads, a repository's settings, can name programs.
//! That is a check of the words alone: a name inside the folder can be a link that leads out of it.
//! Before such a command runs without a card, the app looks at each path of [`named_here`].

mod paths;
pub use paths::{named_here, Named};

/// Whether `command` only reads, as far as this parse can tell.
pub fn reads_only(command: &str) -> bool {
    words(command).is_some_and(|segments| segments.iter().all(|argv| reads(argv)))
}

/// Whether `command` only reads on this computer, by its words: none names a path outside the folder
/// it runs in, and none of its programs is `git`. Where the paths lead is for [`named_here`].
pub fn reads_only_here(command: &str) -> bool {
    words(command).is_some_and(|segments| {
        segments.iter().all(|argv| {
            let inside = argv[1..].iter().all(|word| confined(&word.text));
            reads(argv) && argv[0].text != "git" && inside
        })
    })
}

/// Whether a word names nothing outside the working folder: not absolute, not from the home
/// folder, never up a level. A flag's value (`--file=/etc/x`, `-f/etc/x`) is checked too.
pub fn confined(word: &str) -> bool {
    if word.starts_with('-') && !word.starts_with("--") && word.contains(['/', '\\', '~']) {
        return false;
    }
    let value = match word.split_once('=') {
        Some((flag, value)) if flag.starts_with('-') => value,
        _ => word,
    };
    !(value.starts_with('/')
        || value.starts_with('~')
        || value.starts_with('\\')
        || value.split(['/', '\\']).any(|part| part == ".."))
}

/// One word of a command.
#[derive(Default)]
pub(crate) struct Word {
    pub text: String,
    /// The shell replaces it by the names of files, where some match.
    pub pattern: bool,
}

/// A command split into its simple commands' words, with what the shell still does to each, or
/// `None` when anything in it is not plain.
pub(crate) fn words(command: &str) -> Option<Vec<Vec<Word>>> {
    let mut segments: Vec<Vec<Word>> = vec![Vec::new()];
    let mut word: Option<Word> = None;
    let mut chars = command.trim().chars().peekable();
    let end_word = |word: &mut Option<Word>, segments: &mut Vec<Vec<Word>>| {
        if let (Some(w), Some(last)) = (word.take(), segments.last_mut()) {
            last.push(w);
        }
    };
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => end_word(&mut word, &mut segments),
            '|' | '&' => {
                let fd_redirect = c == '&' && chars.peek() == Some(&'>');
                if fd_redirect {
                    return None;
                }
                let doubled = chars.peek() == Some(&c);
                if doubled {
                    chars.next();
                } else if c == '&' || chars.peek() == Some(&'&') {
                    // A lone `&` runs in the background; `|&` pipes standard error.
                    return None;
                }
                end_word(&mut word, &mut segments);
                if segments.last().is_none_or(Vec::is_empty) {
                    return None;
                }
                segments.push(Vec::new());
            }
            '>' => {
                // Only to /dev/null, or one stream into the other (`2>&1`), from fd 1 or 2.
                let fd = word.take();
                if !matches!(fd.as_ref().map(|w| w.text.as_str()), None | Some("1" | "2")) {
                    return None;
                }
                if chars.peek() == Some(&'>') {
                    return None;
                }
                if chars.peek() == Some(&'&') {
                    chars.next();
                    // `>&1x` is a file with that name.
                    let ends = |c: Option<&char>| c.is_none_or(|c| " \t|&>".contains(*c));
                    if !matches!(chars.next(), Some('1' | '2')) || !ends(chars.peek()) {
                        return None;
                    }
                } else {
                    while chars.peek() == Some(&' ') {
                        chars.next();
                    }
                    let target: String = chars.by_ref().take_while(|c| *c != ' ').collect();
                    if target != "/dev/null" {
                        return None;
                    }
                }
            }
            '\'' => {
                let w = &mut word.get_or_insert_default().text;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => w.push(c),
                    }
                }
            }
            '"' => {
                let w = &mut word.get_or_insert_default().text;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '$' | '`' => return None,
                        '\\' => match chars.next()? {
                            c @ ('"' | '\\' | '$' | '`') => w.push(c),
                            '\n' => return None,
                            c => {
                                w.push('\\');
                                w.push(c);
                            }
                        },
                        c => w.push(c),
                    }
                }
            }
            '\\' => match chars.next()? {
                '\n' | '\r' => return None,
                c => word.get_or_insert_default().text.push(c),
            },
            '#' if word.is_none() => return None,
            '$' | '`' | ';' | '\n' | '\r' | '(' | ')' | '{' | '}' | '<' => return None,
            c => {
                let w = word.get_or_insert_default();
                w.pattern |= matches!(c, '*' | '?' | '[' | '~');
                w.text.push(c);
            }
        }
    }
    end_word(&mut word, &mut segments);
    if segments.iter().any(Vec::is_empty) {
        return None;
    }
    Some(segments)
}

/// Programs that only read, whatever their arguments (within what the parse allows).
const PLAIN: &[&str] = &[
    "ls", "cat", "head", "wc", "pwd", "echo", "stat", "du", "nl", "cut", "tr", "diff", "cmp",
    "basename", "dirname", "realpath", "readlink", "which",
];

/// Git's subcommands that only read.
const GIT_READS: &[&str] = &[
    "status",
    "log",
    "diff",
    "show",
    "blame",
    "ls-files",
    "rev-parse",
    "shortlog",
    "describe",
    "grep",
    "branch",
];

/// Whether `args` has one of the long options `names`, or what may be short for it: GNU programs
/// and Git take any beginning of a name, `--comp` for `--compress-program`.
fn long_option(args: &[String], names: &[&str]) -> bool {
    args.iter().any(|a| {
        let name = a.split('=').next().unwrap_or_default();
        name.len() > 2 && name.starts_with("--") && names.iter().any(|n| n.starts_with(name))
    })
}

/// Whether `args` has one of `letters` as a short option, alone or together with others.
fn short_option(args: &[String], letters: &[char]) -> bool {
    args.iter()
        .any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(letters))
}

/// Whether one simple command reads only, whatever names its patterns stand for.
pub(crate) fn reads(argv: &[Word]) -> bool {
    let text: Vec<String> = argv.iter().map(|word| word.text.clone()).collect();
    let options = match text[0].as_str() {
        program if PLAIN.contains(&program) => return true,
        // A second file is the one it writes.
        "uniq" => return allowed(&text) && !argv.iter().any(|word| word.pattern),
        "git" | "rg" | "grep" | "egrep" | "fgrep" | "sort" => before_the_files(argv),
        _ => argv,
    };
    // The first word of `sed` that is no option is its script.
    let script = argv[1..].iter().find(|word| !word.text.starts_with('-'));
    let made_up = text[0] == "sed" && script.is_some_and(|word| word.pattern);
    allowed(&text) && !made_up && !options.iter().any(may_be_an_option)
}

/// The words of `argv` before the `--` after which there are only files. After an option it may be
/// that option's value instead.
fn before_the_files(argv: &[Word]) -> &[Word] {
    let end = argv.iter().position(|word| word.text == "--");
    let ends = |end: &usize| *end > 0 && !argv[end - 1].text.starts_with('-');
    &argv[..end.filter(ends).unwrap_or(argv.len())]
}

/// Whether a name that the pattern `word` stands for could be an option other than the one written.
/// After `--name=` only the value changes.
fn may_be_an_option(word: &Word) -> bool {
    let fixed = word.text.split(['*', '?', '[', '~']).next();
    let fixed = fixed.unwrap_or_default();
    let named = fixed.starts_with("--") && fixed.contains('=');
    word.pattern && word.text.starts_with(['-', '*', '?', '[']) && !named
}

/// Whether one simple command reads only, its words taken as they are written.
fn allowed(argv: &[String]) -> bool {
    let Some((program, args)) = argv.split_first() else {
        return false;
    };
    // A path (`./build.sh`, `/usr/bin/x`) or an assignment (`PAGER=x git log`) is not a program
    // of the list.
    if program.contains(['/', '\\', '=']) {
        return false;
    }
    let long = |names: &[&str]| long_option(args, names);
    let short = |letters: &[char]| short_option(args, letters);
    let positional = || args.iter().filter(|a| !a.starts_with('-')).count();
    match program.as_str() {
        p if PLAIN.contains(&p) => true,
        // Some systems have `ugrep` under these names, whose options run a program.
        "grep" | "egrep" | "fgrep" => !long(&["--filter", "--pager", "--view", "--save-config"]),
        "tail" => !long(&["--follow"]) && !short(&['f', 'F']),
        "file" => !long(&["--compile"]) && !short(&['C']),
        "tree" => !short(&['o', 'R']),
        "sort" => !long(&["--output", "--compress-program"]) && !short(&['o']),
        "uniq" => positional() <= 1,
        "cd" => positional() <= 1,
        "rg" => !args
            .iter()
            .any(|a| a.starts_with("--pre") || a.starts_with("--hostname-bin")),
        "find" => !args.iter().any(|a| {
            matches!(
                a.as_str(),
                "-exec"
                    | "-execdir"
                    | "-ok"
                    | "-okdir"
                    | "-delete"
                    | "-fprint"
                    | "-fprint0"
                    | "-fprintf"
                    | "-fls"
            )
        }),
        "sed" => sed_prints_only(args),
        "git" => git_reads_only(args),
        _ => false,
    }
}

/// `sed -n` with one script that only prints lines (`10,20p`, `/fn main/,$p`, joined by `;`),
/// and files: no `-i`, no `w` or `e` commands.
pub(crate) fn sed_prints_only(args: &[String]) -> bool {
    let mut quiet = false;
    let mut script = None;
    for arg in args {
        match arg.as_str() {
            "-n" | "--quiet" | "--silent" => quiet = true,
            "-E" | "-r" | "--regexp-extended" => {}
            a if a.starts_with('-') => return false,
            a if script.is_none() => script = Some(a),
            _ => {}
        }
    }
    quiet && script.is_some_and(|s| s.split(';').all(prints_a_range))
}

/// One address or two, each a line's number, `$` or `/a pattern/`, followed by `p` and no more.
fn prints_a_range(command: &str) -> bool {
    let Some(rest) = after_address(command.trim()) else {
        return false;
    };
    let rest = match rest.trim_start().strip_prefix(',') {
        Some(second) => after_address(second.trim_start()),
        None => Some(rest),
    };
    rest.is_some_and(|rest| rest.trim() == "p")
}

/// What follows the address that `text` starts with.
fn after_address(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_prefix('$') {
        return Some(rest);
    }
    if let Some(pattern) = text.strip_prefix('/') {
        // In brackets a `/` may be part of the pattern: where it ends is not told here.
        let end = pattern.find('/')?;
        let (pattern, rest) = (&pattern[..end], &pattern[end + 1..]);
        return (!pattern.contains(['\\', '[', '\n'])).then_some(rest);
    }
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    (rest.len() < text.len()).then_some(rest)
}

/// A reading subcommand first (no option before it: `git -c` can run a program), and none of the
/// options that write a file, open a pager or run an external diff.
fn git_reads_only(args: &[String]) -> bool {
    let Some((sub, rest)) = args.split_first() else {
        return false;
    };
    if !GIT_READS.contains(&sub.as_str()) {
        return false;
    }
    if long_option(rest, &["--output", "--ext-diff", "--open-files-in-pager"])
        || (sub == "grep" && short_option(rest, &['O']))
    {
        return false;
    }
    // `git branch` lists; with a name or `-d`, `-m`, `-c`… it changes branches.
    sub != "branch"
        || rest.iter().all(|a| {
            matches!(
                a.as_str(),
                "-a" | "-r"
                    | "-v"
                    | "-vv"
                    | "--all"
                    | "--remotes"
                    | "--list"
                    | "--show-current"
                    | "--verbose"
                    | "--no-color"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_reading_commands_read_only() {
        for command in [
            "grep -rn 'this.runs' webview/pages",
            "rg --line-number runs src",
            "ls -la",
            "cat src/main.rs",
            "head -n 40 README.md",
            "tail -n 20 log.txt",
            "wc -l a.ts b.ts",
            "sed -n '700,760p' webview/pages/app/pages/agents.ts",
            "sed -n 5p file; ",
            "cat *.md",
            "wc -l src/*.rs",
            "sort src/*.txt",
            "grep -n x src/*.rs",
            "find . -name '*'",
            "git diff -- *",
            "git diff HEAD~1 -- *.rs",
            "rg x -- *",
            "sort -- *",
            "sed -n 5p src/*.rs",
            "cat a 2>&1|head",
            "cat a >/dev/null 2>&1 && ls",
            "sed -n '/cfg(test)/,$p' src/a.rs",
            "sed -n '/^fn a/,/^}/p' src/a.rs | head",
            "git status --short",
            "git log --oneline -5",
            "git diff HEAD~1 -- src",
            "git show HEAD:README.md",
            "git branch -a",
            "git log -SOpen --oneline",
            "sort -rn --key=2 in",
            "tree -a -L 2 --noreport",
            "file --brief a",
            "tail --lines=5 log",
            "grep -rn --include=*.rs --files-with-matches x src",
            "find . -name '*.ts' -type f",
            "grep -rn foo src | head -20",
            "grep -c x a.txt && wc -l a.txt",
            "ls missing || echo none",
            "grep -rn foo . 2>/dev/null",
            "cat a 2>&1 | head",
            "grep \"a b\" 'c d'",
            "sort -u names.txt",
            "cd src && ls",
        ] {
            let ok = reads_only(command);
            // `sed -n 5p file; ` has a `;`, which is refused: listed here to pin that.
            assert_eq!(ok, !command.contains(';'), "{command}");
        }
    }

    /// What the shell puts in its place can be an option that runs a program.
    #[test]
    fn a_word_with_an_expansion_is_not_known() {
        for command in [
            "find . -exec$IFS curl x",
            "find . \"-exec$X\" curl x",
            "rg --pr$X ./evil x",
            "cat `ls`",
            "cat <(ls)",
            "sort {-o,out} in",
        ] {
            assert!(
                !reads_only(command) && !reads_only_here(command),
                "{command}"
            );
        }
        assert!(reads_only("find . -name '$IFS'"));
    }

    #[test]
    fn writers_and_runners_are_refused() {
        for command in [
            "rm -rf build",
            "npm test",
            "sed -i 's/a/b/' f",
            "sed -n 'w out' f",
            "sed -n '1e date' f",
            "sed -n '/a/w out' f",
            "sed -n '/a/,/b/w /tmp/p' f",
            "sed -n '/a/e date' f",
            "sed -n '/[/]w x/p' f",
            "sed -n '/a\\/w x/p' f",
            "sed -n '/a/p' -i f",
            "sed -n '/a/p w' f",
            "sed '/a/p' f",
            "sed 's/a/b/' f",
            "find . -name x -delete",
            "find . -exec rm {} \\;",
            "find . -execdir sh -c x ;",
            "sort -o out in",
            "sort in --output=out",
            "sort -uo out in",
            "uniq in out",
            "tail -f log",
            "tail -nf 10 log",
            "rg --pre ./evil x",
            "git commit -m x",
            "git push",
            "git -c core.pager=evil log",
            "git -C .. status",
            "git diff --output=x",
            "git diff --ext-diff",
            "git grep -O x",
            "git branch new-branch",
            "git branch -D main",
            "awk '{print > \"f\"}' a",
            "xargs rm",
            "tree -o out",
            "tree -ao out",
            "tree -R -L 1",
            "file -C",
            "file -bC",
            "file --comp",
            // The beginning of an option's name is that option.
            "sort --comp=./x in",
            "sort --out=out in",
            "tail --fol log",
            "rg --hostname-bin=./x --hyperlink-format=default x",
            "grep --filter='*:./x' x",
            // A file can be called `-oa`, and two files are not one.
            "sort *",
            "sort ?oa",
            "sort --out*=a",
            "sort --output=*",
            "rg --pre=* x",
            "sort [-]oa",
            "sort ''*",
            "sort -T -- *",
            "sort * -- a",
            "git grep -e -- *",
            "find -- *",
            "uniq -- *",
            "sed -n 5p *",
            "sed -n /a*/p f",
            "find -del*",
            "find . *",
            "git diff *",
            "uniq a*",
            "sed -n 5p*",
            "rg x *",
            "git diff --outp=x",
            "git log --ext",
            "git grep -nO./x x",
        ] {
            assert!(!reads_only(command), "{command}");
        }
    }

    #[test]
    fn shell_tricks_are_refused() {
        for command in [
            "cat a > b",
            "cat a >> b",
            "cat a >b",
            "echo x > /dev/nullx",
            "cat < /etc/passwd",
            "ls; rm -rf /",
            "ls && rm -rf /",
            "ls || rm x",
            "ls | sh",
            "grep x | xargs rm",
            "cat a | tee b",
            "ls &",
            "ls & rm x",
            "ls |& cat",
            "ls &> /dev/null",
            "echo $(rm x)",
            "echo `rm x`",
            "echo \"$(rm x)\"",
            "echo \"`rm x`\"",
            "echo $HOME",
            "cat ${FILE}",
            "(rm x)",
            "{ rm x; }",
            "PAGER=evil git log",
            "./ls",
            "/bin/rm x",
            "ls\nrm x",
            "ls \\\nrm",
            "echo 'unterminated",
            "echo \"unterminated",
            "# ls",
            "ls |",
            "| ls",
            "ls && && ls",
            "",
            "3>/dev/null ls",
            "ls 2>out",
            "echo x >&1a/hooks/b",
            "echo x 2>&1a",
            "echo x >&1'a'",
            "echo x >&1-",
        ] {
            assert!(!reads_only(command), "{command:?}");
        }
    }

    #[test]
    fn quoting_is_read_as_the_shell_reads_it() {
        // An operator inside quotes is text, not an operator.
        assert!(reads_only("grep 'a; rm -rf /' src"));
        assert!(reads_only("grep \"a && b | c > d\" src"));
        assert!(reads_only("grep a\\;b src"));
        // But a program name in quotes is still the program.
        assert!(!reads_only("'rm' x"));
        assert!(reads_only("'ls' -la"));
    }

    #[test]
    fn on_this_computer_paths_stay_in_the_folder() {
        assert!(reads_only_here("grep -rn x src"));
        assert!(reads_only_here("cat ./README.md"));
        assert!(reads_only_here("grep -rn x . 2>/dev/null"));
        for command in [
            "cat /etc/passwd",
            "cat ~/.ssh/id_ed25519",
            "cat ../secret",
            "cat src/../../x",
            "grep --file=/etc/shadow x",
            "ls ..",
            "cd .. && ls",
            "grep -f/etc/hosts x",
            "grep -f../list x",
            // A repository's own settings can name programs.
            "git status --short",
            "cd notes && git diff",
            "ls | git grep x",
        ] {
            assert!(
                reads_only(command) && !reads_only_here(command),
                "{command}"
            );
        }
    }
}
