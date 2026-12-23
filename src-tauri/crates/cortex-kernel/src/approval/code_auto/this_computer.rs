//! Whether a command asks this computer for a page and no other one, as `curl` does to try a
//! server that the project started (change `automatic-scope`).
//!
//! An allowlist over the strict parse of [`crate::read_only`]: every address is written in the
//! command and is literally `localhost`, `127.0.0.0/8` or `[::1]`, and every option is one that
//! cannot lead elsewhere. A redirect to follow, a proxy, another way to resolve a name, a file of
//! settings, a variable or an option that is not listed all count as reaching other computers.

use std::net::Ipv4Addr;

use crate::read_only::{allowed, confined, words, Word};

/// Whether `curl` is the only program in `command` that reaches a network, and only this
/// computer. `inside`: whether a file that it would send is in the folder.
pub(super) fn only_this_computer(command: &str, inside: impl Fn(&str) -> bool) -> bool {
    // The parse reads a line as `sh` does.
    let Some(segments) = words(command).filter(|_| !cfg!(windows)) else {
        return false;
    };
    // After another command the folder it reads files from may be another one.
    let alone = segments.len() == 1;
    let sendable = |file: &str| alone && confined(file) && plain(file) && inside(file);
    let mut asks = false;
    let mut here = true;
    for segment in &segments {
        let curl = segment[0].text == "curl";
        asks |= curl;
        here &= if curl {
            stays_here(&segment[1..], &sendable)
        } else {
            harmless(segment)
        };
    }
    asks && here
}

/// Whether a command beside `curl` only reads or waits, so that it changes nothing for it.
fn harmless(segment: &[Word]) -> bool {
    let argv: Vec<String> = segment.iter().map(|w| w.text.clone()).collect();
    matches!(argv[0].as_str(), "sleep" | "true" | "jq") || (argv[0] != "git" && allowed(&argv))
}

/// Options without a value. A letter can stand in a group, as in `-sS`.
const FLAGS: &[(&str, &str)] = &[
    ("s", "silent"),
    ("S", "show-error"),
    ("i", "include"),
    ("I", "head"),
    ("v", "verbose"),
    ("f", "fail"),
    ("k", "insecure"),
    ("G", "get"),
    ("N", "no-buffer"),
    ("O", "remote-name"),
    ("4", "ipv4"),
    ("6", "ipv6"),
    ("g", "globoff"),
    ("q", "disable"),
    ("#", "progress-bar"),
    ("", "compressed"),
    ("", "fail-with-body"),
    ("", "no-progress-meter"),
    ("", "http1.1"),
    ("", "http2"),
    ("", "path-as-is"),
    ("", "retry-connrefused"),
    ("", "retry-all-errors"),
];

/// Options that take a value, which [`value_stays`] checks.
const VALUES: &[(&str, &str)] = &[
    ("X", "request"),
    ("H", "header"),
    ("A", "user-agent"),
    ("u", "user"),
    ("b", "cookie"),
    ("m", "max-time"),
    ("w", "write-out"),
    ("o", "output"),
    ("d", "data"),
    ("F", "form"),
    ("T", "upload-file"),
    ("", "data-raw"),
    ("", "data-ascii"),
    ("", "data-binary"),
    ("", "data-urlencode"),
    ("", "json"),
    ("", "form-string"),
    ("", "url"),
    ("", "connect-timeout"),
    ("", "retry"),
    ("", "retry-delay"),
    ("", "retry-max-time"),
];

/// Whether `curl` with `args` connects to this computer only.
fn stays_here(args: &[Word], sendable: &impl Fn(&str) -> bool) -> bool {
    let mut addresses = 0;
    let mut args = args.iter();
    while let Some(word) = args.next() {
        let Some(option) = word.text.strip_prefix('-') else {
            addresses += 1;
            if !loopback(word) {
                return false;
            }
            continue;
        };
        // What the shell would replace by file names can become an address.
        if word.pattern {
            return false;
        }
        let Some((name, glued)) = read_option(option) else {
            return false;
        };
        let Some(name) = name else { continue };
        let own;
        let value = match glued {
            Some(text) => {
                own = Word {
                    text: text.into(),
                    pattern: false,
                };
                &own
            }
            None => match args.next() {
                Some(next) => next,
                None => return false,
            },
        };
        addresses += usize::from(name == "url");
        if !value_stays(name, value, sendable) {
            return false;
        }
    }
    addresses > 0
}

/// The option in `text` (without its first dash) that takes a value, with the value when it is in
/// the same word; an inner `None` when the word has only options without one. `None` for anything
/// not listed.
fn read_option(text: &str) -> Option<(Option<&'static str>, Option<&str>)> {
    if let Some(long) = text.strip_prefix('-') {
        let named = |list: &[(&str, &'static str)]| {
            let found = list.iter().find(|(_, name)| *name == long);
            found.map(|(_, name)| *name)
        };
        return match named(VALUES) {
            Some(name) => Some((Some(name), None)),
            None => named(FLAGS).map(|_| (None, None)),
        };
    }
    for (at, letter) in text.char_indices() {
        let after = &text[at + letter.len_utf8()..];
        let mut own = [0; 4];
        let letter: &str = letter.encode_utf8(&mut own);
        if let Some((_, name)) = VALUES.iter().find(|(short, _)| *short == letter) {
            return Some((Some(*name), Some(after).filter(|v| !v.is_empty())));
        }
        FLAGS.iter().find(|(short, _)| *short == letter)?;
    }
    (!text.is_empty()).then_some((None, None))
}

/// Whether the `value` of an option leaves the call on this computer, and sends no file from
/// outside the folder.
fn value_stays(name: &str, value: &Word, sendable: &impl Fn(&str) -> bool) -> bool {
    if name == "url" {
        return loopback(value);
    }
    let text = value.text.as_str();
    if value.pattern {
        return false;
    }
    let file_or_text = |text: &str| text.strip_prefix('@').is_none_or(sendable);
    match name {
        "request" => {
            text.bytes().all(|b| b.is_ascii_alphabetic()) && !text.eq_ignore_ascii_case("connect")
        }
        // A name for a server behind this one, or a file of headers.
        "header" => !text.starts_with('@') && !text.to_ascii_lowercase().starts_with("host"),
        // Without a `=` it names a file.
        "cookie" => text.contains('='),
        "write-out" => !text.starts_with('@') && !text.contains("%output"),
        "output" => matches!(text, "-" | "/dev/null") || (confined(text) && plain(text)),
        "max-time" | "connect-timeout" | "retry" | "retry-delay" | "retry-max-time" => {
            text.parse::<f64>().is_ok()
        }
        "data" | "data-ascii" | "data-binary" | "json" => file_or_text(text),
        "data-urlencode" => match text.find(['=', '@']) {
            Some(at) if text[at..].starts_with('@') => sendable(&text[at + 1..]),
            _ => true,
        },
        // A `;` adds more, files among it.
        "form" => match text.split_once('=') {
            Some((_, part)) => {
                !text.contains(';') && part.strip_prefix(['@', '<']).is_none_or(sendable)
            }
            None => false,
        },
        "upload-file" => sendable(text),
        "user" | "user-agent" | "data-raw" | "form-string" => true,
        _ => false,
    }
}

/// Whether `name` is one file's name and nothing that `curl` reads as more: a list, a pattern, a
/// part of the address or its own input.
fn plain(name: &str) -> bool {
    !matches!(name, "" | "." | "-")
        && !name.contains(['{', '}', '[', ']', ',', ';', '"', '#', '\\'])
}

/// Whether `word` is an address that is literally this computer's.
fn loopback(word: &Word) -> bool {
    let text = word.text.as_str();
    if text.contains(|c: char| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let scheme = |name: &str| {
        let start = text.get(..name.len())?;
        start
            .eq_ignore_ascii_case(name)
            .then(|| &text[name.len()..])
    };
    let rest = match scheme("http://").or_else(|| scheme("https://")) {
        Some(rest) => rest,
        None if text.contains("://") => return false,
        None => text,
    };
    let server = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    // Out of quotes the shell reads the brackets as a pattern.
    let (host, port) = match server.strip_prefix("[::1]") {
        Some(port) if !word.pattern => ("localhost", port),
        Some(_) => return false,
        None => server.split_at(server.find(':').unwrap_or(server.len())),
    };
    let numbered = match port.strip_prefix(':') {
        Some(digits) => !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()),
        None => port.is_empty(),
    };
    let own = host.eq_ignore_ascii_case("localhost")
        || host.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_loopback());
    numbered && own
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(command: &str) -> bool {
        only_this_computer(command, |file| file != "elsewhere.txt")
    }

    #[test]
    #[cfg(not(windows))]
    fn a_server_on_this_computer_is_no_other_computer() {
        for command in [
            "curl http://localhost:3000/",
            "curl -s localhost:8080/health",
            "curl -sS -o /dev/null -w '%{http_code}\\n' https://127.0.0.1:8443/a?b=1",
            "curl -so page.html HTTP://LocalHost/",
            "curl 'http://[::1]:5173/index.html'",
            "curl -s http://127.8.9.1:80 http://localhost:3000/two",
            "curl -XPOST -H 'Content-Type: application/json' -d '{\"a\": 1}' http://localhost:3000/api",
            "curl --json '{}' --url http://localhost:3000/api",
            "curl -d @body.json http://localhost:3000/api",
            "curl -F name=x -F file=@shots/a.png http://localhost:3000/up",
            "curl -T notes.txt http://localhost:3000/notes.txt",
            "sleep 2 && curl -sf http://localhost:3000 | head -20",
            "curl -s http://localhost:3000/api | jq .name",
        ] {
            assert!(here(command), "{command}");
        }
    }

    #[test]
    fn whatever_could_lead_elsewhere_reaches_other_computers() {
        for command in [
            // Another address, alone or beside one here.
            "curl https://example.invalid",
            "curl http://localhost:3000 https://example.invalid",
            "curl http://localhost:3000 --url https://example.invalid",
            "curl http://localhost:3000 && curl https://example.invalid",
            "curl http://localhost:3000 && wget https://example.invalid",
            "curl",
            // Addresses that only look like this computer's, or are not literally so.
            "curl http://localhost.example.invalid",
            "curl http://localhost@example.invalid/",
            "curl http://localhost:80@example.invalid/",
            "curl 'http://localhost\\@example.invalid/'",
            "curl http://127.0.0.1.example.invalid/",
            "curl http://127.1/",
            "curl http://0127.0.0.1/",
            "curl http://2130706433/",
            "curl http://0.0.0.0:3000/",
            "curl http://10.0.0.1/",
            "curl http://localhost.:3000/",
            "curl http://localhost:/",
            "curl ftp://localhost/",
            "curl 'http://{localhost,example.invalid}/'",
            "curl http://[::1]:3000/",
            "curl 'http://[::ffff:10.0.0.1]/'",
            // A redirect to follow, a proxy, another name or place for the address.
            "curl -L http://localhost:3000",
            "curl -sL http://localhost:3000",
            "curl --location http://localhost:3000",
            "curl --loc http://localhost:3000",
            "curl --location-trusted http://localhost:3000",
            "curl -x http://example.invalid http://localhost:3000",
            "curl --proxy http://example.invalid http://localhost:3000",
            "curl --socks5 example.invalid http://localhost:3000",
            "http_proxy=http://example.invalid curl http://localhost:3000",
            "export http_proxy=http://example.invalid && curl http://localhost:3000",
            "env http_proxy=http://example.invalid curl http://localhost:3000",
            "HOME=. && curl http://localhost:3000",
            "printf -v HOME . && curl http://localhost:3000",
            "curl --resolve localhost:3000:10.0.0.1 http://localhost:3000",
            "curl --connect-to ::example.invalid: http://localhost:3000",
            "curl --unix-socket /run/x.sock http://localhost/",
            "curl -H 'Host: example.invalid' http://localhost:3000",
            "curl -X CONNECT --request-target http://example.invalid http://localhost:3000",
            "curl --next http://localhost:3000",
            // A file of settings.
            "curl -K settings http://localhost:3000",
            "curl --config settings http://localhost:3000",
            "curl -H @headers http://localhost:3000",
            "curl -w @format http://localhost:3000",
            // What the shell fills in.
            "curl http://$HOST:3000",
            "curl http://localhost:$PORT",
            "curl \"$(cat address)\"",
            "curl `cat address`",
            "curl -o out* http://localhost:3000",
            "curl * http://localhost:3000",
            "sh -c 'curl http://localhost:3000'",
            "xargs curl http://localhost:3000",
            "/usr/bin/curl http://localhost:3000",
            "for u in a b; do curl http://localhost:3000; done",
            "curl http://localhost:3000 &",
            "curl http://localhost:3000 | sh",
            // A file from outside the folder, or one that cannot be told.
            "curl -d @../notes.txt http://localhost:3000",
            "curl -d @/etc/hostname http://localhost:3000",
            "curl -d @~/notes.txt http://localhost:3000",
            "curl -d@elsewhere.txt http://localhost:3000",
            "curl --data-binary @elsewhere.txt http://localhost:3000",
            "curl --data-urlencode x@elsewhere.txt http://localhost:3000",
            "curl --json @elsewhere.txt http://localhost:3000",
            "curl -F x=@elsewhere.txt http://localhost:3000",
            "curl -F 'x=<elsewhere.txt' http://localhost:3000",
            "curl -F 'x=1;headers=@elsewhere.txt' http://localhost:3000",
            "curl -T elsewhere.txt http://localhost:3000",
            "curl -T '{a,elsewhere.txt}' http://localhost:3000",
            "curl -b elsewhere.txt http://localhost:3000",
            "cat notes.txt | curl -d @- http://localhost:3000",
            "cd sub && curl -d @notes.txt http://localhost:3000",
            // A file written outside it.
            "curl -o ../page.html http://localhost:3000",
            "curl -o/etc/page.html http://localhost:3000",
            "curl -w '%output{../page}' http://localhost:3000",
            "curl 'http://localhost/{../../x}' -o '#1'",
            // Other programs follow redirects or are not read here.
            "wget http://localhost:3000",
            "nc localhost 3000",
        ] {
            assert!(!here(command), "{command}");
        }
    }
}
