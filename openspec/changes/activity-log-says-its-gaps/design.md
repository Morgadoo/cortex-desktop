## Decisions

- **Not recorded rather than recorded unsealed.** With no key nothing is written: the log is promised as always encrypted, and a plain copy would outlive deleted chats and gather destinations and file names in one place.
- **The count lives outside `chat/`**, in `.activity-gap.json`, in the clear: two times, a number and a reason. When it cannot be written it is emptied, which needs no room, and the gap is said as "some" since the last entry.
- **A failed promotion of the head may be counted once too often**: the entry is recovered by the next writer. Rare, and it errs towards saying more.
- **Required receipts stay as they were** (`Required receipts precede remote dispatch`): "an action is never stopped" is for everything else.
