## Why

R1.11 addresses the long chats and history IPC findings in the December 20 performance audit. Opening 500 messages took 835 ms at the median.

## What Changes

Open the latest page and mount turns near the viewport. Retrieve older pages for scrolling and navigation. Target a first frame below 200 ms. Storage, model context and global search are out of scope.

## Capabilities

### New Capabilities
- `chat-history-window`: incremental reading and navigation.

## Impact

Local conversation IPC and Chat on Linux, macOS and Windows. No new settings or network access.
