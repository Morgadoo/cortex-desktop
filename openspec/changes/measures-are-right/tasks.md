## 1. Proposal

- [x] 1.1 The orchestrator answers the decisions of design section 12, and the design and requirements follow the answers

## 2. O1a: the numbers are right

- [x] 2.1 Before any change, run `perf_baseline` five times with its profile in memory and five on the disk, and write the numbers down
- [x] 2.2 Add the columns and indexes; tests with a file of today, one written by both versions in turn and a busy one
- [x] 2.3 One transaction for each call, which does not wait for the disk; an ignored test that times 1,000 calls in a folder given to it
- [x] 2.4 The clock of a call; tests with a paused clock for one card, two at once, a card inside another call and a stop
- [x] 2.5 Mark every wait of design section 2, with a test for each, a worker's card and `message_agent` included
- [x] 2.6 How each tool call ended, kind of error, size and place; tests of a stopped, a declined and a refused call, and of a written tool, whose stopped runs do not count for the lifecycle
- [x] 2.7 Totals of a request and its parent; tests of calls made at once, a tool that calls a tool and `delegate`
- [x] 2.8 One record for each attempt of a model; tests of a retry, an outage, a reply that broke off, a backup model and a stop
- [x] 2.9 The same for summaries, questions beside the chat and other apps' requests; tests
- [x] 2.10 Median, 95th percentile, kinds of error and calls that did not run in the built-ins, and `get_run` for any run; tests of each definition, of an empty period and of the length of the report
- [x] 2.11 Every cost that a chat counts is here too, and external programs; one test through every place where a chat's cost grows that compares the sums, and one for each way a program reports

## 3. O1b: what stays and what goes

- [ ] 3.1 Days older than 35 become totals, and totals older than 366 go; tests of each reader of design section 6 on both sides of the limit, of a pass that is cut short and of one made twice
- [ ] 3.2 The limit on the names of a day; a test that the sum stays the same
- [ ] 3.3 Chats deleted for good, temporary and confidential chats, removed connections, in every table that holds their ids or names; tests that read the bytes of the file and its log for them
- [ ] 3.3b What was only offered to a request stays 7 days; a test of `get_run` on both sides
- [ ] 3.4 The words of ratings are not written here and the old ones leave the file and its log, except those that no chat holds; tests of the bytes of both, in place of the six that read the words back
- [ ] 3.5 `docs/data-formats.md`, and the numbers of 2.1 and 2.3 before and after in `docs/performance.md`

## 4. O2: the page

- [ ] 4.1 Commands for the period and for one request; tests, with a confidential and a deleted chat
- [ ] 4.2 The page with its empty, loading and error states; tests of its model
- [ ] 4.3 One request step by step
- [ ] 4.4 The footer, Settings, the menu, the agents' pages and the command palette use the same sum for the local month; remove the dialog; tests that they agree, and of the last hours of a month west and east of UTC
- [ ] 4.5 Five translations and the search words; pictures in both themes, in Arabic and in a narrow window; keyboard
- [ ] 4.6 A journey with invented data: a request with a card that waits, then the page

- [ ] 4.7 Propose the zip of a month, with its size

## 5. Checks, for each branch

- [ ] 5.1 Everything under "Before you push" in CONTRIBUTING.md
