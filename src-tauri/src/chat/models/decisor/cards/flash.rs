//! No logged decision pipeline, chat fallback, download, or external endpoint for drafts.
use super::{
    batch::{batch, marks},
    Card, Cards, REGISTRY,
};
use crate::chat::{
    decisor::{systemone, State},
    egress, local_models as models,
};
use serde_json::Value;
use std::time::Duration;

fn endpoint() -> Option<(String, String)> {
    if models::decisor_model() != models::device::DecisorModel::Flash
        || !models::installed(&models::root().ok()?, models::FLASH)
    {
        return None;
    }
    let (model, url, key) = models::decisor_server(models::FLASH)?;
    (model == models::FLASH).then_some((url, key))
}

async fn ask(body: Value, timeout: Duration) -> Option<Value> {
    let (url, key) = endpoint()?;
    // Drafts only go to the managed server on this computer, never a proxy or redirect target.
    egress::only_here()
        .client(&url, timeout)
        .ok()?
        .direct()
        .post(format!("{url}/v1/systemone"))
        .bearer(&egress::Key::new(&key, &url)?)
        .json(&body)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()
}

impl Cards {
    fn flash_choice(&self, reply: &Value) -> Option<(Card, f64)> {
        let scores = systemone::read(reply, &self.question).ok()?;
        if (scores.iter().sum::<f64>() - 1.).abs() > 0.01 {
            return None;
        }
        let i = scores
            .iter()
            .position(|p| *p >= self.question.threshold && *p <= 1.)?;
        (REGISTRY[i].id != Card::None).then_some((REGISTRY[i].id, scores[i]))
    }

    pub(crate) async fn preview(&self, text: &str) -> Option<(Card, f64, bool)> {
        if let Some((card, p)) = self.suggest(text) {
            return Some((card, p, false));
        }
        if text.len() > 4096
            || text.split_whitespace().take(3).count() < 3
            || text.contains('?')
            || self.chat_starts.contains(super::words(text).first()?)
        {
            return None;
        }
        let body = systemone::request(&State::text(text), &self.question);
        let (card, p) = self.flash_choice(&ask(body, Duration::from_secs(8)).await?)?;
        Some((card, p, true))
    }
}

pub(crate) async fn relevant(query: &str, docs: &[String]) -> Option<Vec<bool>> {
    if query.trim().is_empty() || query.len() > 512 || docs.is_empty() || docs.len() > 24 {
        return None;
    }
    // An accepted multi-question search needs more CPU time than one draft.
    let reply = ask(batch(query, docs), Duration::from_secs(60)).await?;
    reply["answers"].as_object()?;
    Some(marks(&reply, docs.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PHRASES: &[(Card, &str)] = &[
        (
            Card::Routine,
            "Give me a nudge to call the dentist tomorrow",
        ),
        (Card::Note, "Jot down a note about the ferry tickets"),
        (Card::Calendar, "Block out time for a meeting at noon"),
        (Card::Private, "Keep this conversation on this device only"),
        (Card::Search, "Dig through my chats for ferry tickets"),
        (Card::Note, "Aponta numa nota a lista de compras"),
        (Card::Calendar, "Reserva uma hora na agenda para a reunião"),
        (Card::Search, "Vê nas minhas conversas se há bilhetes"),
    ];

    #[test]
    fn flash_requires_one_confident_known_card() {
        let cards = Cards::default();
        let mut probabilities = json!({});
        for opt in &cards.question.options {
            probabilities[opt.name.as_str()] = json!(0.0);
        }
        let mut reply = json!({"answers":{"composer_card":{"probabilities":probabilities}}});
        for (note, chat, expected) in [
            (0.92, 0.08, Some((Card::Note, 0.92))),
            (0.5, 0.5, None),
            (0.01, 0.99, None),
            (0.9, 0.9, None),
        ] {
            let scores = &mut reply["answers"]["composer_card"]["probabilities"];
            scores["Note"] = json!(note);
            scores["None"] = json!(chat);
            assert_eq!(cards.flash_choice(&reply), expected);
        }
        assert_eq!(cards.flash_choice(&json!({})), None);
    }

    #[tokio::test]
    async fn no_installed_model_keeps_the_lexical_path() {
        let cards = Cards::default();
        assert_eq!(
            cards.preview("book a meeting tomorrow").await.unwrap().0,
            Card::Calendar
        );
        assert!(cards.preview("explain private mode").await.is_none());
        assert!(cards.preview("schedule a meeting?").await.is_none());
        assert!(relevant("rail", &["Chat: rail".into()]).await.is_none());
    }

    #[tokio::test]
    #[ignore = "requires an explicitly configured local Flash profile; run alone"]
    async fn measure_flash_paraphrases() {
        let root = std::env::var_os("CORTEX_FLASH_TEST_DATA").expect("set the test data directory");
        models::init(std::path::Path::new(&root));
        struct Shutdown;
        impl Drop for Shutdown {
            fn drop(&mut self) {
                models::shutdown();
            }
        }
        let _shutdown = Shutdown;
        assert_eq!(models::decisor_model(), models::device::DecisorModel::Flash);
        assert!(models::installed(&models::root().unwrap(), models::FLASH));
        tokio::time::timeout(std::time::Duration::from_secs(120), async {
            while endpoint().is_none() {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
        })
        .await
        .expect("Flash not ready");
        let cards = Cards::default();
        let mut base = 0;
        let mut augmented = 0;
        for &(expected, text) in PHRASES {
            base += usize::from(cards.suggest(text).is_some_and(|v| v.0 == expected));
            augmented += usize::from(cards.preview(text).await.is_some_and(|v| v.0 == expected));
        }
        println!(
            "lexical {base}/{}; with Flash {augmented}/{}",
            PHRASES.len(),
            PHRASES.len()
        );
        let docs = vec![
            "Chat: train ticket to Lisbon".into(),
            "Note: chocolate cake recipe".into(),
            "File: Lisbon train tickets.pdf".into(),
        ];
        let start = std::time::Instant::now();
        let selected = relevant("train tickets to Lisbon", &docs).await;
        println!("candidate mask: {selected:?} in {:?}", start.elapsed());
        assert_eq!(selected, Some(vec![true, false, true]));
        assert!(augmented > base);
    }
}
