//! Each event replaces the open segment. Only audio boundaries advance the transcript.
use super::*;
use axum::extract::ws::{Message, WebSocket};

#[derive(Default)]
struct Agreement {
    last: Vec<String>,
    committed: Vec<String>,
}
impl Agreement {
    fn finish(&self, text: &str) -> String {
        // A full-context decode can correct an early guess. Never splice a guessed
        // prefix onto a differently aligned final (e.g. replacing numbers with words).
        if text.split_whitespace().count() < self.committed.len() {
            self.committed.join(" ")
        } else {
            text.to_owned()
        }
    }
    fn update(&mut self, text: &str) -> String {
        let next: Vec<_> = text.split_whitespace().map(str::to_owned).collect();
        let same = self
            .last
            .iter()
            .zip(&next)
            .take_while(|(a, b)| a == b)
            .count();
        if next.starts_with(&self.committed) && same > self.committed.len() {
            self.committed = next[..same].to_vec()
        }
        self.last = next;
        self.committed
            .iter()
            .chain(self.last.iter().skip(self.committed.len()))
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    }
}
#[derive(Default)]
struct Segment {
    audio: Vec<f32>,
    quiet: usize,
    checked: usize,
    last_preview: Option<Instant>,
    agreement: Agreement,
    noise: f32,
}
impl Segment {
    fn push(&mut self, frame: &[u8]) -> bool {
        let pcm: Vec<_> = frame
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| i16::from_le_bytes(*p) as f32 / 32768.)
            .collect();
        let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32).sqrt();
        // Same adaptive floor and hiss rejection as voice/vad.ts.
        let crossings = pcm
            .windows(2)
            .filter(|p| (p[0] >= 0.) != (p[1] >= 0.))
            .count();
        let speech = rms > (self.noise * 2.5).max(0.006) && crossings * 10 < pcm.len() * 3;
        self.noise += (rms - self.noise) * if rms < self.noise { 0.2 } else { 0.005 };
        if !speech {
            if self.audio.is_empty() {
                return false;
            }
            self.quiet += pcm.len();
        } else {
            self.quiet = 0;
        }
        self.audio.extend(pcm);
        self.quiet >= 9600
            || (self.audio.len() >= 16000 * 7 && self.quiet >= 1920)
            || self.audio.len() >= 16000 * 12
    }
    async fn emit(
        &mut self,
        app: &Service,
        ws: &mut WebSocket,
        language: &str,
        end: bool,
    ) -> Option<()> {
        // When decoding falls behind, drain buffered PCM before asking for another preview.
        // Never skip an audio boundary or the explicit end of a take.
        if self.audio.is_empty()
            || (!end
                && (self.audio.len() - self.checked < 6400
                    || self
                        .last_preview
                        .is_some_and(|at| at.elapsed() < Duration::from_millis(180))))
        {
            return Some(());
        }
        self.checked = self.audio.len();
        let text = app
            .decode(self.audio.clone(), language.into(), !end)
            .await
            .ok()?;
        let event = if end { "final" } else { "partial" };
        let agreed = if end {
            self.agreement.finish(&text)
        } else {
            self.agreement.update(&text)
        };
        let committed = if end {
            agreed.clone()
        } else {
            self.agreement.committed.join(" ")
        };
        let value = json!({"type":event,"text":agreed,"committed":committed});
        ws.send(Message::Text(value.to_string().into()))
            .await
            .ok()?;
        self.last_preview = Some(Instant::now());
        if end {
            *self = Self {
                noise: self.noise,
                ..Self::default()
            };
        }
        Some(())
    }
}
pub async fn serve(app: Service, mut ws: WebSocket) {
    let mut seg = Segment::default();
    let mut lang = String::new();
    while let Some(Ok(message)) = ws.recv().await {
        match message {
            Message::Binary(data) if data.len() % 2 == 0 => {
                for frame in data.chunks(640) {
                    let end = seg.push(frame);
                    if seg.emit(&app, &mut ws, &lang, end).await.is_none() {
                        return;
                    }
                }
            }
            Message::Text(s) if s == "end" => {
                if seg.emit(&app, &mut ws, &lang, true).await.is_some() {
                    let _ = ws.send(Message::Text(r#"{"type":"done"}"#.into())).await;
                }
                return;
            }
            Message::Text(s) if s.len() <= 16 && s.bytes().all(|c| c.is_ascii_alphabetic()) => {
                lang = s.to_string()
            }
            Message::Ping(_) | Message::Pong(_) => {}
            _ => return,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_pass_corrects_a_misaligned_guess() {
        let mut a = Agreement::default();
        a.update("test test test testing the");
        a.update("test test test testing the sound");
        assert_eq!(
            a.finish("test test test 1 2 3 4 5"),
            "test test test 1 2 3 4 5"
        );
    }
    #[test]
    fn repeated_phrases_have_distinct_positions() {
        let mut a = Agreement::default();
        let phrase =
            "teste de som teste de som teste de som 1 2 3 4 5 6 7 8 9 10 teste de som teste de som";
        a.update(phrase);
        assert_eq!(a.update(phrase), phrase);
        assert_eq!(a.committed.join(" "), phrase);
        assert_eq!(a.update("teste de som"), phrase);
        assert_eq!(a.finish("teste de som"), phrase);
    }
}
