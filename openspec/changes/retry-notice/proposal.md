## Why

R2 (Chat). In a trial on 22 December the model's service could not be reached. The engine tried three times, as designed, but only the log said so: the person saw "Thinking…" and a timer for about 95 seconds, then an error card. Someone who waits needs to know what is wrong and that they can stop.

## What Changes

While a failed model call is made again, the line that shows the wait says in plain words that the model's service is not answering, is busy or had a problem, when Cortex tries again and which attempt it is. A short hint says that the person can wait or stop. The line goes back to normal once the service answers. The same words show on a sub-agent's row, in Activity and Today, and in the terminal chat.

Out of scope: the number of attempts, the waits between them, connection timeouts, following a provider's `Retry-After`, background errands (titles, follow-up suggestions), the voice overlay, and external agents, which retry on their own.

## Capabilities

### New Capabilities
- `chat/retry-notice`: what a waiting person sees while a model call is made again.

## Impact

Two new turn events, the live reply in Chat, five translations. No new setting, network request or stored data. The behaviour is the same on Linux, macOS and Windows; for now it is verified on Linux only, by the owner's decision of 22 December.
