## Context

R1 already provides a scripted turn and a streaming replay. Vault reconciliation scans the tree and writes the index through a temporary file. Activity resolves related records while constructing rows. Both costs can grow with fixture size.

## Goals / Non-Goals

Measure complete operations and isolate contributors with timing spans. Preserve ordering, visibility, freshness, failure handling and persistent bytes. No production profiler or hardware-dependent CI thresholds.

## Decisions

- Keep Rust fixtures beside crate tests and drive the existing webview through the Linux journey harness. Only explicitly started developer tests may access disposable profiles. Disable web search and use no external model. Count IPC bytes without recording values.
- Time launch through the first usable painted control, report process scope for RSS, and separate JS compilation from execution. Label Linux-only display measurements; shared code remains portable to macOS and Windows.
- Compare medians on identical inputs. For vault persistence evaluate bounded buffering with an explicit fallible flush before atomic replacement. Avoid timestamp shortcuts that miss same-size edits. Check cache contents and changed paths.

## Risks / Trade-offs

Shared CPU, page cache and display scheduling affect results. Record sample counts and limits. Defer architectural changes and distinguish component estimates from measured end-to-end gains.
