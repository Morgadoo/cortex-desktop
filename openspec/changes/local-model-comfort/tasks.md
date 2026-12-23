## 1. The size of a person's own server

- [x] 1.1 Ask Ollama, `llama-server` and LM Studio for the loaded context, behind the egress gate. Test each with a server on loopback, one that does not say, and an address Private keeps from being asked.
- [x] 1.2 Keep the answer per address and model, with the rules of D2, and use it in the turn, the context tools and the context view. Test that a long chat is summarised before the server refuses it, and that a size smaller than the instructions does not summarise at every message.
- [x] 1.3 Add the requests to `docs/network.md` and the list of network clients.

## 2. Read ahead

- [x] 2.1 Put the text that depends on the message last. Test the order.
- [x] 2.2 Build the request with the turn's functions. Test that the bodies match up to the message, for a new chat, a project chat and a chat with history, and that nothing is written.
- [x] 2.3 Send it under the rules of D5 and D6, with a smaller batch on the processor. Test each rule, and that a real message takes over.
- [x] 2.4 Ask from the composer when the person starts to write. Test that it asks once.
- [x] 2.5 Measure seconds to the first word with and without, five times each, and write it in `docs/ensaio-modelo-local.md`.

## 3. Words

- [x] 3.1 The failure card of a model on this computer, in five languages, with pictures before and after. Test it.
- [x] 3.2 The routine tool names the page as the person sees it. Test it.

## 4. Checks

- [ ] 4.1 Run the checks listed in CONTRIBUTING.md under Before you push.
