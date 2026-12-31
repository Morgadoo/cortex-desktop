//! The commands in a shell's text, each with its words: also those in a substitution, a subshell or
//! the lines of a here-document. Redirections and comments are left out.

use std::iter::Peekable;
use std::str::Chars;

/// Substitutions inside one another that are followed; no command that a person reads has more.
const DEPTH: usize = 40;

/// `None` where they are too deep to follow.
pub(super) fn commands(text: &str) -> Option<Vec<Vec<String>>> {
    let mut reader = Reader::default();
    let mut chars = text.chars().peekable();
    while chars.peek().is_some() {
        reader.read(&mut chars, None, 0);
    }
    (!reader.too_deep).then_some(reader.commands)
}

#[derive(Default)]
struct Reader {
    commands: Vec<Vec<String>>,
    too_deep: bool,
}

/// The command being read.
#[derive(Default)]
struct Open {
    words: Vec<String>,
    word: Option<String>,
    /// The next word is where a redirection goes.
    target: bool,
}

impl Open {
    fn push(&mut self, c: char) {
        self.word.get_or_insert_default().push(c);
    }

    fn end_word(&mut self) {
        if let Some(word) = self.word.take() {
            if !std::mem::take(&mut self.target) {
                self.words.push(word);
            }
        }
    }
}

impl Reader {
    fn end(&mut self, open: &mut Open) {
        open.end_word();
        let words = std::mem::take(open).words;
        if !words.is_empty() {
            self.commands.push(words);
        }
    }

    /// Reads up to `close`, or to the end of the text.
    fn read(&mut self, chars: &mut Peekable<Chars>, close: Option<char>, depth: usize) {
        let mut open = Open::default();
        let (mut parens, mut cases) = (0, 0);
        while let Some(c) = chars.next() {
            match c {
                ' ' | '\t' | '\r' => open.end_word(),
                '&' if chars.peek() == Some(&'>') => open.end_word(),
                ';' | '|' | '&' | '\n' => {
                    self.end(&mut open);
                    continue;
                }
                '(' => {
                    self.end(&mut open);
                    parens += 1;
                }
                ')' => {
                    open.end_word();
                    // The pattern of a `case` ends with one that nothing opened.
                    let starts = |words: &[String], word: &str| words.iter().any(|w| w == word);
                    cases += usize::from(starts(&open.words, "case"));
                    let last = starts(&open.words, "esac");
                    self.end(&mut open);
                    if parens > 0 {
                        parens -= 1;
                    } else if close == Some(')') && (cases == 0 || last) {
                        return;
                    }
                }
                '`' if close == Some('`') => break,
                '`' => self.inner(&mut open, chars, '`', depth),
                '$' if chars.peek() == Some(&'(') => {
                    chars.next();
                    self.inner(&mut open, chars, ')', depth);
                }
                '<' | '>' => {
                    let number = |w: &String| w.chars().all(|c| c.is_ascii_digit());
                    if open.word.as_ref().is_some_and(number) {
                        open.word = None;
                    }
                    open.end_word();
                    while chars
                        .next_if(|c| matches!(c, '<' | '>' | '&' | '|'))
                        .is_some()
                    {}
                    if chars.next_if_eq(&'(').is_some() {
                        self.inner(&mut open, chars, ')', depth);
                    } else {
                        open.target = true;
                    }
                }
                // One without its pair is a letter, as in the text of a here-document.
                '\'' if chars.clone().any(|c| c == '\'') => {
                    open.word.get_or_insert_default();
                    for c in chars.by_ref().take_while(|c| *c != '\'') {
                        open.push(c);
                    }
                }
                '"' if chars.clone().any(|c| c == '"') => self.quoted(&mut open, chars, depth),
                '\\' => escaped(&mut open, chars),
                '#' if open.word.is_none() && !cfg!(windows) => {
                    while chars.next_if(|c| *c != '\n').is_some() {}
                }
                c => open.push(c),
            }
        }
        self.end(&mut open);
    }

    /// A substitution, which is a word, or a part of one, of the command it stands in.
    fn inner(&mut self, open: &mut Open, chars: &mut Peekable<Chars>, close: char, depth: usize) {
        open.push('$');
        if depth < DEPTH {
            self.read(chars, Some(close), depth + 1);
        } else {
            self.too_deep = true;
        }
    }

    fn quoted(&mut self, open: &mut Open, chars: &mut Peekable<Chars>, depth: usize) {
        open.word.get_or_insert_default();
        while let Some(c) = chars.next() {
            match c {
                '"' => return,
                '`' => self.inner(open, chars, '`', depth),
                '$' if chars.next_if_eq(&'(').is_some() => self.inner(open, chars, ')', depth),
                '\\' if chars.peek().is_some_and(|c| "\"\\$`\n".contains(*c)) => {
                    escaped(open, chars);
                }
                c => open.push(c),
            }
        }
    }
}

/// What follows a backslash: a line that goes on, or a letter without its meaning.
fn escaped(open: &mut Open, chars: &mut Peekable<Chars>) {
    if cfg!(windows) && !matches!(chars.peek(), Some('\n' | '\r' | '"')) {
        return open.push('/');
    }
    match chars.next() {
        Some('\r') => {
            chars.next_if_eq(&'\n');
        }
        Some('\n') | None => {}
        Some(c) => open.push(c),
    }
}
