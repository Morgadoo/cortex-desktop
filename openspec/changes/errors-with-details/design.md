# Design

**Why a mark in the message.** Commands answer the window with a string. A structured error would change every command; a mark is read in one place (`ui/failure.ts`) and written in one (`said` in `chat/toolkit/code.rs`), as Private's refusal code is.

**Why not a toast.** A toast leaves by itself and has nowhere to open. The design system already puts an error's own words under Details in `error-card`, with the copy button there.

**Only the window reads the mark.** `ChatError::Invalid` keeps the marked text; `From<ChatError> for String`, the window's boundary, hands it on, and `Display` (logs, records) drops the mark lines. A command's text that becomes a tool result loses them in `guarded_call`, the one place every tool call passes.

**Safety net.** A marked error that reaches the generic report (`core/call.ts`) opens the same dialog with a general sentence, so words are never a passing message.

**All platforms.** Nothing here depends on the platform.
