//! Whether `curl` or `wget` sends something. A program counts where a command starts, or where
//! another program may run it; its options count as the program itself reads them. What cannot be
//! told from the text counts as sending.

mod options;
mod shell;

use options::Program;

/// Programs that do not run what their arguments say.
const INERT: &[&str] = &[
    "echo", "printf", "grep", "egrep", "fgrep", "rg", "man", "cat", "ls", "head", "tail", "wc",
    "cut", "tr", "sort", "uniq", "diff", "which", "type", "whereis", "stat", "file", "tree",
    "test", "[", "cd", "mkdir", "touch", "rm", "cp", "mv", "chmod", "for", "case", "select", "tee",
];

/// Git's subcommands of which the same is true.
const GIT_INERT: &[&str] = &[
    "add", "branch", "checkout", "commit", "diff", "grep", "log", "show", "stash", "status", "tag",
];

/// Programs that run text, which can come from anywhere in the command.
const INTERPRETERS: &[&str] = &[
    "sh",
    "bash",
    "dash",
    "zsh",
    "fish",
    "ksh",
    "ash",
    "python",
    "pypy",
    "node",
    "deno",
    "bun",
    "perl",
    "ruby",
    "php",
    "lua",
    "eval",
    "source",
    "parallel",
    "powershell",
    "pwsh",
    "cmd",
    "ssh",
];

/// Words after which a command starts.
const KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "do", "while", "until", "!", "{", "}", "time",
];

/// Whether a `curl` or `wget` in `text` sends more than the address it asks for.
pub(super) fn sends(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if !lower.contains("curl") && !lower.contains("wget") {
        // A name in pieces (`c"ur"l`) is one word once the quotes are gone.
        if !text.contains(['\'', '"', '\\']) {
            return false;
        }
    }
    let Some(commands) = shell::commands(text) else {
        return true;
    };
    let commands: Vec<Command> = commands.iter().map(|words| Command::of(words)).collect();
    commands.iter().any(Command::sends)
        || commands.iter().any(|c| c.runs_text(text)) && anywhere(text)
        || commands.iter().any(Command::is_given_options) && {
            let given: Vec<&str> = commands.iter().flat_map(Command::gives).collect();
            Program::ALL.iter().any(|program| program.sends(&given))
        }
}

struct Command<'a> {
    /// The values of the assignments before it.
    assigned: Vec<&'a str>,
    /// Its own name, without the folder; empty for assignments alone.
    name: String,
    program: &'a str,
    args: Vec<&'a str>,
}

impl<'a> Command<'a> {
    fn of(words: &'a [String]) -> Self {
        let mut words = words.iter().map(String::as_str).peekable();
        let mut assigned = Vec::new();
        while let Some(word) = words.peek() {
            if let Some(value) = assignment(word) {
                assigned.push(value);
            } else if !KEYWORDS.contains(word) {
                break;
            }
            words.next();
        }
        let program = words.next().unwrap_or_default();
        Self {
            assigned,
            name: name(program),
            program,
            args: words.collect(),
        }
    }

    fn inert(&self) -> bool {
        INERT.contains(&self.name.as_str())
            || self.name == "git" && self.args.first().is_some_and(|sub| GIT_INERT.contains(sub))
    }

    fn sends(&self) -> bool {
        if let Some(program) = Program::named(&self.name) {
            return program.sends(&self.args);
        }
        if self.inert() {
            return false;
        }
        // It may run one of its arguments with those after it, or an argument that is a command.
        let mut after = 0..self.args.len();
        after.any(|at| {
            let (word, rest) = (self.args[at], &self.args[at + 1..]);
            Program::named(&name(word)).is_some_and(|program| program.sends(rest))
                || word.contains(char::is_whitespace) && anywhere(word)
        })
    }

    /// Whether it may run text that stands elsewhere in the command: by its name, as an argument
    /// of another program, as a variable, or as a file that the command wrote.
    fn runs_text(&self, text: &str) -> bool {
        let interprets = |word: &str| {
            let name = name(word);
            let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
            INTERPRETERS.contains(&name)
        };
        self.program == "."
            || interprets(self.program)
            || !self.inert() && self.args.iter().any(|word| interprets(word))
            || self.program.starts_with('$')
            || self.program.contains('/') && self.is_unknown() && text.contains('>')
    }

    fn is_unknown(&self) -> bool {
        Program::named(&self.name).is_none() && !self.inert()
    }

    /// Whether `curl` or `wget` may get options here that stand elsewhere: from a variable, from
    /// the arguments of a function or from what `xargs` reads.
    fn is_given_options(&self) -> bool {
        let named = |word: &&str| Program::named(&name(word)).is_some();
        match Program::named(&self.name) {
            Some(_) => self.args.iter().any(|word| word.starts_with('$')),
            None => {
                self.program.starts_with('$') || self.name == "xargs" && self.args.iter().any(named)
            }
        }
    }

    /// The words that another command here may get as its options.
    fn gives(&self) -> impl Iterator<Item = &str> {
        let printed = matches!(self.name.as_str(), "echo" | "printf");
        // `A=(-F x)` leaves a command that starts with its first option.
        let listed = self.program.starts_with('-').then_some(self.program);
        let args = self
            .args
            .iter()
            .filter(move |_| printed || self.is_unknown());
        // `export A='-F x'` gives a value too.
        let args = args.map(|word| assignment(word).unwrap_or(word));
        let all = self.assigned.iter().copied().chain(args).chain(listed);
        let mut all: Vec<&str> = all.flat_map(str::split_whitespace).collect();
        if listed.is_some() {
            all.rotate_right(1);
        }
        all.into_iter()
    }
}

/// The value, where `word` gives one to a variable.
fn assignment(word: &str) -> Option<&str> {
    let (name, value) = word.split_once('=')?;
    let name = name.strip_suffix('+').unwrap_or(name);
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
    (!name.is_empty() && name.chars().all(plain)).then_some(value)
}

/// A program's name without its folder, its case and `.exe`.
fn name(word: &str) -> String {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let name = name.to_ascii_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_owned()
}

/// Whether `text`, in whatever language, names one of the programs with an option that sends.
fn anywhere(text: &str) -> bool {
    let mut plain = String::new();
    for line in text.lines() {
        // A list that goes on in the next line is one command.
        let line = line.trim_end();
        plain.push_str(line);
        let goes_on = line.ends_with([',', '[', '(', '\\']);
        plain.push_str([" ; ", " "][usize::from(goes_on)]);
    }
    for end in ["&&", "|", "; ", "& "] {
        plain = plain.replace(end, " ; ");
    }
    let between = ['\'', '"', '`', '(', ')', '[', ']', '{', '}', ',', '\\'];
    let plain = plain.replace(between, " ");
    let words: Vec<&str> = plain.split_whitespace().collect();
    words.iter().enumerate().any(|(at, word)| {
        let word = word.rsplit('=').next().unwrap_or(word);
        let rest = words[at + 1..].split(|w| *w == ";").next();
        Program::named(&name(word)).is_some_and(|p| p.sends(rest.unwrap_or_default()))
    })
}
