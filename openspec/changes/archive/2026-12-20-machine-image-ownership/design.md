## Context

Recipe tags allow several installations to reuse one image. A repository listing alone cannot tell which installation built it.

## Goals / Non-Goals

Keep recipe reuse and protect foreign and unlabelled images. Leave machine approval, sandboxing and the Linux-only availability of Podman unchanged on Linux, macOS and Windows.

## Decisions

In `toolkit/machines/image.rs` (layer 1), hash the path bytes of the fixed `chat/machines/image` directory under the installation's data folder with SHA-256. Both build entry points already pass this directory. The `cortex.install` label contains only hexadecimal digits as its value, and the recipe tag stays independent of the installation.

After a successful requested build, add `--filter label=cortex.install=<digest>` to the existing repository query. This avoids an inspect command per image. Keep the exact repository and current-tag checks and plain `rmi`. If listing fails, skip cleanup. The existing runner executes these commands without a shell or additional privileges.

## Risks / Trade-offs

Builds sharing one data directory share ownership. Moving the directory leaves older images behind, as does upgrading from a version that wrote no label. Podman labels belong to images, so aliases of one image share its owner.
