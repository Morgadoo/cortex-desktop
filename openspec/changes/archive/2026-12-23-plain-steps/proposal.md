## Why

R8.49, continuous improvement of the interface. While Cortex works, and in the line above a finished reply, a person reads what it did. Pictures of every kind of step in the real app, in Portuguese, showed lines that say nothing to someone who is not a developer:

- "Ferramentas encontradas", "Obteve o contexto", with "Entrada e resultado" under them: Cortex looking for its own tools. A reply that used nothing else still opened with that line.
- A running step said it was done ("Pesquisou na Web" with a spinner), because there was one name for both moments.
- "5 chamadas de ferramentas", "3 passos de ferramentas", "Executou Bash", "Email · Send email", and a sub-agent's row with a tool's stored name (`knowledge_search`).
- An arrow on lines with nothing to open.
- In all five languages the names mixed "Leu um ficheiro", "Ficheiro editado" and "Ler o resultado guardado"; two of them spoke to the person ("Iniciaste um comando").

## What Changes

- Steps that are only Cortex's own preparation (looking for tools, putting them away, checking or folding its context, reading back a saved result) show with advanced options on only. While one runs, the reply says "Thinking…" or "Working…".
- Each of the app's own tools has two names, for what it is doing and for what it did, in everyday words and in the same form in every language.
- The raw input and result of a step show with advanced options on only. A step that failed keeps its error, in words, for everyone.
- Counts say what was done ("Leu 3 páginas da Web", "mais 2 passos"); the word "tool" leaves the lines.
- A code run says "Executou código" or "Executou comandos"; the language, and that it ran isolated, are details.
- A step with nothing under it is a plain line.

Out of scope: the approval cards, the plan card, and the names that a connection gives to its own tools.

## Capabilities

### Modified Capabilities
- `chat/simple-mode`: what the steps of a reply say, and which of them show, without advanced options.

## Impact

`webview/pages/app/chat` (step names, the live line, the finished line, code runs), one sentence in the engine's sub-agent rows, five translations. No new setting: it follows "Mostrar opções avançadas". Nothing is removed from what is saved; with advanced options on every step is there. No difference between Linux, macOS and Windows.
