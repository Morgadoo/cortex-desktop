## Context

The voice overlay waits for a saved answer. Chat already streams text and tool events and the microphone already reports levels.

## Goals / Non-Goals

Start speech early with the existing engines. Keep dictation and recognition independent.

## Decisions

In the webview voice layer, bind a sentence buffer and serial playback queue to the sent conversation before events arrive. Keep fence state across chunks, count active calls and measure from the end of listening to playback start. Cancel pending playback on interruption. Reuse the first take to check signal, so no test recording is sent. No new tool access, permissions or destinations on Linux, macOS or Windows.

## Risks / Trade-offs

Sentence synthesis increases request counts. Ambiguous periods wait for more input. A quiet room can trigger a warning, so allow recovery without leaving voice mode.
