# Third-party notices

Cortex Desktop includes or downloads the following software, under its own licence.

## llama.cpp

`llama-server` and its libraries, from [llama.cpp](https://github.com/ggml-org/llama.cpp), run the built-in chat models. The Flatpak includes the prebuilt release; other builds download the same release, pinned by tag and SHA-256, the first time a built-in chat model is used (`src-tauri/src/chat/models/local_models/llama-release.json`).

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
