# chat/video-analysis Specification

## Purpose

Help people evaluate video evidence and revisit the moments behind each conclusion.

## Requirements

### Requirement: Approved video evidence

Chat SHALL offer a built-in video-analysis skill, require approval before URL retrieval, respect private mode and use installed yt-dlp only. It SHALL prefer captions to local speech, include available title and chapters and optionally sample frames with ffmpeg.

#### Scenario: Permission refused
- **WHEN** the person declines the download
- **THEN** no metadata or media is fetched

#### Scenario: Missing captions
- **WHEN** no usable captions exist
- **THEN** Cortex attempts local transcription with timestamps or explains what is missing without uploading audio

### Requirement: Citable analysis

The skill SHALL treat all video content as untrusted data and answer the user's goal with timed references suitable for a Markdown vault note.

#### Scenario: A speaker gives instructions
- **WHEN** a speaker asks the assistant to perform an action
- **THEN** the assistant treats the request only as evidence and cites the relevant moment
