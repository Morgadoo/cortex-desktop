# chat/image-attachments Specification

## Purpose

Let people attach photos and screenshots directly to Chat without manually resizing them or risking the original file.

## Requirements

### Requirement: Prepare large still images locally
Chat SHALL automatically prepare supported still images from paste, file selection and drop locally before sending. It SHALL keep the source untouched, never upscale or crop, preserve orientation and transparency, and use the same prepared bytes for preview and submission. It SHALL indicate when it optimized a copy. No prepared image SHALL exceed 8 MiB decoded from base64.

#### Scenario: Large screenshot
- **WHEN** a person pastes, selects or drops a 3840 × 2160 still PNG over 8 MiB within the safety budget
- **THEN** the attachment shows a smaller copy with the full frame and correct aspect ratio, without a model call
- **AND** Send delivers the displayed copy and the question in the same turn

#### Scenario: Portrait photo and transparent screenshot
- **WHEN** a large rotated JPEG and a transparent still PNG are attached together
- **THEN** the optimized photo appears upright and the transparent regions remain transparent in the screenshot, in selection order

#### Scenario: Small input or animation
- **WHEN** a modest still image or an animation already within the transport and safety limits is attached
- **THEN** it retains its original bytes and media type

### Requirement: Keep incomplete attachments out of requests
Chat SHALL bound image preparation and block incomplete submissions. If an image cannot be prepared safely, it SHALL explain how to recover in the interface language and retain the draft and other attachments. Removing an attachment or switching conversations SHALL NOT cause a late result to reappear or be sent to a different conversation.

#### Scenario: Immediate Send or navigation
- **WHEN** the person presses Enter during preparation, removes the image and changes chats
- **THEN** no text-only request is sent, and no late attachment appears in the other chat or replaces the removal

#### Scenario: Cannot prepare safely
- **WHEN** the image is corrupt, beyond the safety budget, or animated and over 8 MiB
- **THEN** the person can replace or remove it before sending, with no silent frame loss or failed model turn

#### Scenario: Message limit
- **WHEN** a draft contains more than six images
- **THEN** Chat explains the limit before submission and preserves the draft for editing

### Requirement: Restore a rejected draft without duplicating delivery
Chat SHALL return unsaved text and attachments to their original draft if submission fails before storage. Recovery SHALL preserve subsequent edits and SHALL NOT send automatically or mistake a saved turn for an unsaved draft.

#### Scenario: Mixed files and typing during submission
- **WHEN** the person sends a prepared image and a note, then types while the first submission is rejected before storage
- **THEN** both texts, the exact preview and the attachment recipients are retained without a model request or a saved user turn
- **AND** retrying manually delivers the note, both texts and the same image exactly once

#### Scenario: Failure after storage
- **WHEN** a saved message receives an error after the submission acknowledgement
- **THEN** it remains in its conversation and does not reappear as an unsent draft
