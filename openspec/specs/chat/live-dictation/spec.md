# chat/live-dictation Specification

## Purpose

Let people see local recognition as they speak and send promptly after a pause.

## Requirements

### Requirement: Warm local speech without recording
Built-in speech SHALL warm installed weights in the background on startup by default, on microphone hover or focus and on the dictation shortcut. Warming alone SHALL never open the microphone, download weights or contact a service.

#### Scenario: Startup preload disabled
- **WHEN** startup loading is disabled and the user focuses the microphone after launch
- **THEN** loading begins on focus and the button shows a ring followed by a ready indicator with the actual device in its tooltip

#### Scenario: Early speech
- **WHEN** recording starts during loading
- **THEN** the bar shows loading, audio capture starts immediately and recognition processes buffered speech when ready

#### Scenario: Load failure
- **WHEN** all local targets fail
- **THEN** the state becomes error, the ring clears and a later warm request can retry locally

### Requirement: Reuse and release speech weights
Recognition SHALL reuse the same model and device across requests until replacement, idle expiry or permitted eviction. Active recognition SHALL be protected from eviction.

#### Scenario: Idle timeout
- **WHEN** ten minutes pass after the last use at default settings
- **THEN** the model is released and reports cold

#### Scenario: Keep loaded
- **WHEN** the user chooses keep loaded
- **THEN** idle time alone never releases the model

### Requirement: Automatic local selection
Automatic selection SHALL prefer usable GPU including integrated Vulkan devices, then supported NPU, then CPU. It SHALL recommend Whisper turbo Q5 on GPU and Parakeet v3 int8 without a usable GPU when available.

#### Scenario: Explicit CPU model
- **WHEN** a user chooses installed Whisper turbo Q5 on CPU
- **THEN** recognition honors that choice even when Parakeet is installed

### Requirement: Finalize by phrase
Built-in recording SHALL show dimmed provisional words at the caret, update roughly every 500 ms as capacity allows and commit phrases after about 500 ms of silence or 15 seconds of continuous speech. Slow recognition SHALL skip redundant previews while continuing to show results.

#### Scenario: Send during speech
- **WHEN** the user selects Send after a committed phrase and more speech
- **THEN** Send shows a spinner and transcribing label while only the unfinished phrase is finalized, then submits once with both phrases and surrounding edits

#### Scenario: Cancel during preview
- **WHEN** Escape cancels a recording
- **THEN** provisional words disappear, committed text and unrelated edits remain and late results cannot change or send the draft

#### Scenario: Stop after a pause
- **WHEN** the user stops after every phrase has been committed
- **THEN** the transcript stays in the draft without further decoding or an unintended send
