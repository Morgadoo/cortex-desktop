//! What of a command's text the shell runs, and its words. A comment is left out only where the
//! shell takes it for one, and the data of a heredoc only where `cat` copies it. Wherever that is
//! not certain the text stays: to read too much can bring a card, to read too little hides one.

/// What the rules read of a command.
pub(super) struct Executed {
    /// All of it.
    pub text: String,
    /// The same in the parts whose quotes pair by themselves: what the shell reads first, then the
    /// data that another program may run, and again what this reading may have parted wrongly.
    pub parts: Vec<String>,
}

impl Executed {
    /// A program in another language, whose comments the shell knows nothing of.
    pub fn by_another_program(text: &str) -> Self {
        let mut parts = vec![text.to_string()];
        if text.contains('#') {
            parts.extend(text.lines().map(str::to_string));
        }
        Self {
            text: text.into(),
            parts,
        }
    }
}

pub(super) fn executed(text: &str) -> Executed {
    let mut read = Reader::read(text);
    if let ([data], true) = (&read.data[..], only_a_shell(&read.shell)) {
        // All that runs is the data, so a shell reads it as it reads a command.
        let inner = Reader::read(data);
        read.text = read.shell.clone() + &inner.text;
        read.shell += &inner.shell;
        (read.data, read.rest) = (inner.data, inner.rest);
    }
    let mut parts = vec![read.shell];
    for data in read.data {
        let quotes = |line: &str| {
            ['\'', '"']
                .iter()
                .any(|q| line.matches(*q).count() % 2 == 1)
        };
        if data.contains('#') || data.lines().any(quotes) {
            // As a shell would run it, and line by line: a quote in a comment pairs with none, and
            // one in another language may not pair as here.
            parts.push(Reader::read(data).text);
            parts.extend(data.lines().filter(|l| !is_comment(l)).map(str::to_string));
        } else {
            parts.push(data.into());
        }
    }
    if read.rest.contains('#') {
        parts.extend(read.rest.lines().map(str::to_string));
    }
    Executed {
        text: read.text,
        parts,
    }
}

/// Whether `command` is a shell with its data, whose end is in quotes, and nothing else.
fn only_a_shell(command: &str) -> bool {
    let (shell, end) = command.split_once("<<").unwrap_or_default();
    let end = end.trim();
    matches!(shell.trim(), "bash" | "bash -s" | "sh" | "sh -s")
        && end.starts_with(['\'', '"'])
        && !end.contains(|c: char| c.is_whitespace() || ";|&<>()".contains(c))
}

/// Whether a line of data is a comment in whatever language runs it. A shell still fills in a
/// substitution there before the program gets it.
fn is_comment(line: &str) -> bool {
    !cfg!(windows) && line.trim_start().starts_with("# ") && !line.contains(['$', '`', '\\'])
}

/// What the text being read is in, besides the command line itself.
#[derive(Clone, Copy, PartialEq)]
enum In {
    Quotes,
    /// `( … )`, after which a comment can start.
    Group,
    /// `$( … )` and `<( … )`, which are a part of a word.
    Substitution,
    Braces,
    Backquotes,
}

struct Heredoc {
    end: String,
    tabs: bool,
    quoted: bool,
}

/// Substitutions and quotes in one another that are followed.
const MOST_INSIDE: usize = 64;

/// Words after which what `cat` prints may go to another program, besides a `{` or a `(`.
const ELSEWHERE: &[&str] = &[
    "if", "elif", "then", "else", "while", "until", "do", "in", "exec", "coproc", "alias", "mkfifo",
];

struct Reader<'a> {
    rest: &'a str,
    /// Whether a `case` may be there, whose patterns end in a `)`.
    cases: bool,
    /// A line so far has one of [`ELSEWHERE`] or opened a group.
    grouped: bool,
    text: String,
    /// `text` without the data of heredocs.
    shell: String,
    data: Vec<&'a str>,
    inside: Vec<In>,
    /// Those whose data starts in the next line.
    heredocs: Vec<Heredoc>,
    /// Where the line being read starts in `shell`.
    line: usize,
}

impl<'a> Reader<'a> {
    /// `text` read to its end, or to `rest`, from where on it stays as it is.
    fn read(text: &'a str) -> Self {
        let mut reader = Reader {
            rest: text,
            cases: text.contains("esac"),
            grouped: false,
            text: String::new(),
            shell: String::new(),
            data: Vec::new(),
            inside: Vec::new(),
            heredocs: Vec::new(),
            line: 0,
        };
        if reader.follow().is_none() {
            reader.text.push_str(reader.rest);
            reader.shell.push_str(reader.rest);
        }
        reader
    }

    fn keep(&mut self, bytes: usize) {
        let (kept, rest) = self.rest.split_at(bytes);
        self.text.push_str(kept);
        self.shell.push_str(kept);
        self.rest = rest;
    }

    /// `None` where shells differ or this reading does not follow them.
    fn follow(&mut self) -> Option<()> {
        // Whether a word can start here, and with it a comment.
        let mut starts = true;
        while let Some(c) = self.rest.chars().next() {
            if self.inside.len() > MOST_INSIDE {
                return None;
            }
            let top = self.inside.last().copied();
            let code = !matches!(top, Some(In::Quotes | In::Braces));
            let next = &self.rest[c.len_utf8()..];
            let started = std::mem::replace(&mut starts, false);
            let mut size = c.len_utf8();
            match c {
                '\\' if self.inside.contains(&In::Backquotes) => return None,
                '\\' => {
                    size += next.chars().next().map_or(0, char::len_utf8);
                    // The next line goes on where this one was.
                    starts = started && next.starts_with('\n');
                }
                // Within double quotes too, where shells differ.
                '\'' if top == Some(In::Braces) && self.inside.contains(&In::Quotes) => {
                    return None
                }
                '\'' if top != Some(In::Quotes) => size = next.find('\'')? + 2,
                '"' if top == Some(In::Quotes) => {
                    self.inside.pop();
                }
                '"' => self.inside.push(In::Quotes),
                '`' if top == Some(In::Backquotes) => {
                    self.inside.pop();
                }
                '`' if self.inside.contains(&In::Backquotes) => return None,
                '`' => {
                    self.inside.push(In::Backquotes);
                    starts = true;
                }
                '$' if next.starts_with("((") => size = arithmetic(self.rest)?,
                '$' if next.starts_with('\'') && top != Some(In::Quotes) => {
                    // `\'` ends it in some shells only.
                    let inner = &next[1..];
                    let end = inner
                        .find('\'')
                        .filter(|at| !inner[..*at].ends_with('\\'))?;
                    size = end + 3;
                }
                // The `)` of a pattern would end a substitution.
                '$' | '<' | '>' if next.starts_with('(') && (c == '$' || code) => {
                    if self.cases {
                        return None;
                    }
                    self.inside.push(In::Substitution);
                    size = 2;
                    starts = true;
                }
                '$' if next.starts_with('{') => {
                    self.inside.push(In::Braces);
                    size = 2;
                }
                '}' if top == Some(In::Braces) => {
                    self.inside.pop();
                }
                '(' if code && next.starts_with(')') => size = 2,
                // `((`, a list, a pattern: `#` has another meaning there, or none.
                '(' if code && (!started || next.starts_with('(')) => return None,
                '=' if code && next.starts_with('~') => return None,
                '(' if code => {
                    self.inside.push(In::Group);
                    starts = true;
                }
                ')' if code && !self.heredocs.is_empty() => return None,
                ')' if matches!(top, Some(In::Group | In::Substitution)) => {
                    self.inside.pop();
                    starts = top == Some(In::Group);
                }
                '#' if code && started => {
                    // `cmd` has no comments, and in backquotes one can end before its line does.
                    if cfg!(windows) || top == Some(In::Backquotes) {
                        return None;
                    }
                    self.rest = &self.rest[self.rest.find('\n').unwrap_or(self.rest.len())..];
                    size = 0;
                }
                '<' if code && next.starts_with("<<") => size = 3,
                '<' if code && next.starts_with('<') => size = self.heredoc()?,
                '\n' if code => {
                    self.keep(1);
                    self.data()?;
                    self.line = self.shell.len();
                    starts = true;
                    size = 0;
                }
                ' ' | '\t' | ';' | '|' | '&' if code => starts = true,
                _ => {}
            }
            self.keep(size);
        }
        Some(())
    }

    /// Reads `<<` and the word after it, and how long they are.
    fn heredoc(&mut self) -> Option<usize> {
        let after = &self.rest[2..];
        let tabs = after.starts_with('-');
        let after = &after[usize::from(tabs)..];
        let word = after.trim_start_matches([' ', '\t']);
        let blank = after.len() - word.len();
        let word = &word[..word
            .find(|c| " \t\n;|&()<>".contains(c))
            .unwrap_or(word.len())];
        let name = word.trim_end_matches('\r');
        let bare = name.trim_matches(['\'', '"']);
        let plain = |c: char| c.is_alphanumeric() || "_-.+!".contains(c);
        let quotes = name.len() - bare.len();
        if bare.is_empty() || !bare.chars().all(plain) || !matches!(quotes, 0 | 2) {
            return None;
        }
        self.heredocs.push(Heredoc {
            // In a text with `\r\n` the `\r` is part of the name.
            end: format!("{bare}{}", &word[name.len()..]),
            tabs,
            quoted: quotes > 0,
        });
        Some(2 + usize::from(tabs) + blank + word.len())
    }

    /// The data of the line's heredocs. An interpreter may run it, so it stays, but for what a
    /// plain `cat` copies as it is.
    fn data(&mut self) -> Option<()> {
        let line = &self.shell[self.line..];
        let copied = self.inside.is_empty()
            && self.heredocs.len() == 1
            && only_copies(line)
            && !self.grouped;
        let parts = |c: char| c.is_whitespace() || ";|&!".contains(c);
        let named = |word| ELSEWHERE.contains(&word);
        self.grouped |= line.replace("${", "").contains('{') || line.split(parts).any(named);
        let files = written(line);
        for heredoc in std::mem::take(&mut self.heredocs) {
            let (mut size, mut last) = (0, 0);
            let found = self.rest.split_inclusive('\n').any(|line| {
                last = line.len();
                size += last;
                let line = line.strip_suffix('\n').unwrap_or(line);
                let line = match heredoc.tabs {
                    true => line.trim_start_matches('\t'),
                    false => line,
                };
                line == heredoc.end
            });
            let (data, rest) = self.rest.split_at(size);
            // What the command names again it may also run, and Git runs its hooks.
            let text = &self.text;
            let used = |file: &String| text.matches(file).count() > 1 || rest.contains(file);
            if !(copied && found) || files.iter().any(used) || text.contains(".git/") {
                // Joined to the line before it, the end would be none.
                if !heredoc.quoted && data.contains("\\\n") {
                    return None;
                }
                self.text.push_str(data);
                self.data.push(&data[..size - if found { last } else { 0 }]);
            }
            self.rest = rest;
        }
        Some(())
    }
}

/// How long the `$((…))` is that `text` starts with, where nothing in it is more than a sum.
fn arithmetic(text: &str) -> Option<usize> {
    let end = text.find("))")?;
    let plain = !text[3..end].contains(['#', '<', '\'', '"', '\\', '(', ')', '`', '\n']);
    plain.then_some(end + 2)
}

/// The files that `line` writes, without their folders.
fn written(line: &str) -> Vec<String> {
    let files = line
        .split('>')
        .skip(1)
        .filter_map(|to| to.split_whitespace().next()?.rsplit('/').next());
    files.map(|file| file.replace(['\'', '"'], "")).collect()
}

/// Whether `line` is a `cat` whose heredoc has its end in quotes, and that no other program reads.
fn only_copies(line: &str) -> bool {
    let Some((head, tail)) = line.split_once("<<") else {
        return false;
    };
    head.split_whitespace().next() == Some("cat")
        && !head.contains(['\'', '"'])
        && tail.trim_start().starts_with(['\'', '"'])
        && !line.contains(['|', ';', '&', '(', '`', '$', '\\'])
}

/// The words of `text` as a POSIX shell parts them, with no comments: [`executed`] left those out,
/// and another program may run what looks like one. `None` where a quote has no end.
pub(super) fn words(text: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' | '\r' => words.extend(word.take()),
            '\'' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => word.push(c),
                    }
                }
            }
            '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            '\n' => {}
                            c @ ('$' | '`' | '"' | '\\') => word.push(c),
                            c => word.extend(['\\', c]),
                        },
                        c => word.push(c),
                    }
                }
            }
            '\\' => match chars.next()? {
                '\n' => {}
                c => word.get_or_insert_default().push(c),
            },
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    Some(words)
}

/// The words of `text` whatever its quotes pair with.
pub(super) fn bare_words(text: &str) -> Vec<String> {
    let text = text.replace("\\\n", "").replace(['\'', '"'], "");
    text.split_whitespace().map(str::to_owned).collect()
}
