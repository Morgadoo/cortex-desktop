//! How a worker's failed turn is told: to the model in its report, and to the person in its row.

use cortex_kernel::{context, provider_error};

/// Why a worker's turn failed, for its report: a model service's error as the sentence it means.
pub(super) fn said_plainly(error: &str) -> String {
    if error.contains("ProviderResponseError") {
        context::answer_error(error)
    } else {
        context::scrub(error)
    }
}

/// The failed worker's row: a service's error as its translated sentence, without its words.
pub(super) fn row_reason(report: &str, ui_text: &dyn Fn(&str) -> String) -> String {
    provider_error::SENTENCES
        .iter()
        .find(|sentence| report.starts_with(**sentence))
        .map_or_else(|| super::short(report, 120), |sentence| ui_text(sentence))
}
