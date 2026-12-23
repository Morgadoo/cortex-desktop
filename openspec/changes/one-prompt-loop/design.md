## Measurement

- One sentence goes into the real app's composer, in an empty profile, with one model in every role. Nobody helps. An approval card is answered once and counted as an intervention.
- Prompts and rubrics are files kept outside the repository, one folder each. A working set guides the changes. A reserved set, frozen before the first result, only confirms them. Plain questions guard cost and time.
- Every step reports three numbers: results that open in Cortex, function inside Cortex's app frame, and function in a plain browser page. The frozen rubrics are the same for the last two.
- Each version runs at least three times per prompt. Pictures are judged without knowing the version.
- **Rule:** a step stays if the mean score rises by more than the spread between runs of the same version on the working set, does not fall on the reserved set, and a plain question takes no more time, tokens or calls. Unclear results are recorded as unclear.

## Decisions

- **Where:** the decision is the kernel's (`finish.rs`, no Tauri); wording and tools belong to `chat/turn/engine/` (layer 2) and `chat/toolkit/` (layer 1).
- **Limits:** the existing cost, time and step limits bound every added step. Stop ends an added step like any other.
- **Delivery:** the engine keeps a page the turn would leave out of reach by adding the `canvas` call the model could have made, so the usual path saves and shows it. It takes one whole page of at least 3,000 characters: the one in the reply, else the one written in the work folder during this turn, with the local text files it names. It does so once a turn, only when nothing was made in a canvas. It leaves the files alone in a chat with a folder of its own and in a folder that holds a project, where they are the result; and in an unwatched run, where nobody is there to open an app and the task, automation or webhook that started it says how its result is handed over. A page made before the turn is not taken when the turn changes it: the turn that made it already kept it as an app, and told the assistant to change the app.
- **Where a note goes:** the engine's notes were written into the last tool's result, because Mistral's chat template takes only the assistant after one. A careful model reads them there as an instruction that came with the tool's output, and it is right to. In direct calls to claude-haiku-5-5, ten for each, the question of the end check was followed twice and told to the person nine times; as a message of its own it was followed ten times and never told. A message the person sent during a turn was left out in three of ten, and in none on its own. After a cut reply, which asks for a small version first, eight each, the next reply took a median of 24,000 tokens instead of 66,000 and wrote a first page of 13,000 characters instead of 23,000. The part of the next request that the service has cached is the same in both places. So the habit is kept useful: only the app's notes and the person's words leave a result. A note says it is from Cortex, which no longer mixes "the app" with the app the model makes. What a command printed goes in as a call and its result. Mistral's models, and any that refuse the order once, get today's shape, made for each request and never saved. There an imitated note cannot be told from a real one, as before.
- **Reading the work folder:** the same guarded read as project instructions: a path without `..`, real folders on the way, no links, no second name for the file, and a size limit.
- **Opening the result:** an offscreen WebKit view with its own empty, in-memory context, which has neither the app's commands nor the network. It opens the page that an app's own window uses, so the frame's flags and content policy are the person's own, and it finds what the person would find: storage that throws, a mouse that is refused, a download that does not start. It has a time limit and opens only apps made in the turn. A trial with a baseline result drew it, clicked its button, and returned its errors and a picture, on X11; Wayland is not checked yet. `browser_view` was not used: it needs a Chrome the person may not have. Linux only for now; elsewhere the step is skipped.
- **Using the result:** the model writes the steps, at most 12, because only it knows how its app is used and how its late states are reached. The page's own code answers them, so nothing of the person's system is clicked. The mouse capture is answered by a stand-in: a hidden window has no focus, and the person's pointer must never move. WebKit hides the text of errors inside the sandboxed frame, so when there was one the app is opened a second time without the frame, only to read it.
- **The question:** "What would the person who asked miss first?" It does not ask whether the app runs, which the look already says, and it names no kind of app.
- **How many looks:** the model is shown the app once, to compare it with the request, and a second time only when it opens with an error after the changes. Every change is opened once out of sight, which costs seconds and no reply. The model's own trials count against the turn's steps, like any call.
- **Never worse:** the engine remembers which version of the turn opened with the fewest errors. When the rounds are over and the last one opens with more, that version comes back as a new one, with a line in the chat. Another error in place of the first is no reason to go back, because one error can hide the next. What only the model's steps bring about is not counted: the steps differ from one trial to the next.
- **What the picture cannot say:** the view draws without the graphics card, so the report tells the model that how slow it is means nothing. Cortex's own line above the frame is hidden from the picture and the text.
- **While the person looks:** the card is there before the first look. A review of what changed makes sense for something the person had; for an app the same turn made, the panel keeps the running version and offers the newer one.
- **While a long file is written:** the count of lines says that something is coming and how fast, which "Working" does not. A share of the whole would need a total that nobody knows. Short calls keep their own words, because a count that shows for a moment only distracts.
- **Safety:** opening a result runs it without network, in the same sandboxed frame policy as the app's own preview. It reads only the chat's own files, so it needs no new approval.

## Results

One model (claude-haiku-5-5) in every role. The marks cover what works, not how it looks. The first figure of every round is how many results open in Cortex; it was added after the baseline was seen.

| Version | Opens in Cortex | Building game | Team shooter | Household budget |
|---|---|---|---|---|
| Baseline, 3 runs each | 2 of 9 | 60 % (0 to 90) | 49 % (0 to 92) | 95 % (92 to 98) |

The shooter's second run is an upper limit, read from its code: it needs the internet and did not run.

Causes, by weight: the result does not arrive as an app; the reply is cut at the output limit; the assistant cannot try what it made; it stops after a first version.

**Taken out**

- *A note that more steps were possible when the reply lists missing parts*: the baseline replies did not list them, so it had nothing to act on.
- *Medium effort after a cut reply*: taken out for a wrong reason, that medium is this model's default. It is when nothing is sent, but the app sends high in every request of a chat whose speed is "Think", which the requests it makes show. In 12 direct calls, sending nothing gave 4,430 tokens of output on average, low 3,350, medium 4,320 and high 6,210. Low and medium are therefore measured against today's high (task 2.5).
