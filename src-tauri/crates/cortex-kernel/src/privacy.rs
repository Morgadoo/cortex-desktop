//! The privacy filter: personal data is swapped for placeholders before a request leaves for a
//! cloud provider, and swapped back in the reply. Emails, phone numbers, IBANs and card numbers in
//! what the user typed are replaced with `[EMAIL_1]`-style placeholders in the request only.

use std::sync::OnceLock;

use regex::Regex;
use rig_core::completion::message::{AssistantContent, Message, ToolFunction, UserContent};
use serde_json::{Map, Value};

fn patterns() -> &'static [(&'static str, Regex)] {
    static PATTERNS: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        vec![
            (
                "EMAIL",
                Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").expect("email"),
            ),
            (
                "IBAN",
                Regex::new(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,4})?\b")
                    .expect("iban"),
            ),
            ("CARD", Regex::new(r"\b(?:\d[ -]?){13,19}\b").expect("card")),
            (
                "PHONE",
                Regex::new(r"(?:\+\d{1,3}[ .-]?)?(?:\(?\d{2,4}\)?[ .-]?){2,4}\d{3,4}\b")
                    .expect("phone"),
            ),
        ]
    })
}

/// The kinds of sensitive data in `text` that do not belong in saved knowledge: card numbers,
/// bank accounts, and secrets (passwords, PINs, API keys and tokens).
pub fn sensitive_kinds(text: &str) -> Vec<&'static str> {
    static SECRET: OnceLock<Regex> = OnceLock::new();
    let secret = SECRET.get_or_init(|| {
        Regex::new(r"(?i)\b(password|passwd|passcode|pin|api[ _-]?key|secret|token|senha|palavra-passe)\b\s*(is|é|:|=)\s*\S{3,}|\b(sk|pk|rk)-[A-Za-z0-9_-]{16,}|\bgh[pousr]_[A-Za-z0-9]{20,}|\bAKIA[0-9A-Z]{16}\b|\bxox[abp]-[A-Za-z0-9-]{10,}").expect("secret")
    });
    let mut out = Vec::new();
    for (kind, re) in patterns() {
        let hit = re.find_iter(text).any(|m| match *kind {
            "CARD" => m.as_str().chars().filter(char::is_ascii_digit).count() >= 13,
            "IBAN" => true,
            _ => false,
        });
        if hit {
            out.push(if *kind == "CARD" {
                "a card number"
            } else {
                "a bank account number"
            });
        }
    }
    // An IBAN's digits also read as a card number; it is one thing.
    if out.contains(&"a bank account number") {
        out.retain(|k| *k != "a card number");
    }
    if secret.is_match(text) {
        out.push("a password, key or token");
    }
    out
}

pub const SECRET_REMOVED: &str = "[secret removed]";

/// Scans a tool's output for secrets and masks them: API keys and tokens by their shape
/// (`sk-…`, `ghp_…`, `AKIA…`, `xoxb-…`, JWTs, private key blocks) and the value after a
/// `password:`, `token=` or similar label. Returns the masked text and how many were masked.
pub fn mask_secrets(text: &str) -> (String, usize) {
    static SHAPED: OnceLock<Regex> = OnceLock::new();
    static LABELLED: OnceLock<Regex> = OnceLock::new();
    let shaped = SHAPED.get_or_init(|| {
        Regex::new(
            r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----|\b(?:sk|pk|rk)-[A-Za-z0-9_-]{16,}|\bgh[pousr]_[A-Za-z0-9]{20,}|\bAKIA[0-9A-Z]{16}\b|\bxox[abp]-[A-Za-z0-9-]{10,}|\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}",
        )
        .expect("shaped secrets")
    });
    let labelled = LABELLED.get_or_init(|| {
        Regex::new(r#"(?i)\b(password|passwd|passcode|api[ _-]?key|secret|token|access[ _-]?key)("?\s*[:=]\s*"?)([^\s",}]{3,})"#)
            .expect("labelled secrets")
    });
    let mut count = 0;
    let out = shaped.replace_all(text, |_: &regex::Captures| {
        count += 1;
        SECRET_REMOVED
    });
    let out = labelled
        .replace_all(&out, |c: &regex::Captures| {
            if &c[3] == SECRET_REMOVED || c[3].starts_with("[secret") {
                return c[0].to_string();
            }
            count += 1;
            format!("{}{}{SECRET_REMOVED}", &c[1], &c[2])
        })
        .into_owned();
    (out, count)
}

/// The placeholders of one request, so the reply can be restored.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Redactions {
    /// (placeholder, original), in the order they were made.
    pub pairs: Vec<(String, String)>,
}

impl Redactions {
    fn placeholder(&mut self, kind: &str, original: &str) -> String {
        if let Some((p, _)) = self.pairs.iter().find(|(_, o)| o == original) {
            return p.clone();
        }
        let n = self
            .pairs
            .iter()
            .filter(|(p, _)| p.starts_with(&format!("[{kind}_")))
            .count()
            + 1;
        let p = format!("[{kind}_{n}]");
        self.pairs.push((p.clone(), original.to_string()));
        p
    }

    /// Replaces personal data in `text`, remembering each placeholder.
    pub fn redact(&mut self, text: &str) -> String {
        let mut out = text.to_string();
        for (kind, re) in patterns() {
            let found: Vec<String> = re
                .find_iter(&out)
                .map(|m| m.as_str().to_string())
                // A phone or card needs enough digits to be one; years and prices are not.
                .filter(|m| {
                    !matches!(*kind, "PHONE" | "CARD")
                        || m.chars().filter(char::is_ascii_digit).count() >= 9
                })
                .collect();
            for original in found {
                let p = self.placeholder(kind, original.trim());
                out = out.replace(original.trim(), &p);
            }
        }
        out
    }

    /// Puts the originals back.
    pub fn restore(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (p, original) in &self.pairs {
            out = out.replace(p, original);
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }
}

/// Redacts what the tools named in `tools` gave back in `messages`: [`redact_messages`] leaves tool
/// results as they are, also when a tool returns what the user wrote or attached.
pub fn redact_results(messages: &mut [Message], tools: &[&str], redactions: &mut Redactions) {
    use rig_core::completion::message::ToolResultContent;
    for message in messages {
        let Message::User { content } = message else {
            continue;
        };
        for part in content.iter_mut() {
            let UserContent::ToolResult(result) = part else {
                continue;
            };
            if !tools.contains(&result.name.as_str()) {
                continue;
            }
            for part in result.content.iter_mut() {
                if let ToolResultContent::Text(text) = part {
                    text.text = redactions.redact(&text.text);
                }
            }
        }
    }
}

/// Changes every text in the arguments of a call, however deep and names of fields included, so
/// that what is redacted for a model is restored for the tool in the same places.
fn change_arguments(call: &mut ToolFunction, change: &mut dyn FnMut(&str) -> String) {
    change_fields(&mut call.arguments, change);
    if let Some(raw) = &mut call.invalid_arguments {
        *raw = change(raw);
    }
}

fn change_fields(fields: &mut Map<String, Value>, change: &mut dyn FnMut(&str) -> String) {
    let changed = std::mem::take(fields).into_iter().map(|(name, mut value)| {
        change_value(&mut value, change);
        (change(&name), value)
    });
    *fields = changed.collect();
}

fn change_value(value: &mut Value, change: &mut dyn FnMut(&str) -> String) {
    match value {
        Value::String(text) => *text = change(text),
        Value::Array(list) => list.iter_mut().for_each(|v| change_value(v, change)),
        Value::Object(fields) => change_fields(fields, change),
        _ => {}
    }
}

/// Redacts the text the user typed in `messages`, also where the model repeats it in a reply or in
/// the arguments of a call (not tool results, which come from the user's own machine and services
/// and are needed verbatim).
pub fn redact_messages(messages: &[Message], redactions: &mut Redactions) -> Vec<Message> {
    messages
        .iter()
        .map(|m| match m {
            Message::User { content } => Message::User {
                content: content
                    .iter()
                    .map(|c| match c {
                        UserContent::Text(t) => UserContent::text(redactions.redact(&t.text)),
                        other => other.clone(),
                    })
                    .collect(),
            },
            Message::Assistant(a) => {
                let mut a = a.clone();
                for c in a.content.iter_mut() {
                    match c {
                        AssistantContent::Text(t) => t.text = redactions.redact(&t.text),
                        AssistantContent::ToolCall(call) => {
                            change_arguments(&mut call.function, &mut |t| redactions.redact(t));
                        }
                        _ => {}
                    }
                }
                Message::Assistant(a)
            }
            other => other.clone(),
        })
        .collect()
}

/// Restores placeholders in a reply before it is stored and shown.
pub fn restore_message(message: Message, redactions: &Redactions) -> Message {
    if redactions.is_empty() {
        return message;
    }
    match message {
        Message::Assistant(mut a) => {
            for c in a.content.iter_mut() {
                match c {
                    AssistantContent::Text(t) => t.text = redactions.restore(&t.text),
                    AssistantContent::ToolCall(call) => {
                        change_arguments(&mut call.function, &mut |t| redactions.restore(t));
                    }
                    _ => {}
                }
            }
            Message::Assistant(a)
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_data_is_replaced_and_restored() {
        let mut r = Redactions::default();
        let text = "Email ana.silva@example.pt or call +351 912 345 678. IBAN PT50 0002 0123 1234 5678 9015 4. Card 4111 1111 1111 1111. Budget 2026: 900 EUR.";
        let redacted = r.redact(text);
        assert!(!redacted.contains("ana.silva@example.pt"), "{redacted}");
        assert!(redacted.contains("[EMAIL_1]"));
        assert!(redacted.contains("[IBAN_1]"), "{redacted}");
        assert!(redacted.contains("[CARD_1]"), "{redacted}");
        assert!(redacted.contains("[PHONE_1]"), "{redacted}");
        assert!(
            redacted.contains("2026") && redacted.contains("900 EUR"),
            "{redacted}"
        );
        assert_eq!(r.restore(&redacted), text);
    }

    #[test]
    fn the_same_value_keeps_its_placeholder() {
        let mut r = Redactions::default();
        let a = r.redact("write to bob@x.org");
        let b = r.redact("bob@x.org again, and amy@y.org");
        assert_eq!(a, "write to [EMAIL_1]");
        assert_eq!(b, "[EMAIL_1] again, and [EMAIL_2]");
    }

    #[test]
    fn messages_are_redacted_and_replies_restored() {
        let mut r = Redactions::default();
        let out = redact_messages(&[Message::user("my mail is jo@z.com")], &mut r);
        assert_eq!(out, vec![Message::user("my mail is [EMAIL_1]")]);
        let reply = restore_message(Message::assistant("I'll write to [EMAIL_1]."), &r);
        assert_eq!(reply, Message::assistant("I'll write to jo@z.com."));
    }

    fn call(arguments: serde_json::Value) -> Message {
        use rig_core::completion::message::{ToolCall, ToolName};
        let function = ToolFunction::new(ToolName::new("send").unwrap(), arguments);
        let call = ToolCall::from_wire("c1", function);
        let content = vec![AssistantContent::ToolCall(call)];
        Message::Assistant(rig_core::completion::message::AssistantMessage::new(
            content,
        ))
    }

    #[test]
    fn a_call_s_arguments_are_redacted_and_restored_in_the_same_places() {
        let typed = Message::user("write to jo@z.com");
        for arguments in [
            serde_json::json!({ "to": "jo@z.com", "n": 2, "urgent": true }),
            serde_json::json!({ "to": ["jo@z.com"], "mail": { "cc": [{ "who": "jo@z.com" }] } }),
            serde_json::json!({ "names": { "jo@z.com": "Jo" } }),
            // Not an object: kept as the text the model wrote.
            serde_json::json!(["jo@z.com"]),
        ] {
            let mut r = Redactions::default();
            let said = [typed.clone(), call(arguments.clone())];
            let sent = redact_messages(&said, &mut r);
            let text = serde_json::to_string(&sent[1]).unwrap();
            assert!(!text.contains("jo@z.com"), "{text}");
            assert!(text.contains("[EMAIL_1]"), "{text}");
            assert_eq!(restore_message(sent[1].clone(), &r), said[1], "{arguments}");
        }
    }

    /// A provider's own copy of a call, which may be signed, goes back only with the call as the
    /// model wrote it: restored for the tool and redacted again, it is that call.
    #[test]
    fn a_provider_s_copy_of_a_call_survives_the_way_there_and_back() {
        let mut r = Redactions::default();
        redact_messages(&[Message::user("write to jo@z.com")], &mut r);
        let Message::Assistant(mut reply) =
            call(serde_json::json!({ "mail": { "to": ["[EMAIL_1]"] } }))
        else {
            unreachable!()
        };
        let signed = serde_json::json!({ "signature": "s1" });
        reply.content = vec![reply.content.remove(0).with_native(signed)];
        let kept = restore_message(Message::Assistant(reply), &r);
        let current = |message: &Message| match message {
            Message::Assistant(a) => a.content[0].native_item().is_some(),
            _ => false,
        };
        assert!(!current(&kept), "the saved chat has the person's own data");
        assert!(current(&redact_messages(&[kept], &mut r)[0]));
    }

    #[test]
    fn sensitive_data_is_recognised() {
        assert_eq!(
            sensitive_kinds("My card is 4111 1111 1111 1111"),
            ["a card number"]
        );
        assert_eq!(
            sensitive_kinds("Rent goes to PT50 0002 0123 1234 5678 9015 4"),
            ["a bank account number"]
        );
        assert_eq!(
            sensitive_kinds("the wifi password is hunter22"),
            ["a password, key or token"]
        );
        assert_eq!(
            sensitive_kinds("use key sk-abcdefghijklmnop1234 for the API"),
            ["a password, key or token"]
        );
        assert!(
            sensitive_kinds("Rita's email is rita@acme.example, phone +351 912 345 678").is_empty()
        );
        assert!(sensitive_kinds("Prefers metric units; born in 1988").is_empty());
    }
    #[test]
    fn secrets_in_tool_output_are_masked() {
        let (out, n) = mask_secrets(
            r#"{"key":"sk-abcdefghijklmnop1234","note":"password: hunter22","gh":"ghp_abcdefghijklmnopqrstuvwxyz12","ok":"plain text 2026"}"#,
        );
        assert_eq!(n, 3, "{out}");
        assert!(
            !out.contains("sk-abcdefghijklmnop1234")
                && !out.contains("hunter22")
                && !out.contains("ghp_")
        );
        assert!(out.contains("password: [secret removed]") && out.contains("plain text 2026"));
        assert!(
            serde_json::from_str::<serde_json::Value>(&out).is_ok(),
            "still JSON: {out}"
        );
        assert_eq!(mask_secrets("nothing to see").1, 0);
    }
}
