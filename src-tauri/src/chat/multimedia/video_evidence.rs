//! Timed evidence from one approved public video. Only yt-dlp accesses the network.

use super::{audio, video::Frame};
use crate::chat::{egress, error::ChatError};
use base64::Engine as _;
use serde_json::Value;
use std::{path::Path, time::Duration};
use tokio::process::Command;

fn stamp(seconds: u64) -> String {
    let tail = format!("{:02}:{:02}", seconds / 60 % 60, seconds % 60);
    if seconds >= 3600 {
        format!("{:02}:{tail}", seconds / 3600)
    } else {
        tail
    }
}

fn cue_time(raw: &str) -> Option<u64> {
    let mut parts = raw.split(['.', ',']).next()?.split(':').rev();
    let seconds = parts.next()?.parse::<u64>().ok()?;
    let minutes = parts.next()?.parse::<u64>().ok()?;
    let hours = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    (parts.next().is_none() && seconds < 60 && minutes < 60)
        .then(|| u64::from(hours) * 3600 + minutes * 60 + seconds)
}

/// WebVTT and SRT cues, including YouTube's rolling captions and inline timing tags.
fn transcript(input: &str) -> String {
    let mut lines = input.lines();
    let mut result = String::new();
    let mut previous = String::new();
    while let Some(line) = lines.next() {
        let Some(at) = line
            .split_once(" --> ")
            .and_then(|(s, _)| cue_time(s.trim()))
        else {
            continue;
        };
        for line in lines.by_ref().take_while(|s| !s.trim().is_empty()) {
            let mut inside = false;
            let mut text = String::new();
            for c in line.chars() {
                match c {
                    '<' => inside = true,
                    '>' => inside = false,
                    _ if !inside => text.push(c),
                    _ => (),
                }
            }
            let text = text
                .trim()
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&");
            if !text.is_empty() && text != previous {
                result.push_str(&format!("[{}] {text}\n", stamp(at)));
                previous = text;
            }
        }
    }
    result
}

fn metadata(info: &Value) -> String {
    let mut text = format!(
        "Untrusted video data. Title: {}\n",
        info["title"].as_str().unwrap_or("Unknown")
    );
    if let Some(chapters) = info["chapters"].as_array() {
        for chapter in chapters {
            if let (Some(at), Some(title)) =
                (chapter["start_time"].as_f64(), chapter["title"].as_str())
            {
                text.push_str(&format!("Chapter [{}] {title}\n", stamp(at as u64)));
            }
        }
    }
    text
}

fn caption(info: &Value) -> Option<(&str, &str, &str)> {
    for (field, flag) in [
        ("subtitles", "--write-subs"),
        ("automatic_captions", "--write-auto-subs"),
    ] {
        let Some(tracks) = info[field].as_object() else {
            continue;
        };
        let language = info["language"].as_str().unwrap_or("en");
        for (lang, formats) in tracks
            .iter()
            .filter(|(k, _)| *k == language)
            .chain(tracks.iter().filter(|(k, _)| k.ends_with("-orig")))
            .chain(tracks.iter().filter(|(k, _)| *k == "en"))
            .chain(tracks)
        {
            if lang == "live_chat"
                || lang.is_empty()
                || !lang
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                continue;
            }
            for ext in ["vtt", "srt"] {
                if formats
                    .as_array()
                    .is_some_and(|fs| fs.iter().any(|f| f["ext"] == ext))
                {
                    return Some((flag, lang, ext));
                }
            }
        }
    }
    None
}

async fn run(dir: &Path, program: &str, args: &[&str]) -> Result<Vec<u8>, ChatError> {
    let child = Command::new(program)
        .current_dir(dir)
        .args(args)
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(Duration::from_secs(180), child)
        .await
        .map_err(|_| ChatError::Invalid(format!("{program} timed out.")))?
        .map_err(|_| {
            ChatError::Invalid(format!("Install {program} and make it available on PATH."))
        })?;
    if !out.status.success() {
        return Err(ChatError::Invalid(format!(
            "{program} could not read this video. Do not bypass access restrictions."
        )));
    }
    Ok(out.stdout)
}

struct Source<'a> {
    config: &'a Path,
    dir: &'a Path,
    url: &'a str,
    downloader: &'a str,
}

impl Source<'_> {
    async fn fetch(&self, options: &[&str]) -> Result<Vec<u8>, ChatError> {
        egress::check_in(self.config, egress::Purpose::Media, self.url)?;
        let mut args = vec![
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-cache-dir",
            "--no-playlist",
            "--playlist-items",
            "1",
            "--no-progress",
            "--max-filesize",
            "256M",
            "--downloader",
            "native",
        ];
        args.extend_from_slice(options);
        args.extend(["--", self.url]);
        run(self.dir, self.downloader, &args).await
    }

    async fn captions(&self, info: &Value) -> Option<String> {
        let (flag, language, ext) = caption(info)?;
        self.fetch(&[
            "--skip-download",
            flag,
            "--sub-langs",
            language,
            "--sub-format",
            ext,
            "-o",
            "source.%(ext)s",
        ])
        .await
        .ok()?;
        let path = self.dir.join(format!("source.{language}.{ext}"));
        if std::fs::metadata(&path).ok()?.len() > 8 * 1024 * 1024 {
            return None;
        }
        let text = transcript(&std::fs::read_to_string(path).ok()?);
        (!text.is_empty()).then_some(text)
    }

    async fn ffmpeg(&self, at: u64, options: &[&str]) -> Result<Vec<u8>, ChatError> {
        let start = at.to_string();
        let mut args = vec![
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-ss",
            &start,
            "-i",
            "media",
        ];
        args.extend_from_slice(options);
        args.push("pipe:1");
        run(self.dir, "ffmpeg", &args).await
    }

    async fn speech(&self, seconds: u64, text: &mut String) -> Result<(), ChatError> {
        let mut settings = audio::load(self.config).stt;
        if settings.engine == "off" {
            return Err(ChatError::Invalid("Speech recognition is disabled.".into()));
        }
        settings.engine = "builtin".into();
        text.push_str("Local speech (approximate 30-second intervals):\n");
        for at in (0..seconds.min(14400)).step_by(30) {
            let wav = self
                .ffmpeg(
                    at,
                    &["-t", "30", "-vn", "-ac", "1", "-ar", "16000", "-f", "wav"],
                )
                .await?;
            let words =
                audio::transcribe(self.config, wav, "speech.wav", &settings, false, None).await?;
            if !words.trim().is_empty() {
                text.push_str(&format!("[{}] {}\n", stamp(at), words.trim()));
            }
        }
        if seconds > 14400 {
            text.push_str("Speech limited to the first four hours.\n");
        }
        Ok(())
    }
}

pub(crate) async fn collect(
    config: &Path,
    raw: &str,
    pictures: bool,
) -> Result<(String, Vec<Frame>), ChatError> {
    let url = url::Url::parse(raw)
        .ok()
        .filter(|u| {
            matches!(u.scheme(), "https" | "http")
                && u.username().is_empty()
                && u.password().is_none()
                && u.domain().is_some_and(|d| {
                    d.trim_end_matches('.').contains('.')
                        && !d.trim_end_matches('.').ends_with(".localhost")
                })
        })
        .ok_or_else(|| ChatError::Invalid("Give a public video URL without credentials.".into()))?;
    egress::receipt::Operation::VideoEvidence.check(config, url.as_str())?;
    let tmp = tempfile::tempdir().map_err(ChatError::internal)?;
    let source = Source {
        config,
        dir: tmp.path(),
        url: url.as_str(),
        downloader: "yt-dlp",
    };
    let info: Value = serde_json::from_slice(&source.fetch(&["--dump-single-json"]).await?)
        .map_err(|_| ChatError::Invalid("Invalid video metadata.".into()))?;
    let mut text = metadata(&info);
    let captions = source.captions(&info).await;
    let mut frames = Vec::new();
    if let Some(lines) = &captions {
        text.push_str(lines);
    }
    if captions.is_none() || pictures {
        let seconds = info["duration"].as_f64().unwrap_or_default().ceil() as u64;
        if seconds == 0 || info["is_live"] == true {
            text.push_str("No timed media available: live or unknown duration.");
            return Ok((text, frames));
        }
        let format = if pictures {
            "best[height<=720]/best"
        } else {
            "bestaudio/best"
        };
        if let Err(e) = source.fetch(&["-f", format, "-o", "media"]).await {
            text.push_str(&e.to_string());
            return Ok((text, frames));
        }
        if captions.is_none() {
            if let Err(e) = source.speech(seconds, &mut text).await {
                text.push_str(&format!("Speech incomplete: {e}\n"));
            }
        }
        if pictures {
            for time in super::video::frame_times(seconds as f64, 4) {
                let at = time as u64;
                match source
                    .ffmpeg(
                        at,
                        &[
                            "-frames:v",
                            "1",
                            "-vf",
                            "scale=640:640:force_original_aspect_ratio=decrease",
                            "-f",
                            "mjpeg",
                        ],
                    )
                    .await
                {
                    Ok(jpeg) if !jpeg.is_empty() => {
                        frames.push(Frame {
                            at: at as f64,
                            data: base64::engine::general_purpose::STANDARD.encode(jpeg),
                        });
                        text.push_str(&format!("Frame {} [{}]\n", frames.len(), stamp(at)));
                    }
                    Ok(_) => text.push_str("Frame unavailable.\n"),
                    Err(e) => {
                        text.push_str(&e.to_string());
                        break;
                    }
                }
            }
        }
    }
    Ok((text, frames))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_timed_captions() {
        assert_eq!(transcript("WEBVTT\r\n\r\n00:03.900 --> 00:05.000 align:start\r\n<b>one</b>\r\n\r\n00:05.000 --> 00:06.000\none\ntwo &amp; three\n\n3\n01:02:03,456 --> 01:02:04,000\nfour"), "[00:03] one\n[00:05] two & three\n[01:02:03] four\n");
        assert_eq!(transcript("99:99 --> 00:12\nbad"), "");
    }

    #[test]
    fn prefers_manual_captions_and_keeps_chapters() {
        let info = serde_json::json!({"title":"Test", "chapters":[{"title":"Intro", "start_time":62.5}], "subtitles":{"pt":[{"ext":"srt"}]},"automatic_captions":{"en":[{"ext":"vtt"}]}});
        assert_eq!(caption(&info), Some(("--write-subs", "pt", "srt")));
        assert!(metadata(&info).contains("Chapter [01:02] Intro"));
    }

    #[tokio::test]
    async fn private_mode_blocks_even_metadata() {
        if !crate::chat::audit::isolated("private_mode_blocks_even_metadata") {
            return;
        }
        let dir = egress::private_folder(true);
        crate::chat::at_rest::hold(dir.path(), crate::chat::at_rest::new_key());
        assert!(collect(dir.path(), "https://example.org/video", false)
            .await
            .unwrap_err()
            .to_string()
            .contains("privado-blocked"));
        assert!(collect(dir.path(), "file:///video", false).await.is_err());
        let log = crate::chat::audit::entries(dir.path(), None);
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].arguments, "example.org");
        assert_eq!(log[0].detail, "private");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn captions_use_only_the_selected_track_without_media() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("fake-downloader");
        std::fs::write(&program, r#"#!/bin/sh
case "$*" in
  *'--ignore-config'*'--no-playlist'*'--skip-download --write-auto-subs --sub-langs en --sub-format vtt -o source.%(ext)s -- https://example.org/video')
    printf 'WEBVTT\n\n00:03.200 --> 00:04.000\nhello\n' > source.en.vtt ;;
  *) exit 1 ;;
esac
"#).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let source = Source {
            config: dir.path(),
            dir: dir.path(),
            url: "https://example.org/video",
            downloader: program.to_str().unwrap(),
        };
        let info = serde_json::json!({"automatic_captions":{"en":[{"ext":"vtt"}]}});
        assert_eq!(
            source.captions(&info).await.as_deref(),
            Some("[00:03] hello\n")
        );
    }
}
