//! Pace a 16 kHz mono WAV through the real loopback server without logging credentials.
use futures_util::{SinkExt, StreamExt};
use tokio::time::{sleep_until, Duration, Instant};
use tokio_tungstenite::{connect_async, tungstenite::Message};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let mut wav = hound::WavReader::open(&args[1])?;
    assert_eq!(
        (
            wav.spec().channels,
            wav.spec().sample_rate,
            wav.spec().bits_per_sample
        ),
        (1, 16000, 16)
    );
    let pcm = wav.samples::<i16>().collect::<Result<Vec<_>, _>>()?;
    let token = std::fs::read_to_string(&args[2])?;
    let port = args.get(3).map_or("17839", String::as_str);
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut req = format!("ws://127.0.0.1:{port}/v1/audio/stream").into_client_request()?;
    req.headers_mut()
        .insert("authorization", format!("Bearer {token}").parse()?);
    let (mut tx, mut rx) = connect_async(req).await?.0.split();
    let start = Instant::now();
    let duration = Duration::from_secs_f64(pcm.len() as f64 / 16000.);
    let send = tokio::spawn(async move {
        tx.send(Message::Text("en".into())).await?;
        let mut sent = 0;
        for chunk in pcm.chunks(3200) {
            sent += chunk.len();
            sleep_until(start + Duration::from_secs_f64(sent as f64 / 16000.)).await;
            tx.send(Message::Binary(
                chunk
                    .iter()
                    .flat_map(|x| x.to_le_bytes())
                    .collect::<Vec<_>>()
                    .into(),
            ))
            .await?;
        }
        tx.send(Message::Text("end".into())).await
    });
    let mut times = Vec::new();
    let mut transcript = Vec::new();
    while let Some(msg) = rx.next().await {
        let v: serde_json::Value = serde_json::from_str(msg?.to_text()?)?;
        match v["type"].as_str() {
            Some("partial") if v["text"] != "" => times.push(start.elapsed()),
            Some("final") => transcript.push(v["text"].as_str().unwrap().to_owned()),
            Some("done") => {
                println!(
                    "audio {duration:?}, first {:?}, cadence {:?}, final latency {:?}, text: {}",
                    times.first(),
                    times.windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>(),
                    start.elapsed().saturating_sub(duration),
                    transcript.join(" ")
                );
                send.await??;
                return Ok(());
            }
            _ => {}
        }
    }
    Err("stream ended early".into())
}
