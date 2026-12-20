//! Each event replaces the open segment. Only audio boundaries advance the transcript.
use super::*;
use axum::extract::ws::{Message, WebSocket};

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

// Three deliberate repetitions are common in microphone tests. Reject a preview
// only when a longer loop accounts for most of the hypothesis.
fn looping(text: &str) -> bool {
    let tokens = words(text);
    (1..=8.min(tokens.len() / 4)).any(|width| {
        let mut matched = 0;
        tokens.iter().zip(tokens.iter().skip(width)).any(|(a, b)| {
            matched = if a == b { matched + 1 } else { 0 };
            matched >= 3 * width && (matched + width) * 2 > tokens.len()
        })
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Preview,
    Boundary,
    End,
}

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
    voiced: usize,
    finalized: Vec<String>,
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
            self.voiced += pcm.len();
            self.quiet = 0;
        }
        self.audio.extend(pcm);
        self.quiet >= 9600
            || (self.audio.len() >= 16000 * 7 && self.quiet >= 1920)
            || self.audio.len() >= 16000 * 12
    }
    fn ready(&self, pass: Pass) -> bool {
        match pass {
            Pass::Preview => {
                self.voiced >= 16000
                    && self.quiet == 0
                    && self.audio.len() - self.checked >= 6400
                    && self
                        .last_preview
                        .is_none_or(|at| at.elapsed() >= Duration::from_millis(180))
            }
            Pass::Boundary | Pass::End => self.voiced >= 4000,
        }
    }
    fn reset(&mut self) {
        // Only a final advances the audio boundary. Preview agreement is provisional.
        *self = Self {
            noise: self.noise,
            finalized: std::mem::take(&mut self.finalized),
            ..Self::default()
        };
    }
    fn event(&mut self, pass: Pass, text: &str) -> Option<serde_json::Value> {
        if pass == Pass::Preview {
            if text.is_empty() || looping(text) {
                return None;
            }
            let agreed = self.agreement.update(text);
            return Some(
                json!({"type":"partial","text":agreed,"committed":self.agreement.committed.join(" ")}),
            );
        }
        let agreed = self.agreement.finish(text);
        let tokens = words(&agreed);
        self.reset();
        if agreed.is_empty() || (pass == Pass::End && self.finalized.ends_with(&tokens)) {
            return None;
        }
        self.finalized.extend(tokens);
        Some(json!({"type":"final","text":agreed,"committed":agreed}))
    }
    async fn emit(
        &mut self,
        app: &Service,
        ws: &mut WebSocket,
        language: &str,
        pass: Pass,
    ) -> Option<()> {
        // When decoding falls behind, drain buffered PCM before asking for another preview.
        // Never skip an audio boundary or the explicit end of a take.
        if !self.ready(pass) {
            if pass != Pass::Preview {
                self.reset();
            }
            return Some(());
        }
        self.checked = self.audio.len();
        let samples = &self.audio[..self.audio.len() - self.quiet];
        let text = app
            .decode(samples.to_vec(), language.into(), pass == Pass::Preview)
            .await
            .ok()?;
        self.last_preview = Some(Instant::now());
        if let Some(value) = self.event(pass, &text) {
            ws.send(Message::Text(value.to_string().into()))
                .await
                .ok()?;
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
                    let pass = if seg.push(frame) {
                        Pass::Boundary
                    } else {
                        Pass::Preview
                    };
                    if seg.emit(&app, &mut ws, &lang, pass).await.is_none() {
                        return;
                    }
                }
            }
            Message::Text(s) if s == "end" => {
                if seg.emit(&app, &mut ws, &lang, Pass::End).await.is_some() {
                    let _ = ws.send(Message::Text(r#"{"type":"done"}"#.into())).await;
                }
                return;
            }
            Message::Text(s) if s.len() <= 16 && s.bytes().all(|c| c.is_ascii_alphabetic()) => {
                lang = s.to_ascii_lowercase()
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
    fn preview_waits_for_a_second_of_voiced_frames() {
        let mut segment = Segment::default();
        for _ in 0..49 {
            segment.push(&[64; 640]);
        }
        for _ in 0..10 {
            segment.push(&[0; 640]);
        }
        assert!(!segment.ready(Pass::Preview));
        segment.push(&[64; 640]);
        assert!(segment.ready(Pass::Preview));
    }

    #[test]
    fn loops_never_enter_agreement() {
        let mut segment = Segment::default();
        for text in ["Des, des, des, des, des.", &"Teste de som. ".repeat(11)] {
            assert!(segment.event(Pass::Preview, text).is_none());
        }
        assert!(segment.agreement.last.is_empty());
        let real = "Teste de som. ".repeat(3);
        assert_eq!(
            segment.event(Pass::Preview, &real).unwrap()["text"],
            real.trim()
        );
    }

    #[test]
    fn end_only_flushes_new_speech_and_skips_a_committed_suffix() {
        let mut segment = Segment::default();
        for _ in 0..60 {
            segment.push(&[64; 640]);
        }
        segment.event(Pass::Boundary, "Teste do som.").unwrap();
        for _ in 0..50 {
            segment.push(&[0; 640]);
        }
        assert!(!segment.ready(Pass::End));
        segment.push(&[64; 640]);
        assert!(!segment.ready(Pass::End));
        for _ in 0..24 {
            segment.push(&[64; 640]);
        }
        assert!(segment.ready(Pass::End));
        assert_eq!(segment.audio.len(), 8000);
        assert!(segment.event(Pass::End, "Do som!").is_none());
        assert_eq!(
            segment.event(Pass::End, "Outra frase").unwrap()["text"],
            "Outra frase"
        );
    }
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
