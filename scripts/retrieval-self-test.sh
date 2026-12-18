#!/usr/bin/env bash
#
# The retrieval self-test (R9.16) on the project's own reports, with the real built-in models:
# harrier for meaning and Qwen3-Reranker-0.6B, each on its own llama-server. Run it before
# changing an embedding model or the reranker, and keep the numbers it prints in
# docs/modelos-locais-medicoes.md.
#
#   CORTEX_TEST_MODELS=<folder>  holds models/harrier-oss-v1-0.6b/ and models/qwen3-reranker-0.6b/,
#                                each with model.gguf and an empty .complete (the app's layout:
#                                its local data folder works as it is)
#   CORTEX_LLAMA_SERVER=<path>   the llama-server binary, unless the folder has the app's runtime
#
# or, to use servers already running (on a graphics card, or with more threads than the app's):
#
#   CORTEX_TEST_SERVERS='harrier-oss-v1-0.6b=http://127.0.0.1:8081/v1;qwen3-reranker-0.6b=http://127.0.0.1:8082/v1'
#
# CORTEX_TEST_RERANKED=<n> asks the reranker only n questions, evenly spread (it reads 40
# passages per question, slow on a busy processor).
#
#   bash scripts/retrieval-self-test.sh
set -euo pipefail

if [ -z "${CORTEX_TEST_SERVERS:-}" ]; then
    : "${CORTEX_TEST_MODELS:?set CORTEX_TEST_MODELS to the folder that holds models/, or CORTEX_TEST_SERVERS}"
else
    export CORTEX_TEST_MODELS="${CORTEX_TEST_MODELS:-unused}"
fi
cd "$(dirname "$0")/../src-tauri"
cargo test --lib the_reports_with_the_real_models -- --ignored --nocapture
