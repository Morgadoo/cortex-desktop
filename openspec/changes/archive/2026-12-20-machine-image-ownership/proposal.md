## Why

R6.28 follows R6.2 (report 07 §5.1, decision C7). On 18 December 2026 a build deleted another installation's machine images from a shared Podman store. Each lost image costs about 1.4 GB to rebuild.

## What Changes

Label each new image with a hash identifying its installation. After a successful build, remove only older tags owned by that installation. Changing recipe tags, claiming existing images and manual cleanup are out of scope.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agents/machine-image`: limit automatic cleanup to images built by this installation.

## Impact

Linux Podman build and listing arguments and their fake-runner tests. No interface, dependency or network changes.
