## Context

The agent button and stream panel share a CSS selector. Title generation reads the first exchange and checks the fallback before saving.

## Goals / Non-Goals

Keep the shared Linux, macOS and Windows interface readable and preserve explicit decisions. Avoid new network calls or sandbox privileges.

## Decisions

Separate stream selectors, mark generated DOM leaves, use native disclosure and system font fallback. Keep greeting titles provisional until a real exchange, checking the stored name before writing. Trace optional refresh errors separately from submitted requests. Use the existing engine gate and require effective isolation before automatic execution.

## Risks / Trade-offs

Match whole greetings conservatively so short requests count. A runtime name alone cannot establish safety. Font coverage depends on the system.
