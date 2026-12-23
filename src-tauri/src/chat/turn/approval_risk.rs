//! The Decisor's say in approvals (R5.9, report 05 §4.5): before a call the approval mode would
//! let run, it is asked how risky the call is, and a risky answer adds a card.
//!
//! It can only add one. The gate is `cortex_kernel::approval::with_decisor`, the stricter of
//! the rules' gate and the Decisor's, so nothing the Decisor returns lets through a call the
//! rules ask about; it is not even asked about those. A Decisor that fails, panics or takes
//! longer than [`DECISOR_WAIT`] gives no score, which leaves the rules' gate as it was.
//!
//! Only heuristics and the local model the sidecar already serves are asked, never the cloud:
//! a tool's input can hold personal data, and the answer must come within a few hundred
//! milliseconds.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use cortex_kernel::approval::{
    reads_only, with_decisor, ApprovalMode, Level, RiskLevel, RiskScore,
};
use serde_json::Value;

use crate::chat::models::decisor::{self, local::SidecarSource, Decisor, Tier};
use crate::chat::tools::ChatTool;

/// How long a call waits for the Decisor before going on without it.
pub(in crate::chat::turn) const DECISOR_WAIT: Duration = Duration::from_millis(400);

/// The gate a call meets, and the level the Decisor raised it for, if it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::chat::turn) struct Assessed {
    pub level: Level,
    pub decisor: Option<RiskLevel>,
}

/// The Decisor approvals use: R5.8's guard (heuristics, and the local model only if one is
/// already being served; never the cloud). Its decisions go to its log (a hash of the action,
/// never the text) unless the chat is temporary.
pub(in crate::chat::turn) fn decisor(config_dir: Option<&Path>, record: bool) -> Arc<Decisor> {
    Arc::new(match config_dir {
        Some(dir) => decisor::routing::deciders(dir, None, record).guard,
        None => Decisor::new().with_local(Arc::new(SidecarSource)),
    })
}

/// Whether there is anything for the Decisor to raise: a call that can change something, that
/// the rules let run, in a mode where someone is watching to answer a card.
fn consulted(base: Level, tool: &ChatTool, input: &Value, mode: ApprovalMode) -> bool {
    base == Level::Allow
        && !mode.unattended()
        && mode != ApprovalMode::Plan
        && !(tool.read_only || tool.connector_id.is_none() || reads_only(tool, input))
}

/// The gate for a call whose rules say `base`, once the Decisor has had its say.
pub(in crate::chat::turn) async fn assess(
    decisor: Arc<Decisor>,
    base: Level,
    tool: &ChatTool,
    input: &Value,
    mode: ApprovalMode,
) -> Assessed {
    if !consulted(base, tool, input, mode) {
        return Assessed {
            level: base,
            decisor: None,
        };
    }
    let state = decisor::risk::state(&tool.name, input);
    // Its own task, so a panic in a tier is an answer like any failure, and a late one is
    // stopped rather than left writing to the log.
    let task = tokio::spawn(async move { score(&decisor, &state).await });
    let abort = task.abort_handle();
    let score = match tokio::time::timeout(DECISOR_WAIT, task).await {
        Ok(Ok(score)) => score,
        Ok(Err(_)) => None,
        Err(_) => {
            abort.abort();
            None
        }
    };
    let level = with_decisor(base, score.as_ref());
    Assessed {
        level,
        decisor: if level > base {
            score.as_ref().and_then(RiskScore::raise)
        } else {
            None
        },
    }
}

/// The Decisor's probabilities, or `None` when no tier answered.
async fn score(decisor: &Decisor, state: &decisor::State) -> Option<RiskScore> {
    let answer = decisor.ask::<RiskLevel>(state).await;
    if answer.tier == Tier::None {
        return None;
    }
    let mut probabilities = [0.0; 4];
    for (level, p) in answer.probabilities {
        probabilities[level as usize] = p;
    }
    Some(RiskScore { probabilities })
}

#[cfg(test)]
mod tests;
