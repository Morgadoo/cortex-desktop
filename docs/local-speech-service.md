# Local speech

From `src-tauri`, build `CARGO_BUILD_JOBS=4 cargo build -p cortex-speech`. Keep the executable beside Cortex (including `.exe` on Windows). The service uses the same model choice as dictation, including automatic selection by available memory. With `local-models`, Whisper Q5 entries such as `whisper-turbo-q5` use the catalogue's `model.bin` directly. Parakeet and Qwen3-ASR stay in process; select Whisper to serve other apps. For Candle Whisper models, Cortex converts the installed safetensors once into `models/whisper-<size>/ggml-<size>.bin`. Allow extra disk space for the FP16 cache and use Show token before dictating to prepare it. No weights are downloaded on launch.

Choose Model → Speech to text → Built-in → Advanced: local speech service. Save, then show or copy the token. Login starts Cortex too. The child exits with Cortex; to run independently use a different port:

```sh
cortex-speech --model model.bin --id whisper-tiny --port 17840 --token-file speech.token --idle 10
curl -H "Authorization: Bearer $TOKEN" -F file=@speech.wav -F model=whisper-1 -F language=en -F response_format=verbose_json http://127.0.0.1:17840/v1/audio/transcriptions
```

Set `TOKEN` privately from the application data folder's `speech.token` or the standalone file. Protect its directory. Zero idle minutes keeps the model loaded after first use. `/healthz` is public; `/v1/models` and both audio routes require bearer authentication. Batch accepts mono 16 kHz PCM16 WAV and returns `json`, `text` or `verbose_json`. The verbose response describes the entire recording as one segment.

Connect to `ws://127.0.0.1:17840/v1/audio/stream` with the same header (browser: protocols `speech`, then the token). Optionally send a language code as text. Send signed little-endian 16 kHz mono PCM in 100–250 ms binary messages. Each `partial` replaces the current preview; `committed` is the stable prefix. Append every `final` once, even identical ones. Send `end` and wait for `done`. Measure with `CARGO_BUILD_JOBS=4 cargo run -p cortex-speech --example bench -- speech.wav speech.token 17840` (English).

Send the language code (for example `pt`) before the first audio message. Previews require one second of detected speech and, for intermittent speech, at least 1.6 seconds of context. Each further preview needs 1.3 seconds of new audio. Slow decoders can skip previews while draining queued audio. A pause of 600 ms ends a phrase (400 ms after five seconds); the hard limit is 12 seconds. At `end`, the service trims trailing silence from uncommitted audio and skips tails shorter than one second or below the speech threshold. It suppresses exact and near-duplicate closing suffixes. Separate phrases completed at pauses can still be identical.

## Optional acceleration and container

Build with `--features vulkan` or `--features cuda` using the respective SDK. For Vulkan, install libclang and run this from the repository root. A separate target directory avoids reusing the CPU-only bindings configured under `src-tauri`.

```sh
CARGO_BUILD_JOBS=4 cargo build --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target/vulkan -p cortex-speech --features vulkan
```

Vulkan supports integrated GPUs, including Intel Arc. Automatic selection tries discrete GPUs first, then integrated GPUs, the NPU if enabled, and finally CPU. The service logs its choice on load. Authenticated `/v1/models` reports `data[0].device` (for example `vulkan:Intel Arc` or `cpu`), or `null` while unloaded.

For Intel NPU add `openvino`, set `WHISPER_OPENVINO=ON` for the native build in a fresh build cache with OpenVINO configured, and provide matching `ggml-<size>-encoder-openvino.xml` and `.bin` beside the weights.

From `src-tauri`, create a private writable `data` directory and put the weights in `models/model.bin`. Use Podman or substitute Docker:

```sh
podman build -f crates/cortex-speech/Containerfile -t cortex-speech .
podman run --rm -p 127.0.0.1:17840:17839 -v "$PWD/models:/models:ro" -v "$PWD/data:/data" cortex-speech
```

The image defaults to CPU. GPU images also need matching SDKs at build time, the Cargo feature and runtime libraries. For NVIDIA CDI pass `--device nvidia.com/gpu=all`; for Intel Vulkan pass `--device /dev/dri` with render group access. Keep the port published only on loopback. `--allow-remote` is required inside the container for port forwarding; HTTP and WebSocket traffic is unencrypted and anyone on its network can reach the listener. Use an isolated network.
