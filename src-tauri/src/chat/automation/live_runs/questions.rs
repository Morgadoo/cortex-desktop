//! One active terminal card. Both surfaces compete for the same single-use sender.
use super::{DecisionSource, Recorder};
use crate::chat::{
    approval::{self, Who, Why},
    remote_approval::{self, Card, Courier, Remote, Settled},
    tools::ChatTool,
};
use crate::tools::registry::ApprovalDecision;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    io::IsTerminal,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{oneshot, watch};

struct Registry {
    recorder: Recorder,
    detail: Value,
}

impl Courier for Registry {
    fn offer(&self, card: Card) {
        let mut detail = self.detail.clone();
        detail["requestId"] = card.request_id.into();
        self.recorder.card(Some(detail.clone()), None);
        self.recorder
            .log_control(json!({"type":"approval_requested","card":detail}));
    }
    fn settle(&self, id: &str, settled: Settled) {
        let who = match settled {
            Settled::Expired => DecisionSource::Clock,
            Settled::ApprovedThere | Settled::RefusedThere => DecisionSource::Terminal,
            _ => DecisionSource::App,
        };
        self.recorder.card(None, Some(who));
        self.recorder.log_control(json!({"type":"approval_settled","requestId":id,"who":who,"approved":matches!(settled,Settled::ApprovedInApp|Settled::ApprovedThere)}));
    }
}

struct Answer {
    who: Who,
    yes: bool,
    always: bool,
}
struct Pending {
    id: String,
    tx: oneshot::Sender<Answer>,
    deadline: Instant,
}

pub(super) struct Questions {
    dir: Option<PathBuf>,
    conversation: String,
    recorder: Option<Recorder>,
    wait: Duration,
    cancel: watch::Receiver<bool>,
    grants: tokio::sync::Mutex<HashSet<String>>,
    pending: Mutex<Option<Pending>>,
}

impl Questions {
    pub(super) fn new(
        dir: Option<PathBuf>,
        conversation: &str,
        recorder: Option<Recorder>,
        wait: Duration,
        cancel: watch::Receiver<bool>,
    ) -> Self {
        Self {
            dir,
            conversation: conversation.into(),
            recorder,
            wait,
            cancel,
            grants: Default::default(),
            pending: Default::default(),
        }
    }

    pub(super) fn answer(&self, id: &str, yes: bool, always: bool) -> bool {
        self.deliver(
            id,
            Answer {
                who: Who::App,
                yes,
                always,
            },
        )
    }

    fn deliver(&self, id: &str, answer: Answer) -> bool {
        let mut slot = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        if !slot
            .as_ref()
            .is_some_and(|p| p.id == id && Instant::now() < p.deadline)
            || *self.cancel.borrow()
        {
            return false;
        }
        slot.take().is_some_and(|p| p.tx.send(answer).is_ok())
    }

    pub(super) async fn ask(&self, tool: &ChatTool, input: &Value, why: &Why) -> ApprovalDecision {
        let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
        self.ask_with_prompt(tool, input, why, terminal.then_some(prompt))
            .await
    }

    async fn ask_with_prompt(
        &self,
        tool: &ChatTool,
        input: &Value,
        why: &Why,
        prompt: Option<fn(&str, &str, &str)>,
    ) -> ApprovalDecision {
        // Parallel tool calls get distinct cards, one at a time on the same terminal.
        let mut grants = self.grants.lock().await;
        let id = remote_approval::token();
        let (card, receipt) = approval::Receipt::prepare(
            self.dir.as_deref(),
            &id,
            tool,
            input,
            why,
            Some(&self.conversation),
        );
        let repeatable = !card.confidential
            && !card.irreversible
            && !why.task
            && !why.once_only
            && why.untrusted.is_none()
            && why.decisor.is_none()
            && why.note.is_none();
        if *self.cancel.borrow() {
            return ApprovalDecision::Deny;
        }
        if repeatable && grants.contains(&tool.name) {
            return ApprovalDecision::Once;
        }
        let mut cancel = self.cancel.clone();
        if prompt.is_none() && (self.recorder.is_none() || card.confidential) {
            return ApprovalDecision::Deny;
        }
        let mut detail = json!({"action":card.action,"repeatable":repeatable});
        let mask = |s: &str| {
            cortex_kernel::privacy::mask_secrets(&crate::chat::vault::mask(
                s,
                &crate::chat::vault::current(),
            ))
            .0
        };
        let arguments = mask(&input.to_string());
        let said = why.summary().unwrap_or_default();
        let risk = cortex_kernel::approval::risk(tool, input).filter(|risk| !said.contains(risk));
        let parts: Vec<&str> = risk
            .into_iter()
            .chain([said.as_str()].into_iter().filter(|said| !said.is_empty()))
            .collect();
        let reason = mask(&parts.join("; "));
        if !card.confidential {
            detail["arguments"] = json!(arguments);
            detail["reason"] = json!(reason);
        }
        if let Some(show) = prompt {
            show(&tool.name, &arguments, &reason);
        }
        let remote = Remote::default();
        if let Some(recorder) = self.recorder.as_ref().filter(|_| !card.confidential) {
            remote.set_courier(Some(Arc::new(Registry {
                recorder: recorder.clone(),
                detail,
            })));
        }
        let start = Instant::now();
        let (tx, mut rx) = oneshot::channel();
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(Pending {
            id: id.clone(),
            tx,
            deadline: start + self.wait,
        });
        remote.offer(Some(&self.conversation), || card);
        let answer = loop {
            tokio::select! {biased;
                Ok(a)=&mut rx=>break a,
                _=cancel.changed()=>break Answer{who:Who::Clock,yes:false,always:false},
                _=tokio::time::sleep(self.wait.saturating_sub(start.elapsed()))=>break Answer{who:Who::Clock,yes:false,always:false},
                _=tokio::time::sleep(Duration::from_millis(50)),if prompt.is_some()=>{
                    if let Some(yes)=read_answer(){self.deliver(&id,Answer{who:Who::Terminal,yes,always:false});}
                }
            }
        };
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let decision = if answer.yes {
            ApprovalDecision::Once
        } else {
            ApprovalDecision::Deny
        };
        if answer.yes && answer.always && repeatable {
            grants.insert(tool.name.clone());
        }
        if answer.who == Who::Terminal {
            remote.answered_here(&id);
        }
        remote.settle(&id, decision, answer.who == Who::Clock);
        if answer.who == Who::App {
            eprintln!("Cortex: decided in the app.");
        }
        if let Some(dir) = &self.dir {
            receipt.record(
                dir,
                if answer.yes && answer.always && repeatable {
                    ApprovalDecision::Always
                } else {
                    decision
                },
                answer.who,
                start.elapsed(),
            );
        }
        decision
    }
}

fn prompt(name: &str, arguments: &str, reason: &str) {
    // A line typed before this card (including a late yes to the previous one)
    // must never approve a different step.
    discard_typeahead();
    eprintln!("Cortex: {name:?} {arguments} {reason:?} [y/N]");
}

// Never leave a blocking stdin worker behind to consume the next chat message.
#[cfg(unix)]
fn discard_typeahead() {
    // SAFETY: stdin is a terminal and the input queue selector is valid.
    unsafe {
        libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH);
    }
}

#[cfg(windows)]
fn discard_typeahead() {
    while read_answer().is_some() {}
}

#[cfg(unix)]
fn read_answer() -> Option<bool> {
    let mut fd = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: fd is one initialized pollfd, borrowed for the synchronous call.
    if unsafe { libc::poll(&mut fd, 1, 0) } <= 0 || fd.revents & libc::POLLIN == 0 {
        return None;
    }
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).ok()?;
    Some(line.trim().eq_ignore_ascii_case("y"))
}

#[cfg(windows)]
fn read_answer() -> Option<bool> {
    unsafe extern "C" {
        fn _kbhit() -> i32;
        fn _getch() -> i32;
    }
    // SAFETY: these CRT console functions take no pointers; stdin is a terminal.
    unsafe { (_kbhit() != 0).then(|| matches!(_getch(), 89 | 121)) }
}

#[cfg(test)]
mod tests;
