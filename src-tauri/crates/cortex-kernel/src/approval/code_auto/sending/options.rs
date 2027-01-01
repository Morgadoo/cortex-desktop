//! The options of `curl` and `wget`, as each reads them: the case of a letter counts, letters can
//! stand in one group, a value can be glued to its letter and a long name can be cut short.

/// What the reader knows of a program's options.
pub(super) struct Program {
    name: &'static str,
    /// Letters that take a value: what follows one, in the word or as the next one, is no option.
    letters: &'static str,
    /// Letters that send.
    sending_letters: &'static str,
    /// The letter and the option that name the method of the request.
    method: (Option<char>, &'static str),
    /// Long options that send, of which any beginning counts.
    sending: &'static [&'static str],
    /// Long options that take a value. One that is in no list may take one or not, so the word
    /// after it is read both ways.
    valued: &'static [&'static str],
    /// Options that send, by their value: a file that they read, or a setting.
    by_value: &'static [ByValue],
}

/// The letter, the long name and whether that value sends.
type ByValue = (Option<char>, &'static str, fn(&str) -> bool);

impl Program {
    pub(super) const ALL: &'static [Self] = &[CURL, WGET];

    pub(super) fn named(name: &str) -> Option<&'static Self> {
        Self::ALL.iter().find(|program| program.name == name)
    }

    pub(super) fn name(&self) -> &'static str {
        self.name
    }

    /// Whether a word is an option that sends, whatever stands before it. A `$` in it is an
    /// expansion, which can be the rest of its name.
    pub(super) fn has_one_that_sends(&self, words: &[&str]) -> bool {
        let next = |at: usize| words.get(at + 1).copied();
        let mut read = words
            .iter()
            .enumerate()
            .map(|(at, w)| self.read(w, next(at)));
        read.any(|read| matches!(read, Read::Sends))
    }

    fn read(&self, word: &str, next: Option<&str>) -> Read {
        match (word.strip_prefix("--"), word.strip_prefix('-')) {
            (Some(""), _) => Read::Last,
            (Some(name), _) => self.long(name, next),
            (None, Some(letters)) => self.short(letters, next),
            (None, None) => Read::Alone,
        }
    }

    /// Whether the program sends something when it gets `args`.
    pub(super) fn sends(&self, args: &[&str]) -> bool {
        self.sends_from(args, std::iter::once(0))
    }

    /// Whether it sends something when it gets the words after any of its names in `words`.
    pub(super) fn sends_where_named(&self, words: &[&str], name: impl Fn(&str) -> String) -> bool {
        let named = |(at, word): (usize, &&str)| (name(word) == self.name).then_some(at + 1);
        self.sends_from(words, words.iter().enumerate().filter_map(named))
    }

    /// Whether it sends something when it gets the words of `args` from any of `starts` on.
    fn sends_from(&self, args: &[&str], starts: impl Iterator<Item = usize>) -> bool {
        // Whether each word may stand where an option can.
        let mut option = vec![false; args.len() + 2];
        starts.for_each(|at| option[at] = true);
        for (at, word) in args.iter().enumerate() {
            if !option[at] {
                continue;
            }
            match self.read(word, args.get(at + 1).copied()) {
                Read::Last => {}
                Read::Sends => return true,
                Read::Alone => option[at + 1] = true,
                Read::WithNext => option[at + 2] = true,
                Read::Unknown => {
                    option[at + 1] = true;
                    option[at + 2] = true;
                }
            }
        }
        false
    }

    fn long(&self, option: &str, next: Option<&str>) -> Read {
        let (name, glued) = match option.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (option, None),
        };
        let name = name.strip_prefix("expand-").unwrap_or(name);
        if name.is_empty() {
            return Read::Alone;
        }
        let value = glued.or(next);
        let exact = self.valued.contains(&name);
        let means = |full: &str| name == full || !exact && full.starts_with(name);
        let by_value = |(_, full, sends): &ByValue| means(full) && value.is_none_or(sends);
        if self.sending.iter().any(|full| means(full))
            // `--data-…` and `--form-…`, also those that this list does not have yet.
            || !exact && ["data", "form-"].iter().any(|start| name.starts_with(start))
            || name.contains('$')
            || means(self.method.1) && changes(value)
            || self.by_value.iter().any(by_value)
        {
            return Read::Sends;
        }
        match glued {
            Some(_) => Read::Alone,
            None if exact => Read::WithNext,
            None => Read::Unknown,
        }
    }

    fn short(&self, letters: &str, next: Option<&str>) -> Read {
        // PowerShell has a command of its own under both names.
        match letters.to_ascii_lowercase().as_str() {
            "body" | "infile" | "form" => return Read::Sends,
            "method" if changes(next) => return Read::Sends,
            "method" => return Read::WithNext,
            _ => {}
        }
        for (at, letter) in letters.char_indices() {
            if letter == '$' || self.sending_letters.contains(letter) {
                return Read::Sends;
            }
            if self.letters.contains(letter) {
                let glued = &letters[at + letter.len_utf8()..];
                let value = if glued.is_empty() { next } else { Some(glued) };
                let by_value =
                    |(short, _, sends): &ByValue| *short == Some(letter) && value.is_none_or(sends);
                if self.method.0 == Some(letter) && changes(value)
                    || self.by_value.iter().any(by_value)
                {
                    return Read::Sends;
                }
                return [Read::Alone, Read::WithNext][usize::from(glued.is_empty())];
            }
        }
        Read::Alone
    }
}

#[derive(Clone, Copy)]
enum Read {
    Sends,
    Alone,
    /// The options end here.
    Last,
    /// The next word is its value.
    WithNext,
    /// The next word may be its value.
    Unknown,
}

/// Whether a request with this method does more than ask for a page.
fn changes(method: Option<&str>) -> bool {
    let reads = ["get", "head", "options"];
    method.is_none_or(|m| !reads.iter().any(|read| m.eq_ignore_ascii_case(read)))
}

/// A header, or a part of the address, from a file.
fn from_a_file(value: &str) -> bool {
    value.contains('@') && (value.starts_with('@') || !value.contains([':', '=']))
}

fn starts_with_a_file(value: &str) -> bool {
    value.starts_with('@')
}

/// A line of `wget`'s settings that sends.
fn sends_by_setting(line: &str) -> bool {
    let line = line.trim_start().to_ascii_lowercase();
    match line.strip_prefix("method") {
        Some(rest) => changes(rest.split_once('=').map(|(_, method)| method.trim())),
        None => line.starts_with("post") || line.starts_with("body"),
    }
}

/// What a file of settings (`-K`, `--config`) asks for is not known here, so it counts as sending.
const CURL: Program = Program {
    name: "curl",
    letters: "AbcCDeEhHmoPrtuUwxXyYz",
    sending_letters: "dFTKQ",
    method: (Some('X'), "request"),
    sending: &[
        "config",
        "data",
        "form",
        "json",
        "mail-from",
        "mail-rcpt",
        "quote",
        "upload-file",
        "variable",
    ],
    valued: &[
        "abstract-unix-socket",
        "alt-svc",
        "aws-sigv4",
        "cacert",
        "capath",
        "cert",
        "cert-type",
        "ciphers",
        "connect-timeout",
        "connect-to",
        "continue-at",
        "cookie",
        "cookie-jar",
        "create-file-mode",
        "crlfile",
        "curves",
        "delegation",
        "dns-interface",
        "dns-ipv4-addr",
        "dns-ipv6-addr",
        "dns-servers",
        "doh-url",
        "dump-header",
        "ech",
        "egd-file",
        "engine",
        "etag-compare",
        "etag-save",
        "expect100-timeout",
        "ftp-account",
        "ftp-alternative-to-user",
        "ftp-method",
        "ftp-port",
        "ftp-ssl-ccc-mode",
        "happy-eyeballs-timeout-ms",
        "haproxy-clientip",
        "header",
        "hostpubmd5",
        "hostpubsha256",
        "hsts",
        "interface",
        "ip-tos",
        "ipfs-gateway",
        "keepalive-cnt",
        "keepalive-time",
        "key",
        "key-type",
        "knownhosts",
        "krb",
        "libcurl",
        "limit-rate",
        "local-port",
        "login-options",
        "mail-auth",
        "max-filesize",
        "max-redirs",
        "max-time",
        "netrc-file",
        "noproxy",
        "oauth2-bearer",
        "output",
        "output-dir",
        "parallel-max",
        "parallel-max-host",
        "pass",
        "pinnedpubkey",
        "preproxy",
        "proto",
        "proto-default",
        "proto-redir",
        "proxy",
        "proxy-cacert",
        "proxy-capath",
        "proxy-cert",
        "proxy-cert-type",
        "proxy-ciphers",
        "proxy-crlfile",
        "proxy-header",
        "proxy-key",
        "proxy-key-type",
        "proxy-pass",
        "proxy-pinnedpubkey",
        "proxy-service-name",
        "proxy-tls13-ciphers",
        "proxy-tlsauthtype",
        "proxy-tlspassword",
        "proxy-tlsuser",
        "proxy-user",
        "proxy1.0",
        "pubkey",
        "random-file",
        "range",
        "rate",
        "referer",
        "request",
        "request-target",
        "resolve",
        "retry",
        "retry-delay",
        "retry-max-time",
        "sasl-authzid",
        "service-name",
        "sigalgs",
        "socks4",
        "socks4a",
        "socks5",
        "socks5-gssapi-service",
        "socks5-hostname",
        "speed-limit",
        "speed-time",
        "ssl-sessions",
        "stderr",
        "telnet-option",
        "tftp-blksize",
        "time-cond",
        "tls-max",
        "tls13-ciphers",
        "tlsauthtype",
        "tlspassword",
        "tlsuser",
        "trace",
        "trace-ascii",
        "trace-config",
        "unix-socket",
        "upload-flags",
        "url",
        "url-query",
        "user",
        "user-agent",
        "vlan-priority",
        "write-out",
    ],
    by_value: &[
        (Some('H'), "header", starts_with_a_file),
        (None, "proxy-header", starts_with_a_file),
        (None, "url-query", from_a_file),
    ],
};

/// Only what both its versions know as options with a value.
const WGET: Program = Program {
    name: "wget",
    // `-nc`, `-nv` and the like are one option: what follows the `n` is no letter of its own.
    letters: "aABDeiIlnoOPQRtTUwX",
    sending_letters: "",
    method: (None, "method"),
    sending: &["body-data", "body-file", "config", "post-data", "post-file"],
    valued: &[
        "accept",
        "accept-regex",
        "append-output",
        "base",
        "bind-address",
        "ca-certificate",
        "ca-directory",
        "certificate",
        "certificate-type",
        "connect-timeout",
        "crl-file",
        "cut-dirs",
        "default-page",
        "directory-prefix",
        "dns-timeout",
        "domains",
        "egd-file",
        "exclude-directories",
        "exclude-domains",
        "execute",
        "follow-tags",
        "header",
        "http-password",
        "http-user",
        "ignore-tags",
        "include-directories",
        "input-file",
        "level",
        "limit-rate",
        "load-cookies",
        "local-encoding",
        "max-redirect",
        "method",
        "output-document",
        "output-file",
        "password",
        "prefer-family",
        "private-key",
        "private-key-type",
        "quota",
        "random-file",
        "read-timeout",
        "referer",
        "reject",
        "reject-regex",
        "remote-encoding",
        "save-cookies",
        "secure-protocol",
        "start-pos",
        "timeout",
        "tries",
        "user",
        "user-agent",
        "wait",
        "waitretry",
    ],
    by_value: &[(Some('e'), "execute", sends_by_setting)],
};
