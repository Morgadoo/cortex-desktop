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

// Only compare the closing hypothesis, never two pause-delimited phrases.
fn echoes_suffix(previous: &[String], next: &[String], language: &str) -> bool {
    let Some(start) = previous.len().checked_sub(next.len()) else {
        return false;
    };
    let suffix = &previous[start..];
    if suffix == next {
        return true;
    }
    // Portuguese short function words and nasal endings can both drift in
    // the same decode ("de som" -> "do chão"). Keep these folds local to pt.
    let normalize = |tokens: &[String]| {
        let text = tokens.join(" ");
        if language == "pt" {
            text.replace("ch", "s").replace("ão", "om")
        } else {
            text
        }
    };
    let a = normalize(suffix);
    let b = normalize(next);
    let (long, short) = if a.chars().count() >= b.chars().count() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    if short.chars().count() < 5 {
        return false;
    }
    // Allow one substitution, insertion or deletion, in linear time.
    let prefix = long
        .chars()
        .zip(short.chars())
        .take_while(|(x, y)| x == y)
        .count();
    let skip = usize::from(long.chars().count() == short.chars().count());
    long.chars()
        .skip(prefix + 1)
        .eq(short.chars().skip(prefix + skip))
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
    received: usize,
    consumed: usize,
    started: Option<Instant>,
    voiced: usize,
    finalized: Vec<String>,
    quiet: usize,
    checked: usize,
    next_preview: Option<Instant>,
    agreement: Agreement,
    noise: f32,
}
impl Segment {
    fn schedule_preview(&mut self, started: Instant, elapsed: Duration) {
        // Count inference towards the interval. Always leave a short drain
        // window for PCM queued behind a slow decoder, including a pending end.
        self.next_preview =
            Some(started + (elapsed + Duration::from_millis(40)).max(Duration::from_millis(500)));
    }
    fn push(&mut self, frame: &[u8]) -> bool {
        self.started.get_or_insert_with(Instant::now);
        self.received += frame.len() / 2;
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
        let speech = rms > self.threshold() && crossings * 10 < pcm.len() * 3;
        self.noise += (rms - self.noise) * if rms < self.noise { 0.2 } else { 0.005 };
        if !speech {
            if self.audio.is_empty() {
                self.consumed = self.received;
                return false;
            }
            self.quiet += pcm.len();
        } else {
            self.voiced += pcm.len();
            self.quiet = 0;
        }
        self.audio.extend(pcm);
        self.quiet >= 9600
            || (self.audio.len() >= 16000 * 5 && self.quiet >= 6400)
            || self.audio.len() >= 16000 * 12
    }
    fn threshold(&self) -> f32 {
        (self.noise * 2.5).max(0.006)
    }
    fn samples(&self) -> &[f32] {
        &self.audio[..self.received - self.consumed - self.quiet]
    }
    fn ready(&self, pass: Pass) -> bool {
        match pass {
            Pass::Preview => {
                self.voiced >= 16000
                    && self.quiet == 0
                    && (self.checked == 0 || self.audio.len() - self.checked >= 20800)
            }
            Pass::Boundary => self.voiced >= 4000,
            Pass::End => {
                let tail = self.samples();
                tail.len() >= 16000
                    && self.voiced >= 4000
                    && tail.iter().map(|x| x * x).sum::<f32>()
                        > self.threshold().powi(2) * tail.len() as f32
            }
        }
    }
    fn reset(&mut self) {
        // Only a final advances the audio boundary. Preview agreement is provisional.
        *self = Self {
            noise: self.noise,
            received: self.received,
            started: self.started,
            consumed: self.received,
            finalized: std::mem::take(&mut self.finalized),
            ..Self::default()
        };
    }
    fn event(&mut self, pass: Pass, text: &str, language: &str) -> Option<serde_json::Value> {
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
        if tokens.is_empty()
            || (pass == Pass::End && echoes_suffix(&self.finalized, &tokens, language))
        {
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
        // Give intermittent speech more context than continuous speech.
        if pass == Pass::Preview && self.audio.len() != self.voiced && self.audio.len() < 25600 {
            return Some(());
        }
        self.checked = self.audio.len();
        // Skip a stale checkpoint rather than shifting all subsequent windows.
        if pass == Pass::Preview
            && self.started.is_some_and(|start| {
                start.elapsed() > Duration::from_secs_f64(self.received as f64 / 16000. + 1.3)
            })
        {
            return Some(());
        }
        if pass == Pass::Preview {
            if let Some(at) = self.next_preview {
                tokio::time::sleep_until(at.into()).await;
            }
        }
        let samples = self.samples();
        let started = Instant::now();
        let text = app
            .decode(
                samples.to_vec(),
                language.into(),
                if pass == Pass::Preview {
                    Decode::Preview
                } else {
                    Decode::Final
                },
            )
            .await
            .ok()?;
        if pass == Pass::Preview {
            self.schedule_preview(started, started.elapsed());
        }
        if let Some(value) = self.event(pass, &text, language) {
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
    fn paced_take_keeps_short_dips_inside_the_last_phrase() {
        let mut segment = Segment::default();
        let mut ranges = Vec::new();
        let mut feed = |frames: usize, level: u8| {
            for _ in 0..frames {
                if segment.push(&[level; 640]) {
                    ranges.push(segment.consumed..segment.received - segment.quiet);
                    segment.event(Pass::Boundary, "repeated", "en").unwrap();
                }
            }
        };
        // Three phrases, a pause, ten numbers and two more phrases. A 120 ms
        // dip after seven seconds used to turn the last syllables into a final.
        for _ in 0..3 {
            feed(50, 32);
            feed(10, 0);
        }
        feed(20, 0);
        for _ in 0..10 {
            feed(18, 32);
            feed(7, 0);
        }
        for _ in 0..2 {
            feed(50, 32);
            feed(6, 0);
            feed(16, 32);
        }
        feed(30, 0);
        feed(3, 32);
        assert_eq!(ranges, [0..170 * 320, 200 * 320..594 * 320]);
        assert_eq!(segment.samples().len(), 3 * 320);
        assert!(!segment.ready(Pass::End));
    }
    #[test]
    fn cadence_counts_decode_time_and_leaves_room_to_drain() {
        let mut segment = Segment::default();
        let start = Instant::now();
        for (decode, interval) in [(90, 500), (610, 650), (1200, 1240)] {
            segment.schedule_preview(start, Duration::from_millis(decode));
            assert_eq!(
                segment.next_preview,
                Some(start + Duration::from_millis(interval))
            );
        }
    }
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
            assert!(segment.event(Pass::Preview, text, "pt").is_none());
        }
        assert!(segment.agreement.last.is_empty());
        let real = "Teste de som. ".repeat(3);
        assert_eq!(
            segment.event(Pass::Preview, &real, "pt").unwrap()["text"],
            real.trim()
        );
    }

    #[test]
    fn end_only_flushes_new_speech_and_skips_a_committed_suffix() {
        let mut segment = Segment::default();
        for _ in 0..60 {
            segment.push(&[64; 640]);
        }
        segment
            .event(Pass::Boundary, "Teste do som.", "pt")
            .unwrap();
        for _ in 0..50 {
            segment.push(&[0; 640]);
        }
        assert!(!segment.ready(Pass::End));
        segment.push(&[64; 640]);
        assert!(!segment.ready(Pass::End));
        for _ in 0..24 {
            segment.push(&[64; 640]);
        }
        assert!(!segment.ready(Pass::End));
        assert_eq!(segment.audio.len(), 8000);
        for _ in 0..25 {
            segment.push(&[64; 640]);
        }
        assert!(segment.ready(Pass::End));
        assert!(segment.event(Pass::End, "Do som!", "pt").is_none());
        assert_eq!(
            segment.event(Pass::End, "Outra frase", "pt").unwrap()["text"],
            "Outra frase"
        );
    }
    #[test]
    fn closing_tail_does_not_invent_a_third_final() {
        let mut segment = Segment::default();
        for text in [
            "Teste de som. Teste de som. Teste de som.",
            "1 2 3 4 5 6 7 8 9 10. Teste de som. Teste de som.",
        ] {
            for _ in 0..60 {
                segment.push(&[64; 640]);
            }
            for _ in 0..30 {
                segment.push(&[0; 640]);
            }
            assert_eq!(
                segment.event(Pass::Boundary, text, "pt").unwrap()["text"],
                text
            );
        }
        for _ in 0..15 {
            segment.push(&[64; 640]);
        }
        for _ in 0..20 {
            segment.push(&[0; 640]);
        }
        assert_eq!(segment.samples().len(), 4800);
        assert!(!segment.ready(Pass::End));
        segment.audio = vec![0.001; 18000];
        segment.quiet = 0;
        assert!(!segment.ready(Pass::End));
        assert!(segment.event(Pass::End, "Do chão!", "pt").is_none());
        assert!(segment.event(Pass::End, "de soom", "pt").is_none());
        assert!(segment.event(Pass::End, "do mar", "pt").is_some());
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
