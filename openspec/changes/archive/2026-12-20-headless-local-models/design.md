## Decisions

Use the same `dirs::data_local_dir` as Tauri plus the app identifier. The config folder is not the local data folder on Linux or Windows. Register the path once after the data safety checks and before dispatch, without creating directories or starting inference.

Keep the existing headless turn, approval and sandbox rules. Test the actual binary on Linux with an isolated home, separate XDG roots and the fake llama-server. This catches accidental use of the config directory and exercises the Privado route without model downloads. macOS and Windows share the production resolver but are not covered by this subprocess test.
