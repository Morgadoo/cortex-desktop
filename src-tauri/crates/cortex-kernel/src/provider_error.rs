//! What a model service's error means, said for the person.
//!
//! The answer is one of [`SENTENCES`], followed by what the service said in parentheses:
//! `sentence (HTTP 403: detail)`. The window shows the sentence in the person's language and
//! keeps the rest under Details, so the page lists the same sentences (`PROVIDER_SENTENCES` in
//! `webview/pages/app/chat/error-text.ts`). The message is read before the status: services
//! answer an empty account with 400, 402, 403, 429 or 503.

use regex::Regex;

pub const KEY_REFUSED: &str = "The provider refused the API key; check it in Settings → Model.";
pub const OUT_OF_CREDIT: &str = "The provider account is out of credit.";
pub const LIMITING: &str = "The provider is limiting requests; wait a moment and continue.";
pub const NO_ACCESS: &str = "The provider has no access to this model right now.";
pub const MODEL_NOT_ALLOWED: &str =
    "This account is not allowed to use this model; pick another model.";
pub const REGION_NOT_ALLOWED: &str =
    "The provider does not offer this model in your country or region.";
pub const BLOCKED: &str =
    "The provider blocked this request under its content rules; change it and try again.";
pub const REFUSED: &str =
    "The provider refused this request; check that your account has access to this model.";
pub const TROUBLE: &str = "The provider’s service is having trouble; wait a moment and continue.";
pub const TOO_LONG: &str =
    "This chat is too long for this model; start a new chat or pick a model with a larger window.";
/// For a service's answer that means none of the above.
pub const UNKNOWN: &str = "The provider could not answer this request.";

/// For a model on this computer, where there is no provider and no service to speak of.
pub const HERE_STOPPED: &str = "The model on this computer stopped. Press Continue to start it again; if it keeps stopping, pick a smaller model.";
pub const HERE_NOT_STARTED: &str = "The model on this computer did not start. Press Continue to try again; if it still does not start, pick a smaller model.";
/// For a server the person runs themselves, which Cortex cannot start again.
pub const HERE_SILENT: &str = "The model server on this computer is not answering. Check that it is running, then press Continue.";
pub const HERE_KEY: &str =
    "The model server on this computer refused the key; check it in Settings → Model.";
/// Where nothing has to be pressed: the model is asked again, or another one goes on.
pub const HERE_QUIET: &str = "The model on this computer isn’t answering.";
pub const HERE_COULD_NOT: &str = "The model on this computer could not answer this request. Press Continue to try again, or pick another model.";

/// Every sentence, for the check that each one is translated.
pub const SENTENCES: [&str; 16] = [
    KEY_REFUSED,
    OUT_OF_CREDIT,
    LIMITING,
    NO_ACCESS,
    MODEL_NOT_ALLOWED,
    REGION_NOT_ALLOWED,
    BLOCKED,
    REFUSED,
    TROUBLE,
    TOO_LONG,
    UNKNOWN,
    HERE_STOPPED,
    HERE_NOT_STARTED,
    HERE_SILENT,
    HERE_KEY,
    HERE_COULD_NOT,
];

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).is_ok_and(|re| re.is_match(text))
}

fn has(text: &str, marks: &[&str]) -> bool {
    marks.iter().any(|mark| text.contains(mark))
}

fn status_of(text: &str) -> u16 {
    Regex::new(r"status(?: code)? (\d{3})")
        .ok()
        .and_then(|re| re.captures(text))
        .and_then(|c| c[1].parse().ok())
        .unwrap_or(0)
}

/// What the error means, or `None` when nothing in it says.
fn reason(status: u16, lower: &str) -> Option<&'static str> {
    // A limit on a short window passes by itself, even when the service calls it a quota.
    let window = matches(
        r"per[ _-]?(minute|second)|\b(rpm|tpm)\b|(retry|try again) in [\d.]+ ?(ms|s)\b|e\.g\. check quota",
        lower,
    );
    // A full disk has a quota too.
    let disk = has(lower, &["disk quota", "os error"]);
    // Words that only mean there is nothing left to spend.
    let spent = !disk
        && matches(
            r"insufficient[ _](account[ _])?(balance|credits?|funds|quota)|account balance|credit balance|balance (is )?(too low|exhausted|depleted|insufficient)|run out of credits?|out of (credits?|quota)\b|(credits?|quota) (has been |is )?(exhausted|exceeded|depleted|used up)|exceeded your current quota|exhausted your (quota|capacity)|quota cooldown|spend(ing)?[ _](cap|limit)|usage limit|billing_error|billing[ _]hard[ _]limit|payment required|past[ -]due",
            lower,
        );
    let throttled = window || has(lower, &["rate limit", "rate_limit", "too many requests"]);
    // Weaker words, which a rate limit's advice also uses.
    let money = !disk && matches(r"\b(credits?|balance|quota|billing)\b", lower);
    let region = has(
        lower,
        &[
            "unsupported_country_region_territory",
            "country, region, or territory",
            "location is not supported",
            "not available in your region",
            "not available in your country",
        ],
    );
    let model = matches(
        r"(does not|doesn't) have access to (the )?(model|`)|not have access to (the |this )?model|not allowed to (access|use|sample) (this |the )?model|access to (this |the )?model is (not allowed|denied|restricted)",
        lower,
    ) || (status == 403 && lower.contains("model_not_found"));
    let key = has(
        lower,
        &[
            "invalid api key",
            "incorrect api key",
            "invalid_api_key",
            "api key not valid",
            "api_key_invalid",
            "invalid x-api-key",
            "authentication_error",
            "authentication fails",
            "api key was reported as leaked",
            "no auth credentials",
        ],
    );
    if status == 402 || (spent && !window) {
        Some(OUT_OF_CREDIT)
    } else if region {
        Some(REGION_NOT_ALLOWED)
    } else if model {
        Some(MODEL_NOT_ALLOWED)
    } else if key {
        Some(KEY_REFUSED)
    } else if has(
        lower,
        &["moderation", "guardrail", "content_policy", "flagged"],
    ) {
        Some(BLOCKED)
    } else if money && !throttled {
        Some(OUT_OF_CREDIT)
    } else if status == 401 {
        Some(KEY_REFUSED)
    } else if status == 429 || throttled || lower.contains("cooling down") {
        Some(LIMITING)
    } else if has(lower, &["auth_unavailable", "no auth available"]) {
        Some(NO_ACCESS)
    } else if has(
        lower,
        &[
            "context length",
            "maximum context",
            "too many tokens",
            // Anthropic
            "prompt is too long",
            // llama.cpp
            "exceeds the available context size",
        ],
    ) {
        Some(TOO_LONG)
    } else if status == 403 {
        Some(REFUSED)
    } else if status >= 500 || lower.contains("overloaded") {
        Some(TROUBLE)
    } else {
        None
    }
}

/// `text` without keys, tokens, passwords in an address or addresses on a private network:
/// an error's details are shown and copied into bug reports.
pub fn scrub(text: &str) -> String {
    let mut out = crate::privacy::mask_secrets(text).0;
    for (pattern, with) in [
        (r"\bAIza[0-9A-Za-z_-]{20,}", crate::privacy::SECRET_REMOVED),
        (
            r"(?i)([?&](?:key|api_key|access_token|token)=)[^&\s\x22')]+",
            "${1}[secret removed]",
        ),
        (r"(://)[^/\s\x22'@]+@", "${1}[secret removed]@"),
        (
            r"\b(?:10(?:\.\d{1,3}){3}|192\.168(?:\.\d{1,3}){2}|172\.(?:1[6-9]|2\d|3[01])(?:\.\d{1,3}){2}|100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])(?:\.\d{1,3}){2})\b",
            "[private address]",
        ),
    ] {
        if let Ok(re) = Regex::new(pattern) {
            out = re.replace_all(&out, with).into_owned();
        }
    }
    out
}

/// The sentence for `text`, and what the service said: its JSON message, or the first line.
fn read(text: &str) -> (u16, Option<&'static str>, String) {
    let text = text.replace("\\\"", "\"");
    let status = status_of(&text);
    // A provider's JSON error reads better as just its message.
    let message = Regex::new(r#""(?:message|error)"\s*:\s*"([^"]{1,200})""#)
        .ok()
        .and_then(|re| re.captures(&text))
        .map(|m| m[1].to_string());
    let reason = reason(status, &text.to_lowercase());
    let detail = message.unwrap_or_else(|| text.lines().next().unwrap_or_default().to_string());
    // Masked before it is cut, so no half of a key is left.
    let detail = scrub(&detail);
    let detail = if detail.chars().count() > 120 {
        format!("{}…", detail.chars().take(120).collect::<String>())
    } else {
        detail
    };
    (status, reason, detail)
}

fn said(status: u16, reason: &str, detail: &str) -> String {
    let http = if status > 0 {
        format!("HTTP {status}: ")
    } else {
        String::new()
    };
    format!("{reason} ({http}{detail})")
}

/// Whether the answer says there is nothing left to spend: trying again in a moment cannot help.
pub fn is_out_of_credit(text: &str) -> bool {
    // Also true of an error already said for the person.
    text.starts_with(OUT_OF_CREDIT) || read(text).1 == Some(OUT_OF_CREDIT)
}

/// The sentence with the service's own words after it; the words alone when nothing is known.
pub fn short_error(text: &str) -> String {
    match read(text) {
        (status, Some(reason), detail) => said(status, reason, &detail),
        (_, None, detail) => detail,
    }
}

/// [`short_error`] for a model service's answer, which always starts with a sentence.
pub fn answer_error(text: &str) -> String {
    let (status, reason, detail) = read(text);
    said(status, reason.unwrap_or(UNKNOWN), &detail)
}

/// `error` for the log and the error card: what it means with the service's own message, without
/// the rest of its answer, which can repeat the request.
pub fn cleaned(error: &impl std::fmt::Display) -> String {
    let text = error.to_string();
    if text.contains("ProviderResponseError") {
        answer_error(&text)
    } else if text.contains("status ") {
        short_error(&text)
    } else {
        scrub(&text)
    }
}

/// What runs a model on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Here {
    /// Cortex itself, which starts the server again when it is asked.
    BuiltIn,
    /// A server the person runs and connected.
    OwnServer,
}

/// Whether the server answered, with an error, instead of ending or keeping silent.
fn answered(text: &str) -> bool {
    read(text).0 > 0 || text.contains("ProviderResponseError")
}

/// What a failure of a model on this computer means; `None` when it is not the model's (a full
/// disk, a missing file).
fn here_sentence(text: &str, here: Here) -> Option<&'static str> {
    let lower = text.to_lowercase();
    Some(match read(text).1 {
        Some(TOO_LONG) => TOO_LONG,
        // The server may be a gateway, which passes on what the service behind it said.
        Some(
            of_a_service @ (OUT_OF_CREDIT | LIMITING | NO_ACCESS | MODEL_NOT_ALLOWED
            | REGION_NOT_ALLOWED | BLOCKED),
        ) if here == Here::OwnServer => of_a_service,
        Some(KEY_REFUSED) if here == Here::OwnServer => HERE_KEY,
        _ if answered(text) => HERE_COULD_NOT,
        _ if has(
            &lower,
            &[
                "server did not start",
                "server could not start",
                "server did not get ready",
                "server stopped while starting",
            ],
        ) =>
        {
            HERE_NOT_STARTED
        }
        _ if has(
            &lower,
            &[
                "local model server stopped",
                "error sending request",
                "decoding response body",
                "stream ended",
                "reply ended before",
                "sent nothing for",
                "connection refused",
                "connection reset",
                "connection closed",
                "broken pipe",
                "timed out",
            ],
        ) =>
        {
            match here {
                Here::BuiltIn => HERE_STOPPED,
                Here::OwnServer => HERE_SILENT,
            }
        }
        _ => return None,
    })
}

/// [`answer_error`] for a model on this computer; `None` when the failure is not the model's.
pub fn here_error(text: &str, here: Here) -> Option<String> {
    let sentence = here_sentence(text, here)?;
    let (status, _, detail) = read(text);
    // What the server wrote before it stopped takes several lines.
    let detail = match answered(text) {
        true => detail,
        false => scrub(text.trim()),
    };
    Some(said(status, sentence, &detail))
}

/// Who can put a failed call right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Time: nothing answered, the service limits requests, or it is in trouble.
    MayPass,
    /// The person: the key, the credit, or what the account may use.
    NeedsPerson,
    /// A different request: the service works, and refused this one.
    Request,
}

/// Where the failure `text` leaves the service it came from, and its [`SENTENCES`] sentence.
/// A failure that says nothing known came from the way there, so it may pass, unless its status
/// says the request was wrong.
pub fn standing(text: &str) -> (Standing, Option<&'static str>) {
    let (status, reason, _) = read(text);
    let standing = match reason {
        Some(LIMITING | TROUBLE) => Standing::MayPass,
        Some(TOO_LONG | BLOCKED) => Standing::Request,
        Some(_) => Standing::NeedsPerson,
        None if (400..500).contains(&status) && status != 408 => Standing::Request,
        None => Standing::MayPass,
    };
    (standing, reason)
}

/// Just what went wrong, for a one-line notice: the sentence without its final period.
pub fn brief_error(text: &str) -> String {
    read(text)
        .1
        .unwrap_or(UNKNOWN)
        .trim_end_matches('.')
        .to_string()
}

/// [`brief_error`] for a model on this computer, when another one goes on.
pub fn brief_here(text: &str, here: Here) -> String {
    let sentence = match here_sentence(text, here) {
        Some(TOO_LONG) => TOO_LONG,
        // Only a server that is a gateway says these.
        Some(
            of_a_service @ (OUT_OF_CREDIT | LIMITING | NO_ACCESS | MODEL_NOT_ALLOWED
            | REGION_NOT_ALLOWED | BLOCKED),
        ) => of_a_service,
        _ => HERE_QUIET,
    };
    sentence.trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers as the supported services write them, with the sentence each must give.
    #[test]
    fn real_provider_answers_read_as_what_they_mean() {
        #[rustfmt::skip]
        let table: &[(u16, &str, &str)] = &[
            // A gateway with an empty account: the trial of 22/12.
            (403, r#"{"error":{"message":"Insufficient account balance"}}"#, OUT_OF_CREDIT),
            (503, r#"{"error":{"message":"auth_unavailable: no auth available (providers=codex, model=x): quota cooldown"}}"#, OUT_OF_CREDIT),
            (503, r#"{"error":{"message":"auth_unavailable: no auth available (providers=codex, model=x)"}}"#, NO_ACCESS),
            (503, r#"{"error":{"message":"All credentials for model x are cooling down"}}"#, LIMITING),
            // OpenAI
            (429, r#"{"error":{"message":"You exceeded your current quota, please check your plan and billing details.","type":"insufficient_quota"}}"#, OUT_OF_CREDIT),
            (429, r#"{"error":{"message":"Rate limit reached for gpt-x in organization org-x on requests per min (RPM). Add a payment method at https://platform.openai.com/account/billing."}}"#, LIMITING),
            (429, r#"{"error":{"code":"organization_spend_limit_exceeded","message":"Organization spend limit reached"}}"#, OUT_OF_CREDIT),
            (401, r#"{"error":{"message":"Incorrect API key provided: sk-abc***xyz.","code":"invalid_api_key"}}"#, KEY_REFUSED),
            (403, r#"{"error":{"message":"Country, region, or territory not supported","code":"unsupported_country_region_territory"}}"#, REGION_NOT_ALLOWED),
            (403, r#"{"error":{"message":"Project proj_x does not have access to model gpt-x","code":"model_not_found"}}"#, MODEL_NOT_ALLOWED),
            // Anthropic
            (400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low to access the Anthropic API."}}"#, OUT_OF_CREDIT),
            (402, r#"{"type":"error","error":{"type":"billing_error","message":"Check your payment details."}}"#, OUT_OF_CREDIT),
            (401, r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#, KEY_REFUSED),
            (403, r#"{"type":"error","error":{"type":"permission_error","message":"Your API key does not have permission to use the specified resource."}}"#, REFUSED),
            (429, r#"{"type":"error","error":{"type":"rate_limit_error","message":"Number of request tokens has exceeded your per-minute rate limit"}}"#, LIMITING),
            (429, r#"{"type":"error","error":{"type":"rate_limit_error","message":"You have reached your monthly spend cap."}}"#, OUT_OF_CREDIT),
            (529, r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, TROUBLE),
            // Gemini
            (429, r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"Resource has been exhausted (e.g. check quota)."}}"#, LIMITING),
            (429, r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"You exceeded your current quota, please check your plan and billing details. Please retry in 32.5s."}}"#, LIMITING),
            (400, r#"{"error":{"status":"INVALID_ARGUMENT","message":"API key not valid. Please pass a valid API key."}}"#, KEY_REFUSED),
            (400, r#"{"error":{"status":"FAILED_PRECONDITION","message":"User location is not supported for the API use."}}"#, REGION_NOT_ALLOWED),
            (403, r#"{"error":{"status":"PERMISSION_DENIED","message":"Your API key was reported as leaked. Please use another API key."}}"#, KEY_REFUSED),
            // DeepSeek, OpenRouter, xAI
            (402, r#"{"error":{"message":"Insufficient Balance"}}"#, OUT_OF_CREDIT),
            (401, r#"{"error":{"message":"Authentication Fails (no such user)"}}"#, KEY_REFUSED),
            (503, r#"{"error":{"message":"Server overloaded"}}"#, TROUBLE),
            (402, r#"{"error":{"code":402,"message":"Your account or API key has insufficient credits."}}"#, OUT_OF_CREDIT),
            (403, r#"{"error":{"code":403,"message":"Input was flagged by moderation"}}"#, BLOCKED),
            (403, r#"{"code":"The caller does not have permission","error":"Your newly created team doesn't have any credits yet."}"#, OUT_OF_CREDIT),
            (403, "", REFUSED),
            (401, "", KEY_REFUSED),
            (429, "", LIMITING),
            (400, r#"{"message":"maximum context length is 8192 tokens"}"#, TOO_LONG),
            (400, r#"{"error":{"message":"prompt is too long: 1220192 tokens > 1000000 maximum"}}"#, TOO_LONG),
            (400, r#"{"message":"unknown field"}"#, UNKNOWN),
        ];
        for (status, body, sentence) in table {
            let raw = format!("ProviderResponseError: status {status}: {body}");
            let shown = answer_error(&raw);
            assert!(
                shown.starts_with(&format!("{sentence} (HTTP {status}: ")),
                "{raw}\n{shown}"
            );
        }
    }

    #[test]
    fn a_model_on_this_computer_has_no_provider() {
        use Here::*;
        #[rustfmt::skip]
        let table: &[(&str, Option<&str>, Option<&str>)] = &[
            // The server ended during the reply.
            ("HttpError: Http client error: error decoding response body", Some(HERE_STOPPED), Some(HERE_SILENT)),
            ("HttpError: Stream ended", Some(HERE_STOPPED), Some(HERE_SILENT)),
            ("HttpError: error sending request for url (http://127.0.0.1:4242/v1/chat/completions)", Some(HERE_STOPPED), Some(HERE_SILENT)),
            ("The local model server stopped unexpectedly.\nkilled", Some(HERE_STOPPED), Some(HERE_SILENT)),
            ("The local model server did not get ready in 120 seconds.\nloading", Some(HERE_NOT_STARTED), Some(HERE_NOT_STARTED)),
            // It answered with an error.
            ("ProviderResponseError: status 500: {\"error\":{\"message\":\"Compute error.\"}}", Some(HERE_COULD_NOT), Some(HERE_COULD_NOT)),
            ("ProviderResponseError: status 503: {\"error\":{\"message\":\"Loading model\"}}", Some(HERE_COULD_NOT), Some(HERE_COULD_NOT)),
            ("ProviderResponseError: status 401: {}", Some(HERE_COULD_NOT), Some(HERE_KEY)),
            ("ProviderResponseError: status 400: {\"error\":{\"message\":\"the request exceeds the available context size, try increasing it\"}}", Some(TOO_LONG), Some(TOO_LONG)),
            // A gateway on this computer to a service on the internet.
            ("ProviderResponseError: status 402: {}", Some(HERE_COULD_NOT), Some(OUT_OF_CREDIT)),
            // Not the model's failure.
            ("could not write chat.json: No space left on device (os error 28)", None, None),
        ];
        for (raw, built_in, own) in table {
            for (here, sentence) in [(BuiltIn, built_in), (OwnServer, own)] {
                let shown = here_error(raw, here);
                assert_eq!(shown.is_some(), sentence.is_some(), "{raw}");
                if let (Some(shown), Some(sentence)) = (shown, sentence) {
                    assert!(
                        shown.starts_with(&format!("{sentence} (")),
                        "{raw}\n{shown}"
                    );
                }
            }
        }
        let quiet = HERE_QUIET.trim_end_matches('.');
        for raw in [
            "HttpError: Stream ended",
            "ProviderResponseError: status 500: {}",
        ] {
            assert_eq!(brief_here(raw, BuiltIn), quiet);
            assert_eq!(brief_here(raw, OwnServer), quiet);
        }
        let unpaid = "ProviderResponseError: status 402: {}";
        assert_eq!(brief_here(unpaid, BuiltIn), quiet);
        assert_eq!(brief_here(unpaid, OwnServer), brief_error(unpaid));
        for sentence in SENTENCES.iter().filter(|s| s.contains("this computer")) {
            assert!(!sentence.contains("provider") && !sentence.contains("service"));
        }
        let crashed = "The local model server stopped unexpectedly.\nout of memory";
        let said = here_error(crashed, BuiltIn).unwrap();
        assert!(
            said.ends_with("\nout of memory)"),
            "its last words stay: {said}"
        );
    }

    #[test]
    fn only_time_mends_some_failures() {
        use Standing::*;
        for (text, expected) in [
            ("connection reset by peer", MayPass),
            ("the stream sent nothing for 30s", MayPass),
            ("ProviderResponseError: status 408: {}", MayPass),
            ("ProviderResponseError: status 429: {\"error\":{\"message\":\"Rate limit reached\"}}", MayPass),
            ("ProviderResponseError: status 529: {\"error\":{\"message\":\"Overloaded\"}}", MayPass),
            ("ProviderResponseError: status 502: <html>", MayPass),
            // Out of credit, whatever status it comes with.
            ("ProviderResponseError: status 429: {\"error\":{\"code\":\"insufficient_quota\"}}", NeedsPerson),
            ("ProviderResponseError: status 503: {\"error\":{\"message\":\"auth_unavailable: quota cooldown\"}}", NeedsPerson),
            ("ProviderResponseError: status 401: {}", NeedsPerson),
            ("ProviderResponseError: status 403: {\"code\":\"model_not_found\"}", NeedsPerson),
            ("ProviderResponseError: status 400: {\"message\":\"maximum context length\"}", Request),
            ("ProviderResponseError: status 400: {\"message\":\"unknown field\"}", Request),
        ] {
            assert_eq!(standing(text).0, expected, "{text}");
        }
    }

    #[test]
    fn an_error_that_is_not_a_services_keeps_its_words() {
        for raw in [
            "connection reset by peer",
            "could not write the file: Disk quota exceeded (os error 122)",
            "the load balancer closed the connection",
        ] {
            assert_eq!(short_error(raw), raw);
        }
    }

    #[test]
    fn an_empty_account_is_told_apart_from_a_limit_that_passes() {
        let empty = r#"ProviderResponseError: status 429: {"error":{"code":"insufficient_quota"}}"#;
        let limit =
            r#"ProviderResponseError: status 429: {"error":{"message":"Rate limit reached"}}"#;
        assert!(is_out_of_credit(empty) && is_out_of_credit(&short_error(empty)));
        assert!(!is_out_of_credit(limit) && !is_out_of_credit(&short_error(limit)));
    }

    #[test]
    fn details_carry_no_key_token_or_private_address() {
        let key = format!("sk-{}", "a1".repeat(20));
        let google = format!("AIza{}", "b2".repeat(18));
        let raw = format!(
            "error sending request for url (http://me:pw@192.168.1.20:8317/v1?key={google}) Bearer {key}"
        );
        let shown = short_error(&raw);
        for secret in [key.as_str(), google.as_str(), "me:pw", "192.168.1.20"] {
            assert!(!shown.contains(secret), "{shown}");
        }
        assert!(scrub("http://localhost:8080 and 8.8.8.8").contains("localhost:8080 and 8.8.8.8"));
    }
}
