# Third-party notices

Cortex Desktop includes or downloads the following software, under its own licence. The Linux packages also carry `third-party-licences.txt`, with every Rust and npm library in them ([docs/releasing.md](docs/releasing.md#the-licences-of-the-libraries)). The AppImage also brings libraries of Debian: `./cortex_*.AppImage --appimage-extract` unpacks it in `squashfs-root/`, with the copyright file of each package in `usr/share/doc/` and the full licence texts in `usr/share/common-licenses/`.

## llmfit

Catalogue speed and memory estimates adapt the [llmfit](https://github.com/AlexsJones/llmfit/blob/main/docs/how-it-works.md) formulas and hardware data.

```
MIT License

Copyright (c) 2026 Alex Jones

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## models.dev

The context windows, prices and abilities of the models in `src-tauri/crates/cortex-kernel/src/catalog/models-dev.json` come from [models.dev](https://github.com/anomalyco/models.dev), copied and trimmed by `scripts/sync-model-catalog.py`.

```
MIT License

Copyright (c) 2025 models.dev

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Optional speech models

- NVIDIA Corporation, [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Converted to ONNX and quantised to int8 by [csukuangfj](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8). Cortex downloads that conversion unchanged. No endorsement is implied.
- [Qwen3-ASR 0.6B](https://huggingface.co/Qwen/Qwen3-ASR-0.6B) by the Qwen Team, [int8 conversion](https://huggingface.co/csukuangfj2/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25), and [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx): [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0).
- [OpenAI Whisper](https://github.com/openai/whisper/blob/main/LICENSE) and [whisper.cpp](https://github.com/ggml-org/whisper.cpp/blob/master/LICENSE), including the [quantised export repository](https://huggingface.co/ggerganov/whisper.cpp): MIT. OpenAI also lists [small](https://huggingface.co/openai/whisper-small), [medium](https://huggingface.co/openai/whisper-medium) and [large-v3](https://huggingface.co/openai/whisper-large-v3) under [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0).

## llama.cpp

`llama-server` and its libraries, from [llama.cpp](https://github.com/ggml-org/llama.cpp), run the built-in chat models. Every package includes them, in a `llama.cpp` folder among the app's resources: the prebuilt release, pinned by tag and SHA-256 in `src-tauri/src/chat/models/local_models/llama-release.json`, or, for Intel Macs, which that release has no build for, `llama-server` built from the pinned commit. A build without them (a development build) downloads the same pinned release the first time a built-in chat model is used. The Windows build also includes LLVM's OpenMP runtime (`libomp.dll`), under the Apache License 2.0 with LLVM Exceptions, whose text is in the `LICENSE-LLVM-OpenMP` file in that folder.

```
MIT License

Copyright (c) 2023-2026 The ggml authors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Phosphor Icons

The interface's icons (`webview/pages/app/ui/icon-glyphs.ts`) are path data copied from [Phosphor Icons](https://phosphoricons.com) 2.1.1 (`@phosphor-icons/core`, regular and fill weights) by `scripts/vendor-icons.mjs`. Two of them, removing a row and removing a column, are Phosphor's adding ones with the plus made a minus.

```
MIT License

Copyright (c) 2023 Phosphor Icons

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## privatemode-decisions

The Decisor's calibration (`src-tauri/src/chat/models/decisor/calibration.rs`) and the way its local tier reads first-token probabilities (`decisor/local.rs`) are adapted from [privatemode-decisions](https://github.com/edgelesssys/privatemode-decisions) by Edgeless Systems.

```
MIT License

Copyright (c) 2026 Edgeless Systems GmbH

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## noVNC

The agent's live screen (`webview/pages/app/pages/agent-screen.ts`) draws a machine's screen with [noVNC](https://github.com/novnc/noVNC) 1.7.0, bundled unmodified from the npm package `@novnc/novnc` into `vendor/novnc.js` by `scripts/build-webview.mjs`. noVNC's core library is under the Mozilla Public License 2.0; the copy of pako it includes is under the MIT licence. The source of the exact version used is at https://github.com/novnc/noVNC/tree/v1.7.0 and in the npm package. The MPL-2.0 text is at https://mozilla.org/MPL/2.0/.

```
noVNC is Copyright (C) 2022 The noVNC authors (./AUTHORS)

The noVNC core library files are licensed under the MPL 2.0 (Mozilla
Public License 2.0). This Source Code Form is subject to the terms of the
Mozilla Public License, v. 2.0. If a copy of the MPL was not distributed
with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

vendor/pako: MIT License, Copyright (C) 2014-2016 by Vitaly Puzrin
```

## Libraries under the Mozilla Public License 2.0

Cortex's program also contains these libraries, unmodified. Each address gives the source of the exact version used; those of crates.io are `.crate` files, which are `.tar.gz` archives. The MPL-2.0 text is at https://mozilla.org/MPL/2.0/.

| Library | Version | Source |
|---|---|---|
| `cssparser` | 0.34.0 | https://crates.io/api/v1/crates/cssparser/0.34.0/download |
| `selectors` | 0.26.0 | https://crates.io/api/v1/crates/selectors/0.26.0/download |
| `dtoa-short` | 0.3.5 | https://crates.io/api/v1/crates/dtoa-short/0.3.5/download |
| `option-ext` | 0.2.0 | https://crates.io/api/v1/crates/option-ext/0.2.0/download |
| Eigen, in sherpa-onnx's own code | 5.0.1 | https://gitlab.com/libeigen/eigen/-/archive/5.0.1/eigen-5.0.1.tar.gz |

ONNX Runtime 1.28.2, which sherpa-onnx contains, has an Eigen of its own, which is modified:

- Its source is commit `1d8b82b0740839c0de7f1242a3585e3390ff5f33`: https://github.com/eigen-mirror/eigen/archive/1d8b82b0740839c0de7f1242a3585e3390ff5f33.zip
- ONNX Runtime's build applies two patches to it: https://raw.githubusercontent.com/microsoft/onnxruntime/v1.28.2/cmake/patches/eigen/s390x-build.patch and https://raw.githubusercontent.com/microsoft/onnxruntime/v1.28.2/cmake/patches/eigen/s390x-build-werror.patch
- They change `Complex.h`, `MathFunctions.h` and `PacketMath.h` in `Eigen/src/Core/arch/ZVector/`, which are for IBM's s390x processors, and `Eigen/src/Core/RandomImpl.h`, where the new code is for big-endian processors only. Cortex is not built for either.

## Chart.js

Mini apps can draw charts with [Chart.js](https://www.chartjs.org) 4.6.3, bundled from the npm package `chart.js` (pinned in `package.json`) into `vendor/chart.js` by `scripts/build-webview.mjs` and served by the app at `/_vendor/chart.js`, so apps work offline. It includes `@kurkle/color` 0.6.6, under the MIT licence.

```
The MIT License (MIT)

Copyright (c) 2014-2024 Chart.js Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

## D3

Mini apps can use [D3](https://d3js.org) 7.9.2, bundled from the npm package `d3` (pinned in `package.json`) into `vendor/d3.js` by `scripts/build-webview.mjs` and served by the app at `/_vendor/d3.js`. D3's modules, `internmap` 2.0.3 and `delaunator` 5.1.0 are under the ISC licence below; `d3-ease` 3.0.2 under the BSD 3-Clause licence below; `robust-predicates` 3.0.3 is released into the public domain (the Unlicense).

```
Copyright 2010-2026 Mike Bostock

Permission to use, copy, modify, and/or distribute this software for any purpose
with or without fee is hereby granted, provided that the above copyright notice
and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS
OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.
```

`d3-ease`:

```
Copyright 2010-2026 Mike Bostock
Copyright 2001 Robert Penner
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

* Neither the name of the author nor the names of contributors may be used to
  endorse or promote products derived from this software without specific prior
  written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## three.js

Mini apps can draw 3D scenes with [three.js](https://threejs.org) 0.160.0 (release 160), bundled from the npm package `three` (pinned in `package.json`) into `vendor/three.js` by `scripts/build-webview.mjs` and served by the app at `/_vendor/three.js`, so apps work offline. The library's add-ons are not included.

```
The MIT License

Copyright © 2010-2023 three.js authors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

## Reports about code packages

The list of reported packages is made by `scripts/build-package-list.py` from the public files of [OSV](https://google.github.io/osv.dev/data/) for npm, PyPI and crates.io. Cortex shortens the records: it keeps the package, the versions, the ids, the severity and one line of each report. The records come from:

- [GitHub Advisory Database](https://github.com/github/advisory-database), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- [Python Packaging Advisory Database](https://github.com/pypa/advisory-database), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- [OpenSSF Malicious Packages](https://github.com/ossf/malicious-packages), [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0).
- [RustSec Advisory Database](https://github.com/rustsec/advisory-db), [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/); the advisories it imports from GitHub are under CC BY 4.0.
- [OSS-Fuzz vulnerabilities](https://github.com/google/oss-fuzz-vulns) and the [Erlang Ecosystem Foundation CNA](https://cna.erlef.org), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- [Global Security Database](https://github.com/cloudsecurityalliance/gsd-database), [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

Which vulnerabilities are already used in attacks comes from the [European Union Vulnerability Database](https://euvd.enisa.europa.eu/) of ENISA, the European Union Agency for Cybersecurity, whose legal notice allows its content to be reproduced when the source is named. It includes the entries of the [Known Exploited Vulnerabilities Catalog](https://www.cisa.gov/known-exploited-vulnerabilities-catalog) of CISA, the United States' Cybersecurity and Infrastructure Security Agency, under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). Cortex keeps only the CVE number and which of the two lists it.

No endorsement by any of them is implied.
