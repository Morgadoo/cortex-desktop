## Why

R3.27 (Código), live test F20 on 19/12: a delegated background command asked in Automatic. Workers always set Ask, and terminal tools are added after tool filtering.

## What Changes

- Inherit the parent's approval mode and cap worker access at the parent's scope and tools.
- Start ordinary offline task commands without a card in Automatic. Ask for network requests, host execution, irreversible actions and stricter interactive modes.
- Register a worker's background commands with the task's chat and stop them when the worker reports. Keep a worker's grants with the task's chat.

## Impact

Turn engine, delegation, Rust tests and plan row R3.27. No new sandbox backend, network access or interface strings.
