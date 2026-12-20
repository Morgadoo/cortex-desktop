# Request a Code folder at startup

Quit Cortex completely. Launch the desktop executable with exactly two arguments:

```sh
cortex-desktop --approve-folder "$(pwd -P)"
```

Use the platform's executable and an absolute local directory on Linux, macOS or Windows. Inspect the resolved path in the native dialog. OK saves it as a Code folder for the current account; Cancel leaves access unchanged. An automation test must interact with that dialog. A second launch while Cortex is running only raises the window. Invalid requests are ignored.

Open Code and select the approved folder to register the repository. This also works for a linked Git worktree. This grant does not add a folder to an ordinary chat or change tool approvals. Those folder attachments still require the native picker.
