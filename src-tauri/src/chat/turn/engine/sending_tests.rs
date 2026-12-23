//! What a routine or a messenger may send, and do on websites, when nobody is there to answer
//! (change `automatic-scope-unattended`), by what its person switched on. Each row is one call and
//! each column one way to set it up, driven through a whole turn as in `policy_tests.rs`.

use serde_json::json;

use super::policy_tests::{answer, case, possible, shell, Case, Need, Surface, Switches};
use crate::chat::webpage;

/// Neither switch, "Allow changes" alone, "Send messages and act on websites" alone, both.
const SWITCHES: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

/// A routine that refuses and continues, one that pauses, and a messenger, each with [`SWITCHES`].
fn columns() -> Vec<Surface> {
    let set = |pauses: bool| {
        SWITCHES.map(|(changes, sends)| Switches {
            changes,
            sends,
            pauses,
        })
    };
    let routines = [set(false), set(true)].concat();
    let messages = set(false).map(Surface::Message);
    let routines = routines.into_iter().map(Surface::Routine);
    routines.chain(messages).collect()
}

fn cases() -> Vec<Case> {
    let site = || json!({ "url": "https://example.invalid" });
    let post = || json!({ "url": "https://example.invalid", "method": "POST" });
    let send = |what, needs, expected| case(what, "email__send_email", json!({}), needs, expected);
    let request = |what, needs, expected| case(what, "browser__fetch", post(), needs, expected);
    let act = |what, needs, expected| case(what, webpage::BROWSER_ACT, site(), needs, expected);
    vec![
        send("send", Need::Nothing, "NRNRARARNRNR"),
        send(
            "send, after content from outside",
            Need::Read,
            "NRNRARARNRNR",
        ),
        request("web request that sends", Need::Nothing, "NRNRARARNRNR"),
        request(
            "the same, after content from outside",
            Need::Read,
            "NRNRARARNRNR",
        ),
        act("website", Need::Browser, "NRNRKRKRNRNR"),
        act(
            "website, after its own pages",
            Need::OwnPages,
            "NRNRKRKRNRNR",
        ),
        act(
            "website, after content from somewhere else",
            Need::PagesThenRead,
            "NRNRKRKRNRNR",
        ),
        case(
            "push",
            "bash__run",
            shell("git push origin HEAD"),
            Need::Nothing,
            "NNNNAAAANNNN",
        ),
        case(
            "pay",
            "shop__pay_invoice",
            json!({}),
            Need::Nothing,
            "NNNNAAAANNNN",
        ),
        case(
            "change a service",
            "mcp-tracker__create_issue",
            json!({}),
            Need::Nothing,
            "NNNNKKKKNNNN",
        ),
        case(
            "delete a task",
            "delete_todo",
            json!({ "id": "x" }),
            Need::Nothing,
            "NNNNAAAANNNN",
        ),
        case(
            "edit",
            "filesystem__fs_write",
            json!({ "path": "notes.txt", "content": "x" }),
            Need::Sandbox,
            "NRNRKRKRNRNR",
        ),
        case(
            "command",
            "bash__run",
            shell("npm test"),
            Need::Sandbox,
            "NRNRKRKRNRNR",
        ),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn each_switch_lets_through_what_it_says() {
    let rows: Vec<_> = (cases().into_iter().filter(possible))
        .map(|case| {
            tokio::spawn(async move {
                let mut row = String::new();
                for column in columns() {
                    row.extend(answer(&case, column).await);
                }
                (case.what, case.expected, row)
            })
        })
        .collect();
    let mut wrong = Vec::new();
    for row in rows {
        let (what, expected, row) = row.await.unwrap();
        if row != expected {
            wrong.push(format!("{what}: the table says {expected}, the app {row}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
