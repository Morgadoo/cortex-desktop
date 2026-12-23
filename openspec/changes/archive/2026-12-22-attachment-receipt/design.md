## Decisions

Use the webview Chat layer and its in-memory draft files. Display routing from the composer and classify the same data used by Send. Check the draft, selection and recipient after asynchronous work. Only process selected media on Send, with explicit confirmation for external speech and the existing Rust egress policy. No new filesystem permission, network destination or model action.
