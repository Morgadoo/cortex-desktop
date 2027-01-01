//! The commands in a shell's text, each with its words, where the text is what the shell runs.
//! Redirections and comments are left out.

use std::iter::Peekable;
use std::str::Chars;

use crate::read_only::Word;

/// `None` where the shell puts something else in the place of a part of the text, or gives a part
/// of it to a program or a name: an expansion, a here-document, a function.
pub(super) fn commands(text: &str) -> Option<Vec<Vec<Word>>> {
    let mut commands = Vec::new();
    let mut open = Open::default();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '$' | '`' => return None,
            // `{a,b}` is two words; `{}` and the `{` of a group are what they are.
            '{' if chars
                .peek()
                .is_some_and(|c| !c.is_whitespace() && *c != '}') =>
            {
                return None
            }
            ' ' | '\t' | '\r' => open.end_word(),
            '&' if chars.peek() == Some(&'>') => open.end_word(),
            ';' | '|' | '&' | '\n' | ')' => open.end(&mut commands),
            '(' => {
                open.end(&mut commands);
                while chars.next_if(|c| matches!(c, ' ' | '\t')).is_some() {}
                if chars.peek() == Some(&')') {
                    return None;
                }
            }
            '<' | '>' => {
                let number = |w: &Word| w.text.chars().all(|c| c.is_ascii_digit());
                if open.word.as_ref().is_some_and(number) {
                    open.word = None;
                }
                open.end_word();
                if c == '<' && chars.peek() == Some(&'<') {
                    return None;
                }
                while chars
                    .next_if(|c| matches!(c, '<' | '>' | '&' | '|'))
                    .is_some()
                {}
                if chars.peek() == Some(&'(') {
                    return None;
                }
                open.target = true;
            }
            // One without its pair is a letter.
            '\'' if chars.clone().any(|c| c == '\'') => {
                let quoted = chars.by_ref().take_while(|c| *c != '\'');
                open.word.get_or_insert_default().text.extend(quoted);
            }
            '"' if chars.clone().any(|c| c == '"') => open.quoted(&mut chars)?,
            '\\' => open.escaped(&mut chars),
            '#' if open.word.is_none() && !cfg!(windows) => {
                while chars.next_if(|c| *c != '\n').is_some() {}
            }
            c => {
                open.push(c);
                let word = open.word.get_or_insert_default();
                word.pattern |= matches!(c, '*' | '?' | '[' | '~');
            }
        }
    }
    open.end(&mut commands);
    Some(commands)
}

/// The command being read.
#[derive(Default)]
struct Open {
    words: Vec<Word>,
    word: Option<Word>,
    /// The next word is where a redirection goes.
    target: bool,
}

impl Open {
    fn push(&mut self, c: char) {
        self.word.get_or_insert_default().text.push(c);
    }

    fn end_word(&mut self) {
        if let Some(word) = self.word.take() {
            if !std::mem::take(&mut self.target) {
                self.words.push(word);
            }
        }
    }

    fn end(&mut self, commands: &mut Vec<Vec<Word>>) {
        self.end_word();
        let words = std::mem::take(self).words;
        if !words.is_empty() {
            commands.push(words);
        }
    }

    fn quoted(&mut self, chars: &mut Peekable<Chars>) -> Option<()> {
        self.word.get_or_insert_default();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '$' | '`' => return None,
                '\\' if chars.peek().is_some_and(|c| "\"\\$`\n".contains(*c)) => {
                    self.escaped(chars);
                }
                c => self.push(c),
            }
        }
        Some(())
    }

    /// What follows a backslash: a line that goes on, or a letter without its meaning.
    fn escaped(&mut self, chars: &mut Peekable<Chars>) {
        if cfg!(windows) && !matches!(chars.peek(), Some('\n' | '\r' | '"')) {
            return self.push('/');
        }
        match chars.next() {
            Some('\r') => {
                chars.next_if_eq(&'\n');
            }
            Some('\n') | None => {}
            Some(c) => self.push(c),
        }
    }
}
