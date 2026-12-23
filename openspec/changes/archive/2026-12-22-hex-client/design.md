## Context

The OpenAI speech path accepts remote URLs and shares a key with ElevenLabs. The retired `hex` engine resolves to built-in Whisper.

## Goals / Non-Goals

Reuse the microphone, audio commands and settings across desktop platforms. No process management or microphone access during setup.

## Decisions

Use `hex-http` and an explicit port on IPv4 loopback. The multimedia layer builds both URLs, checks speech egress and disables proxies and redirects. A separate keychain entry prevents cross-provider credential reuse. Check the OpenAI-style model list before uploading the final WAV.

## Risks / Trade-offs

One extra local request per recording avoids sending audio to an incompatible adapter. The user must trust the service listening on the chosen port.
