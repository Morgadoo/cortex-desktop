//! Whether `curl` or `wget` sends something. A line whose text is what the shell runs is read word
//! by word: a program counts where a command starts, or where another program may run it, and its
//! options count as the program itself reads them. Any other line is not interpreted ([`made`]).
//!
//! This helps with the ordinary case and is no barrier: a script, another program or a name that
//! is built at run time sends without it. The permission for the network and isolation hold then.

mod made;
mod options;
mod shell;

use crate::read_only::Word;
use options::Program;

/// What has no option to run anything, besides what [`read_only`](crate::read_only) knows to only
/// read. Everything else may run a program that an option, a setting or a file names.
const INERT: &[&str] = &[
    "printf", "mkdir", "touch", "cp", "mv", "rm", "chmod", "test", "[", "for", "case", "select",
];

/// Words after which a command starts.
const KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "do", "while", "until", "!", "{", "}", "time", "done", "fi",
    "esac",
];

/// What runs a text, or gives a command words or a name that stand elsewhere.
const MAKERS: &[&str] = &[
    "sh", "bash", "dash", "zsh", "ksh", "ash", "eval", "source", "alias", "function", "xargs",
];

/// Whether a `curl` or `wget` in `text` sends more than the address it asks for.
pub(super) fn sends(text: &str) -> bool {
    let Some(lines) = shell::commands(text) else {
        return made::sends(text);
    };
    let commands: Vec<Command> = lines.iter().map(|words| Command::of(words)).collect();
    if commands.iter().any(Command::makes) {
        return made::sends(text);
    }
    commands.iter().any(Command::sends) || commands.iter().any(Command::may_run) && anywhere(text)
}

struct Command<'a> {
    /// Whether a variable is set for it.
    assigned: bool,
    /// The program and its arguments; empty for assignments alone.
    argv: &'a [Word],
}

impl<'a> Command<'a> {
    fn of(words: &'a [Word]) -> Self {
        let mut assigned = false;
        let mut argv = words;
        while let Some((word, rest)) = argv.split_first() {
            let assigns = is_assignment(&word.text);
            if !assigns && !KEYWORDS.contains(&word.text.as_str()) {
                break;
            }
            assigned |= assigns;
            argv = rest;
        }
        Self { assigned, argv }
    }

    /// Whether what runs is not the text that stands here.
    fn makes(&self) -> bool {
        let makes = |word: &Word| MAKERS.contains(&name(&word.text).as_str());
        self.argv.first().is_some_and(|program| program.text == ".") || self.argv.iter().any(makes)
    }

    fn program(&self) -> Option<&'static Program> {
        Program::named(&name(&self.argv.first()?.text))
    }

    /// Whether it can run no other program. A variable set for it alone can name one.
    fn inert(&self) -> bool {
        self.argv.first().is_none_or(|program| {
            !self.assigned
                && (INERT.contains(&program.text.as_str()) || crate::read_only::reads(self.argv))
        })
    }

    /// Whether it may run another program, `curl` or `wget` among them: then the text of one counts
    /// wherever it stands, as a file or a variable can carry it here.
    fn may_run(&self) -> bool {
        self.program().is_none() && !self.inert()
    }

    fn sends(&self) -> bool {
        let words: Vec<&str> = self.argv.iter().map(|word| word.text.as_str()).collect();
        if let Some(program) = self.program() {
            return program.sends(&words[1..]);
        }
        // It may run one of its arguments with those after it, or an argument that is a command.
        let runs = |word: &&str| word.contains(char::is_whitespace) && anywhere(word);
        self.may_run() && (names_one_that_sends(&words, name) || words[1..].iter().any(runs))
    }
}

/// Whether `word` gives a value to a variable.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        let name = name.strip_suffix('+').unwrap_or(name);
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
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
    for end in ["&&", "|", "; ", "& ", "\\n"] {
        plain = plain.replace(end, " ; ");
    }
    let between = ['\'', '"', '`', '(', ')', '[', ']', '{', '}', ',', '\\'];
    let plain = plain.replace(between, " ");
    let words: Vec<&str> = plain.split_whitespace().collect();
    let ends = |word: &str| name(word.rsplit(['=', ';', '&', '!']).next().unwrap_or(word));
    let mut commands = words.split(|word| *word == ";");
    commands.any(|words| names_one_that_sends(words, ends))
}

/// Whether one of the programs, where `name` finds it in `words`, sends with the words after it.
fn names_one_that_sends(words: &[&str], name: impl Fn(&str) -> String + Copy) -> bool {
    let mut programs = Program::ALL.iter();
    programs.any(|program| program.sends_where_named(words, name))
}
