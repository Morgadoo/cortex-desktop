## Why

R2 (Chat) and R13 (long work). In a trial on 22 December a long build in Code ended because the model's service stopped answering for a few minutes. Cortex tried three times in six seconds and gave up, with an hour of work half done and nobody at the computer. Meanwhile Settings said the service was "Active", because a key was saved.

## What Changes

- When a turn already has work done and the service cannot be reached, is busy or is failing, Cortex keeps trying, at growing intervals up to five minutes, for up to 60 minutes. The limit is an advanced setting, with "Do not keep trying" as one choice. A first question still fails within seconds.
- A refused key, an account out of credit and a model that is not allowed are never waited for.
- A backup model still takes over first, before any long wait.
- The waiting line says since when the service has been away and when the next try comes, with "Try now" and "Stop".
- Waiting does not use up the turn's time limit, and nothing but the retry itself is sent.
- When the computer wakes from sleep, Cortex tries at once. If Cortex closes during the wait, the chat offers to continue; it does not start by itself.
- A reply that begins and breaks off is started again at most twice in a step, since the service may charge for each. The card's details then say how often it broke off, and its estimated cost counts in the chat's total and in every limit.
- A sub-agent waits as the turn that started it does. Routines and headless runs follow the rules in the design.
- Settings → Model says what the last real call to each service showed: "On, no answer since 17:13" in place of "Active", with Test next to it. Nothing is asked in the background.

Added later (R2.43): when a service says how long to wait (`Retry-After`), the quick attempts and the long wait are never shorter than that, up to their own longest interval, and reaching a service is given up after 12 seconds.

Out of scope: choosing another model by itself, external coding agents (they make their own calls), and starting again by itself after Cortex was closed.

## Capabilities

### New Capabilities
- `chat/service-outage`: what a turn with work done does while its model's service is away.
- `settings/provider-status`: what Settings says about a service, and where it knows it from.

### Modified Capabilities

None.

## Impact

The turn engine (retry, time and cost budgets), one field in a chat's usage with a default, one classification in `cortex-kernel::provider_error`, one command (`chat_try_now`), one field in the task limits file with a default, the waiting line, two Settings cards and five translations. No new network destination and no stored content. Verified on Linux; macOS and Windows are deferred by the owner's decision of 22 December.
