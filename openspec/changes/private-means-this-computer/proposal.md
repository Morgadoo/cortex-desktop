# Proposal: private-means-this-computer

## Why

Privado promises that nothing leaves the computer, and a confidential classification promises
that a text stays here. Both have to mean the same everywhere: the same answer to "is this on this
computer?", asked before every request and not only before the first one. Roadmap phase R13
(reliability), from the review before the first version; it extends R5.8 (Privado) and R5.10
(confidential content).

## What Changes

- One function says whether a model is on this computer, from the address its requests go to.
  Privado, confidential content, the personal-data filter, backup models, routing, reading images,
  the activity log, notebooks, cards, budgets and prices all use it.
- No model elsewhere that only chooses a model, an agent, a title or a completion gets the text of
  a confidential chat, or of a message that refers to confidential content.
- Passages of a confidential library go to no embedding or reranking service elsewhere. Such a
  library is found by its words.
- A connector's server elsewhere gets no request while Privado is on, signing in included, and
  turning Privado on closes the open sessions.
- Privado is asked again for each address a redirect leads to, and a key or what was typed stays on
  the origin it was sent to.
- What other apps ask through the local API follows a chat's rules: the personal-data filter, the
  agent's monthly budget and the activity log.
- With Privado on, the app makes no client for a model elsewhere, so testing a model in Settings is
  refused as a chat is.
- Model settings that cannot be read count as Privado on everywhere, and the window says why.
- The documents and photos of a confidential library are read on this computer only.
- The personal-data filter also covers what the app asks about a chat: its summary, its title and
  its project card.
- Privado is asked again right before each request, download and start, also for what was prepared
  before it was turned on. Its switch is a command of its own, which answers once the sessions
  elsewhere are closed.
- What a chat holds and refers to is read in one place, for its turns and for what the app asks on
  the side: completing, translating or improving a text, follow-up questions, reflection and cards.
- The question of a chat that stays here goes to no embedding, reranking or vector service elsewhere.
- What cannot be read counts as confidential: a chat, a library, an artifact, the privacy settings.
- With Privado on, isolated code has no network and no container image is downloaded or built. The
  chat says so in one sentence.

## Out of scope

- Commands that the person approves to run outside the isolation: they keep this computer's network.
- Programs the person set up that connect by themselves: a local connector, a coding agent, Git.
