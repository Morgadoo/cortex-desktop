## Decisions

Keep full reads for existing consumers. Page the store's logical turns in the command layer, retaining original message indices and checking the snapshot before combining pages. The Chat UI owns placeholders, compensates for height changes above the reader and keeps the live slot independent. Resolve navigation against loaded history on demand. All platforms use the same local store permissions and webview code; no additional file access or model actions.

## Trade-offs

The store still decodes a whole local file. Paging bounds transmission and rendering; repeated reads cost more when traversing the entire history.

## Reading and navigation

An omitted `before` keeps the legacy response. Zero requests the tail. A positive offset is exclusive in the folded turn list; a page can include one extra prompt so a version switcher always has the preceding prompt. The revision is a local equality check over the decoded snapshot. A different revision triggers a fresh read before retrying. It grants no permissions.

The webview estimates heights before first mount, records actual heights on eviction and compensates for movement of the first visible turn. Focused controls, editors, media, open details and selected content stay mounted. Print and multi-select temporarily expand all turns. Ctrl/Cmd+F searches message text and repeats from the last match. Existing search results and citations reuse the same view. No new strings are needed.
