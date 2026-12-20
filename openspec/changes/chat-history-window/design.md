## Decisions

Keep full reads for existing consumers. Page the store's logical turns in the command layer, retaining original message indices and checking the snapshot before combining pages. The Chat UI owns placeholders, compensates for height changes above the reader and keeps the live slot independent. Resolve navigation against loaded history on demand. All platforms use the same local store permissions and webview code; no additional file access or model actions.

## Trade-offs

The store still decodes a whole local file. Paging bounds transmission and rendering; repeated reads cost more when traversing the entire history.
