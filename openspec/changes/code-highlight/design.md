## Context

Markdown rendering must stay synchronous and free of IPC on every platform.

## Goals / Non-Goals

Keep text and controls intact. No execution, file access or network access requires approval or sandbox changes.

## Decisions

Layer 3 commands dispatch to blocking workers. The toolkit module shares compiled grammars and a 64-entry LRU in ChatState. SHA-256 covers canonical language, a separator and source. Cache only byte ranges and token kinds. Skip unknown languages and inputs above 200 KiB or 5,000 lines before parsing. The single command escapes every source slice and adds only classed spans. The batch command converts offsets to UTF-16 in one forward pass. The UI builds spans from the original text, so no highlighter HTML enters the page.

The shell observes inserted and removed elements and uses IntersectionObserver to collect visible targets for 40 ms. Only one batch runs at a time. The streaming renderer checks the original fence before marking code eligible. Diff gutters, signs and actions remain outside the parsed text. The Appearance flag lives in core preferences. Switching it off invalidates pending responses and restores plain text. Colours alone change; the contrast suite measures both themes including diff tints.

### Licence review

Arborium and arborium-highlight 2.18.2 declare MIT OR Apache-2.0. Checked the published Cargo licence for each packaged grammar: Bash, C, C++, CSS, Go, HTML, JavaScript, JSON, Markdown, Python, Rust, SQL, TOML, TypeScript and YAML all declare MIT. The transitive JSDoc grammar and Arborium tree-sitter runtime also declare MIT. These licences are compatible with GPL-3.0. No grammar is downloaded at runtime.

Syntect 5.3.0 is MIT; two-face is MIT OR Apache-2.0. Its embedded syntax acknowledgements contain 53 MIT, 13 Apache-2.0 and four BSD entries, with the permissive Sublime licence also documented for defaults. Autumnus 0.9 is a deprecated MIT facade that enables all Lumis languages. Tested its MIT engine directly with defaults off. The resolved tree-sitter grammar crates declare MIT; Lumis vendors Markdown separately. Only the Arborium set is shipped.

### Release measurements

Linux, four build jobs, stripped standalone release probes. Times in ms are first call including setup in a fresh process / mean of the next five calls with no application cache. Inputs: first 300 lines of `src-tauri/src/app.rs`, 300 of `scripts/generate-commands.py` and 2,000 of `webview/pages/app/chat/transcript.ts`, cycling files as needed. Each library rendered HTML with its native markup. Size is above a 347,808-byte pass-through probe. Build times are Cargo elapsed times against a shared build cache (baseline 0.26 s); they include different amounts of dependency reuse. These are estimates for the library, not measurements of the linked desktop executable.

| Engine | Rust 300 | Python 300 | TypeScript 2,000 | Added MiB | Build |
| --- | ---: | ---: | ---: | ---: | ---: |
| Arborium 2.18.2 | 39.84 / 3.81 | 7.82 / 2.15 | 60.38 / 24.28 | 23.46 | 18.79 s |
| Syntect 5.3 default-fancy + two-face 0.5.3 | 76.41 / 25.75 | 79.04 / 28.11 | 1325.79 / 863.20 | 3.08 | 21.05 s |
| Autumnus via Lumis 0.1.3 | 166.37 / 14.37 | 87.58 / 3.87 | 1621.45 / 226.86 | 24.41 | 142 s |

Both tree-sitter builds enabled the 15 requested language flags. Two-face embeds a fixed syntax pack to include TypeScript. Choose Arborium: the size increase is 7.6 times Syntect's, outside the twofold preference, but speed ranks first after licensing. Warm TypeScript took about 36 times longer with Syntect. Arborium also provides flat ranges, supports embedded languages and avoids depending on a deprecated facade. Grammar loading and representative token tests cover integration; no comparative accuracy score was measured.

## Risks / Trade-offs

Check connectivity, source and setting generation before applying colours. Failures leave plain text. Diff rows are parsed independently to limit work to visible lines. A multiline string or comment spanning rows may therefore lose its colour. TSX uses the TypeScript grammar.
