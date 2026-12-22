## 1. Launch policy

- [x] 1.1 Clear inherited environments for both drivers and inspect authentication and discovery paths.
- [x] 1.2 Bind session grants to supported executables and resolve only the assigned saved key or existing loopback chat endpoint.
- [x] 1.3 Protect arguments, protocol output, errors, logs and retries.

## 2. Consent and verification

- [x] 2.1 Add Advanced per-agent consent and revocation and translate all strings into pt, es, fr, de and ar.
- [x] 2.2 Add synthetic child and policy tests for isolation, scope, revocation, redaction and unavailable resources.
- [x] 2.3 Verify synthetic launches and UI on Linux and validate OpenSpec strictly. macOS and Windows are deferred by the owner's decision of 22 December to target Linux only.
- [x] 2.4 Recover from missing and refused sessions as Claude Code, Codex and ACP agents report them, and keep Codex turns that reconnect.
- [x] 2.5 Tell a person who is not signed in which agent to sign in to, and keep custom agent folders for runs without a grant.
- [x] 2.6 Name agents as the app does in the rows and the dialog, shorten the dialog text, and test that the backend's notices match the translated ones.
- [x] 2.7 Run the checks in CONTRIBUTING.md under Before you push.
