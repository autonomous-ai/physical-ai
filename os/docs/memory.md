# The lamp's memory

`pai-memory` (`crates/memory`) keeps what the lamp remembers from one day to
the next: a journal of every exchange it took part in (what it was asked, as
the provider wrote it down, what it answered, and when) and the things it was
asked to keep ("remember that I take my coffee black"). It is decision 12 of
[brain-build.md](brain-build.md). Memory is one person's: what nobody known
says is under the person id `everyone` ("said in this room"), what someone
the eyes know says is under theirs (since #764, "Each person's own" below),
and no request gives one person's memory in answer to another's.

**What exists and what we take.** Keep the raw journal as evidence, use
SQLite FTS5 for ranked keyword retrieval, and let a separate model propose
small observations with explicit source links. The studies behind that
choice are recorded below. The implementation and public retrieval
comparison are in [memory-days.md](memory-days.md) and
[memory-evaluation.md](memory-evaluation.md).

Health reporting reuses the existing `Diagnostic` message and its one-second
cadence, as Actions does. It keeps V1 telemetry's
separation of delivery failures from component failures, with one worker
instead of synchronous publication in the request loop. The source review is
in [reuse-decisions.md](reuse-decisions.md#memory-health-task-28-2026-10-14).

**Two modes.** The JSONL mode described first below remains the default.
`--memory-days` enables the new store and request extensions. Its current
host results and First's lamp runs are in [memory-days.md](memory-days.md).
The optional health report below changes no Voice caller or deployment,
and configures no model.

Task 29 adds an optional Voice client for ranked results, frozen notes with
provenance, linked journalling and a background conversation-end receipt.
It requires `PAI_MEMORY_DAYS=on` in the provider worker as well as the
existing Memory socket. The coordinator forwards only that exact switch
value to the provider role; the complete gate remains pending. Its Mac client
timings are in [the task 29 evidence](verification/memory-voice-host-20261014/README.md).
See [the client contract and played scenes](memory-days.md#opt-in-voice-client-task-29).

## Memory services

With `--bus-root`, pai-memory serves four bus names alongside the existing
sockets. The same loop owns the store, health counters and `memory/forgot`
notifications. Callers that still use sockets need no changes.

| Service | Type stem | Allowed unit and user | Body |
|---|---|---|---|
| `memory/remember` | `pai_msgs/Remember` | pai-voice.service as root | A private `remember` request |
| `memory/recall` | `pai_msgs/Recall` | pai-voice.service as root | A private `recall` request, or `{"ahead": ...}` (below) |
| `memory/remember` | same | pai-mind.service as pai (Brain v3) | A `remember` (the default; `too_long` over 300 bytes, and then nothing is kept), or an `append` of a line it answered: `{op: append, at_unix_ms, heard, said, person?}`. Or `{op: whose, speaker, lines: [[id, at_unix_ms]]}`: whose earlier lines of the room's were, once the eyes know the face (0.239). Each with `speaker?`, memory's id of whoever said it when their face is known (contract 0.239). Or an `asked`, below |
| `memory/remember` | same | pai-mind.service as pai (contract 0.239) | A correction: `{op: remember, at_unix_ms, text, replaces, shown, speaker?}`. `replaces` is the `id` a `with_room` recall gave a kept thing, `shown` those the answer was given. The text takes its place in whosever scope it is. Refused `not_shown`, `unknown`, `not_kept`, `inactive` or `too_long`, and then nothing is written |
| `memory/remember` | same | pai-mind.service as pai | `{op: asked, at_unix_ms, text, person?, until_unix_ms?, secret?, when?, takes?}`: what that person asked of the lamp from then on ("never tell me the weather", "be a pirate"), the room's with no `person`; one line of at most 280 characters, and of 300 bytes with its marks, never cut (`pai_msgs::memory_asked`). Kept in the scope the voice's rules are in (`r-<hex>`), so what people asked before is on the same list, its marks left out. With `when` ("when I'm back") it is to be done once, when that has happened, and `text` begins with it (contract [0.433](contract/0.433.md)). With `secret` its words are told in that person's own talk and on the owner's own lines alone; the room's list says only that there is such a one. `takes`, an `asked_back` as below, is the one whose place it takes: gone in the same write, or neither is changed. Never in a recall. Gone with a forget of the person |
| `memory/remember` | same | pai-mind.service as pai (contract [0.366](contract/0.366.md)) | `{op: set_up, person, yes}`: that person said that it was them who set the lamp up, or that it wasn't. Only their id is kept, in the pages' `set_up.json`, never the store. Refused `known_already` while the eyes know the owner, after an earlier no, and for a face they don't know. Gone with a forget of that person, of everybody, and once the eyes don't know the face any more |
| `memory/recall` | same | pai-control.service as pai | Only `{"is_owner": id}` with a valid person ID. Memory returns just `{"owner": true}` or `{"owner": false}`. Extra fields and all other requests from control on this service are refused before dispatch. Without a yes the model reply stays private. |
| `memory/recall` | same | pai-mind.service as pai (Brain v3) | The same |
| `memory/recall` | same | pai-mind.service as pai (contract 0.239) | With `with_room: true`: the lines of `person` and the room's in one list by time, the room's alone with no `person`; never another person's own. At most 200 lines and 32 KiB of words, and no more than one message of the bus takes; `more` says that there was more. With `fused: true` they are found by meaning, words and names together (`semantic.rs`); `words_first: true` beside it gives what words and names find at once, and begins the question's meaning for the ask that follows. With days asked, what was kept on them comes too, whatever the words, also when it was put right since (`changed: true`, in the words it has now), and meaning looks among the lines of those days alone; what else was said on them comes after what the words find, as far as it fits. `rank`, when there is a question, is each line's place among those it found, best first (1 the best), which their order by time no longer says; with a person and the room the best of each come in turn, and the days' other lines have none. `id` is the line's number in the whole store, as each person's ids are counted from 1 by themselves. `kept_that_day`, on a kept one, is how many were kept that day in all, theirs and the room's, as what a question finds of a day can be a part of it. `said_those_days`, beside the entries when days are asked and nothing is left out by `guest` or `not_ids`, is how many exchanges those days have in all, told or not. `speaker` is `this` (the `person` asked for), `other` (another one memory knows, with their `name` when the eyes have one, or the owner's), or absent (nobody knows, or a guest); never an id |
| `memory/forget` | `pai_msgs/Forget` | pai-voice.service as root | `forget`, `forget_last`, `forget_all`, `forget_person` or `forget_said` |
| `memory/forget` | same | pai-mind.service as pai (Brain v3, contract 0.105) | Only `{op: forget_about, about: [[word]], speaker?}`, `speaker` who asked it when the lamp knows: the room's talk, kept things, page lines and what the night wrote from the room's lines, with all of a subject's words ([0.105](contract/0.105.md), [0.278](contract/0.278.md)) |
| `memory/forget` | same | pai-mind.service as pai (contract [0.297](contract/0.297.md)) | Only `{op: forget_person, person, said: true}`, once that person said yes to its question: with their own entries, the room's lines they were seen saying. The answer's `owner` says whether they are who set the lamp up, and `unseen` whether the room has words with nobody beside them, which stay |
| `memory/forget` | same | pai-mind.service as pai | `{op: asked_back, id, person?}`: that one taken off that list; `removed` is 0 when they asked nothing under that id |
| `memory/forget` | same | pai-thought.service as root (contract [0.433](contract/0.433.md)) | Only `asked_back`, as above: what somebody asked to be told once, when they have heard it |
| `memory/forget` | same | pai-cloud.service as pai | Only `forget_person` with a known person ID |
| `memory/forget` | same | pai-control.service as pai | Only `forget_app_facts` with an installed app source |
| `memory/person` | `pai_msgs/MemoryPerson` | pai-skills.service as pai | Only `{"who": "owner"}`: the owner's name, below |
| `memory/page` | `pai_msgs/MemoryPage` | pai-thought.service and pai-learn.service as root, pai-mind.service and pai-world.service (`told` only) as pai | Only the page asks: yesterday's, today's, the place's, its own, one person's or a `learned` list, below ("The pages"); and, to pai-mind and pai-world alone, all that is told in one answer (`told`, contracts 0.239 and 0.609), to pai-thought that answer's one person (0.245) |
| `memory/remember` | same | pai-thought.service as root (contract 0.103) | Only `{op: moment, at_unix_ms, feeling?, text}` with its JPEG attached, at most 512 KiB: kept for good as `Pages/moments/<unix ms>.jpg` and `.md`, never the store. Refused `no_picture`, `bad_picture`, `bad_moment`, or `full` at 512 MiB of moments |
| `memory/remember` | same | pai-learn.service as root (contract 0.100) | Only `{op: learned, begin: true}`, answered the lists' mark, and `{op: learned, from: mark, list: [text]}`, at most 40, with `person` for one person's: that `learned` page, replaced, or refused `forgotten` when something was forgotten since the mark (below, "The pages"); never the store |
| `memory/remember` | same | pai-learn.service as root (contract [0.527](contract/0.527.md)) | Only `{op: left_there, speaker, number, at_unix_ms}`: what the lamp asked in that exchange of theirs, they left there. Answered `left`, false when it is gone or isn't theirs |
| `memory/recall` | same | pai-learn.service as root (contracts 0.100 and 0.239) | Only `{op: said_after, after, limit, person?}`: what that person said after the line with that number in the whole store, oldest first, the room's lines of theirs among them; with no person, all that stands with the room. And `{op: said_by, back}`: everybody who said something, each with the number their newest `back` lines come after |

Use the socket request fields inside the service body. All five services
are private, forget too (the PM's 14 Dec ruling, a deletion request is
private): only the server receives these requests
and replies go directly to the caller, so a caller that names memory's user
as its server (`service::Client::new_private_from`) knows the reply is
memory's. For remember and recall, `op` may be omitted and must match the
service if present. Public `done` receipts contain no memory text. The
forget service requires an explicit `op`. Send identifiers only. Its reply
omits history continuation tokens. Cloud and Control use the same strict two-field checks
as the narrow socket, each for its own operation.

Use a fresh opaque `call_id` per call and reuse it on retries. Within the bus
server's retained history a repeated write returns the previous outcome
without another mutation or notification. The cache is local to the running
server. Socket requests and bus writes invalidate retained recall replies so
a retry cannot recover text that was forgotten. A failed call returns an
error code. The caller's unit and UID come from the kernel.

**Whose a recall is** (the PM's 21:18 item 3 on #12464): each entry of a recall's reply on the
bus also says `speaker`, where `pai-mind` reads it. Every request is for one person, so all of an
answer is one person's: `"this"` when the ask names a person (every entry is theirs), `"unknown"`
when it names none, `everyone` or every person (`null`), since the room's lines carry no speaker.
A recall `with_room` says it of each line instead, as the table above has it (contract 0.239). The socket's answers are unchanged.

### Reading memories during conversation

For a spoken recall, the store reads the ranked rows within each scope in one
query, then looks up their global numbers in the final order after corrections.
Room speaker IDs come from one query on those global numbers. A search that
returns full records still reads their source and replacement links. No recall
result is cached by this optimization. To time the pair of requests against
synthetic history, run `cargo test -p pai-memory --lib time_room_recall -- --ignored --nocapture`
from `os/`. This measures the memory protocol including JSON, without the bus
or an embedding model.

When looking for corrections, memory reads the words of each candidate
once, before comparing it to earlier lines. This does not change which
later exchanges can qualify, how many are pulled or their order. The
parsed words last only through this lookup.

For the same pair over the local bus with the product model, set
`PAI_MEMORY_SEMANTIC_MODEL` to a directory containing `model.onnx` and
`tokenizer.json` matching the pins in `deploy/product/models.json`.
From `os/` run

```sh
cargo test --release --locked -p pai-memory --lib time_spoken_recall_over_bus -- --ignored --nocapture
```

The test seeds 9,000 room exchanges and 600 personal ones from twelve
repeated synthetic sentences. It uses a real local client and server in
one process, with the caller's service identity supplied by the test.
Each `BUS96` row gives the query group, repetition (0 is the first),
phase (0 for words, 1 for the fused reply), result count, round trip,
time in the store, model time and reply digest. All times are microseconds.
The model starts with the first request and its duration is reported on
the second. It can overlap the first lookup. Subtracting store time from
the round trip gives bus and service overhead, including JSON handling.
Startup and loading the history are outside the measurement.

### The owner's name

A person's name passes between programs only as a private service (the PM's
ruling on A42, #10709, 21 Dec; the 15 Dec rule for identity), and memory,
which already holds who people are, serves it: `memory/person`
(`pai_msgs::memory_person`, contract 0.24). Its one caller is
`pai-skills.service` as `pai`, for a made skill's read gate (is the owner's
face the one in view, #5288). The ask is exactly `{"who": "owner"}`; the
answer is `{"name": "…"}` or `{"name": null}`. Any other caller or ask is
refused. The name is never logged and never on a topic.

The name comes from `--owner-file`, an absolute path that the product unit
gives as `%d/owner`: memory's own copy of `/etc/pai/person/name`
(`LoadCredential=owner:/etc/pai/person/name`, with `SetCredential=owner:\n`
as its blank fallback, so a lamp with no name answers none and still starts
the unit). The file is read at each ask and taken as the voice takes it: one
line, trimmed, 1 to 64 characters, no control character, line separator or
direction mark; anything else is no name. Without `--owner-file`, or with no
file there, the answer is no name. systemd copies the credential at the
unit's start, so a rename or a forget-everything holds from memory's next
start; meanwhile the old name fails closed, as the eyes no longer name that
person.

`pai-skills` asks the first time a read's gate is judged (once for that
read; a task step that judges none asks nothing), with a fresh call id, and
waits up to 2 s. Memory down, slow, or with no name means no owner is known, and the read
stops at "no owner's face enrolled". `pai-skills` takes the answer only from
`pai-memory.service` as `pai-memory` (`new_private_from`). Until this moved,
`pai-skills` read the same file through its own credential
(`PAI_SKILLS_OWNER_FILE`), which is gone. The voice moves to this service
later, in its own pull request.

### The pages

What the lamp remembers is also kept as plain pages (the Dec 22 build's
piece 13, #11876 c7959683023): a page for each day, one for each person, one
for the place and one for the lamp itself. They are Markdown under `Pages/` in
memory's own directory (`days/YYYY-MM-DD.md`, `people/ID.md`, `place.md`,
`self.md`), 0700 directories and 0600 files, and memory is their only writer.
No store takes `Pages` for a person: a person's directory name is lowercase.
Memory's own folders are listed once (`MEMORY_FOLDERS` in `pai-msgs`): the updater
reads every other one as a person's when a lamp moves to new program names or back.
They start with `--bus-root`.

- **Written from the stream's notes.** Each `note` action comes through the
  private ask `memory/note` (contract 0.58), from `pai-act.service` as `pai`
  alone: `{id, cause, what, about?}` (`pai_msgs::memory_note`). Nothing else of
  a step comes here. It adds one line to today's page, `- HH:MM what` at the
  lamp's local time (`what`, then `args.text` after a colon if it has one). The
  line is one line of at most 280 characters, with breaks, controls and
  direction marks taken out. The answer is `{taken}`, or `{taken: false, why}`
  with `full` (the page at its size), `none` (no pages kept) or `failed`; an ask
  that isn't one line is a bad request. A day's page stops taking notes at
  256 KiB. **The same again stays one line:** a note in the words of the page's last
  line adds none, that line then says from when to when and how often, `- HH:MM to HH:MM, N times: what`
  (`- HH:MM, N times: what` within one minute). With something else in between it is a line of its own again. In an empty
  room the same was noted up to twelve times a minute, and the talk, which is told the newest 8 KB of the day, had lost
  the morning (#13038). Nothing is left out: what happened twice says so. No note is written before the lamp's clock is set (before 2025).
- **Legacy personal notes.** Memory still accepts a typed `args.about` target and keeps the page
  on disk. The thinking now writes events to today's page and reads only structured routines from
  the owner page. The old profile text stays out of both prompts.
- **Never the owner's name, but on the `learned` pages** (below). The owner name in
  `memory/person` goes to `pai-skills`. The learned page reply to `pai-learn` also
  carries the speaker's name as `who`, using the same id mapping as `memory/told`,
  or `null` when unknown. This works even for a first, empty list. So every other page line has the owner's name as "the person", wherever
  the whole name or one of its parts of two or more letters stands as a whole
  word. The name is read from `--owner-file` at each note, as `memory/person`
  reads it. Each is matched as typed, with its first letter capital, and in
  capitals when longer than two letters, so a name that is also a word ("An")
  takes neither "an" nor "AN".
- **Kept as long as the journal's days** (`--keep-days`): an older day's page
  is removed, once a day, at the first note of a new day.
- **`pai-learn`'s lists** (contract 0.100): one for each person memory has an id for,
  `learned/<id>.md`, from what they said themselves. The old room list in `learned.md` stays on
  disk and neither mind reads it. Each list is a heading, then one
  `- sentence` a line, at most 40 of at most 200 characters, each one line
  with the owner's own name kept, on these pages alone, since a wrong name is
  corrected here (the PM, 24 Dec). Written whole by `memory/remember`'s
  `learned` op from `pai-learn.service` alone, to a new file renamed over the
  old one, so a reader sees one list whole. A personal page begins with a private
  Markdown comment holding `through`, the last exchange id of the batch. It is
  removed from the text before the page is read. Only the learner receives it
  as a separate field in the same answer ([0.176](contract/0.176.md)). An empty
  list with progress keeps the comment alone. Forgetting the page removes both.
  Behind it the comment has a number for each entry: the newest exchange it can
  have anything of. One that stands word for word as before keeps its number.
  A new or changed one gets the highest of `through` and the numbers in the
  list before it, as it may be made of any of those. Memory alone reads them.
- **Moments kept for good** (contract 0.103), in `moments/`: a birthday or big
  news, as `pai-thought` hands it over while it still has the picture. Each is
  the picture and a page (when, what the lamp felt, what happened, the full
  description, the owner's name as "the person"). `--keep-days` never reaches
  them. At 512 MiB one more is refused, and none kept is dropped. The page
  `moments` tells them a line each, never a picture.
- **A person's routines** through the private ask `memory/routines` (contract
  0.62), from `pai-tasks.service` as `pai` alone, for the night's tidy: at most 8
  lines in one form, `- HH:MM DAYS: what` (`pai_msgs::routines`), written whole as
  the person's page's `## Routines` section, just under its title, so the notes
  after it are never part of it. A name is taken out as from a note, and an empty
  list removes the section. A routine is a fact the stream reads, never a rule.
  The tidy reads on the same ask, `{who, days}`: the person's page and their
  last 1 to 14 days' pages, each cut to its newest whole lines (8 KiB, 2.5 KiB a
  day), with memory's count of forgets, which the write hands back: a write after
  any forget since the read is refused (`forgotten`). The tidy itself is `pai-tasks`' night run ([tasks.md](tasks.md), "The
  night's tidy for routines").
- **Read for the opening** through `memory/page` (contract 0.40), by `pai-thought.service`
  and `pai-learn.service` (contract 0.100) as root, and by `pai-mind.service` as `pai`:
  `yesterday` (the newest day before today with a page), `today`, `place`,
  `self`, `learned` (the room's, or one person's with their id as `who`), `moments`, `asked`
  (contract 0.263: what the owner and the room asked of the lamp from then on, from the store), or
  `person` with memory's id for them. The answer is the page as
  written, or its newest whole lines within 8 KiB. No page is an empty text.
- **Forgotten with the store.** A forget of everything removes every page.
  A forget of one person removes their own page and learned list, and every day's page, the
  room's learned list and every moment, since those can't yet be told apart by person.
  Another person's list stays: it holds what that person said.
  A forget about one thing (0.105), on the bus or the socket, removes the
  page lines with its words, and a moment about it whole.
  Any other forget that removed something (by id, selective, `forget_last`,
  `exchanges_forget`, `forget_said`, the room's `forget_all`; #13092) takes,
  for each record the store erased, the page lines that carry it: a line on a
  day's page of the record's day or later, or a note on the record's
  person's page (a room's line: who was seen saying it, every person's when
  nobody was) dated that day or later (or with no date), that shares one of the record's
  distinctive words (`search::content_words`, without the observation
  writer's openers). Every other line stays, routines among them unless one
  carries it. A record with no distinctive word ("Stop.") can't be told by
  its words: its day's page goes, and its person's notes of that day, as
  #8031 rules for kept things. The pages are
  written only from `memory/note`, `memory/routines` and `pai-learn`, never
  rebuilt from the store, so nothing else is lost. Without the records (the
  legacy store) every day's and person's page goes.
  A record's words come from what the person said and the lamp's reply
  alike, so an unrelated line sharing a word of the reply goes too: too much,
  by choice, rather than too little. A forget tries every page: one that
  isn't text (half a letter a power cut left) can't be shown not to hold the
  line, so it goes, and any other error is told after the last page. When
  the list of what was erased can't be read, nobody can tell, and every day's
  and person's page goes. Known gap: a power cut between the store's forget
  and the pages' leaves the line on the page, as nothing remembers it was to
  go.
  From each person's learned list a forget takes the entries about it, and
  those whose number is not below the oldest exchange that went: what was
  learned before that was said stays. `pai-learn` then reads the talk that's
  left from its beginning over what stayed, as a forgotten line may have taken
  the place of an older one. A list without numbers (from before them), and
  every list where only a kept thing went and no exchange, goes whole.
- **Not yet:** the talk's lines (no program writes `mind/thread` yet), and
  the rest of the night's tidy, which would rewrite a day's page and fold what
  it learnt into the place and self pages through memory. Its routines part is
  in `pai-tasks`.

### The day's record

What the lamp did today and why (contract 0.124), a row at a time, on the
private ask `memory/record` from `pai-thought.service`, `pai-mind.service` and
`pai-act.service` alone (`crate::day_record`; the sender is
`pai_ipc::day_record`). `Record/day.<ms>.jsonl` under `--dir`, a line of JSON
a row, packed as it is written (gzip), one file for each hour and each start,
at most 24 hours and 256 MiB. A file still being written, or cut, has no end:
root reads it with `zcat`, which says so and shows every whole row. It never touches the store, and nothing
here reads it back.

- **Any forget takes all of it, before the store forgets,** whatever the store
  then finds. A file that can't go is tried again each minute, and no row is
  written until it has.
- **`withheld` on a row** says why it has no words. The reasons include
  `care`, `between_us` (a request made in confidence or a change to one),
  `sign_in` (an account or sign-in code), `forgot` (it began
  before the last forget, or was told from what didn't know of it yet: its
  `forgot_us`, [0.238](contract/0.238.md)) or `restart` (it began before this process did).
- **Written on a thread of its own,** so no other caller waits for the disk.
  With 64 rows waiting, the next is refused as `full`.

## The process

Its own process, so that the lamp talks on, without recalling earlier days,
when this one has stopped, hung or crashed. Others ask over a Unix stream
socket and never read its files.

    pai-memory --dir ABSOLUTE_DIR --socket ABSOLUTE_SOCKET_PATH [--keep-days N] [--utc-offset-minutes M | --zone system|NAME] [--memory-days] [--bus-root ABSOLUTE_DIR] [--owner-file ABSOLUTE_FILE]

`--dir` is made with mode 0700 if missing, `--socket` with mode 0600, and a
socket file nobody answers on is replaced. A relative path, an unknown option
or a `--dir` its group or everyone can enter exits with 2 and says why; an
answered socket or a `--dir` another `pai-memory` has open exits with 1. Once
the store is open a file `ready`, holding `ready` and a newline, is kept
beside the socket.

One connection is served at a time. A client has two seconds to send a whole
request line and two to take its answer, or it is dropped; a silent open
connection makes the next client wait, so close when you have your answer.
Each request is logged in one line (op, person, outcome, counts), never with a
word of what was said or kept. The process registers no signal handler:
SIGTERM ends it where it stands. A successful write is synced before its
request is answered, but the socket and `ready` stay until the next start
clears them or systemd removes the runtime directory.

### Shared application startup

The binary includes one private application body from `src/application.rs`.
Its entrypoint accepts a reporter factory; ordinary `pai-memory` supplies
`Reporter::start`. The factory is called only for an explicit `--bus-root`,
after the actual socket bind and before opening the store, with the same
bus root and Legacy/Days source as before. With reporting absent, or if
socket ownership fails, it is never called.

The shared body keeps log-relay installation before argument parsing,
private-directory validation, readiness, request serving, error handling
and bounded reporter shutdown in their original order. This internal seam
lets a later explicit fixture reuse startup without duplicating Memory's
application logic; this step adds no fixture executable or clock mode.

## Optional health reports

`--bus-root ABSOLUTE_DIR` enables one `pai_msgs/Diagnostic` on `diagnostics`
each second, named `memory`. Without this flag, even `PAI_BUS_ROOT` does
nothing: there is no reporting thread, counter initialization or bus I/O,
and the journal says so once at start, after the socket is taken and no
reporter was made: `pai-memory: health reports off: no --bus-root`.
Both store modes support the flag. Add `--expect memory` to Health's existing
command when enabling it; [health.md](health.md#memory-reports) explains what
the aggregate can show.

The report is `ok` when serving without an observed fault. It is `warn` after
a typed storage failure, a count-read failure, an answer over its budget, or
a server/store-open failure after taking the socket. Invalid requests, empty
results, a full kept list, an unconfigured model and clients disconnecting
are not storage failures. A storage warning persists until a successful
`append`, `append_linked` or `remember`; a read or a no-op deletion cannot
prove writing works. A count warning clears on a successful count read.
Messages contain fixed descriptions only, with no paths, people or memory
text. Internal Days corruption currently classified as `bad_request` is not
automatically promoted to a storage warning.

| Value | Meaning |
|---|---|
| `exchanges`, `kept` | Retained records across all people; observations, jobs and session snapshots are excluded. `unknown` means no trustworthy count is available |
| `counts_age_ms` | Age of the accepted count snapshot, or `unknown`. A busy legacy store can retain an older count |
| `answered` | Complete request lines whose handler returned, including refusals; excludes oversized lines rejected by the framing layer |
| `recent_answers`, `recent_seconds` | Answers completed in the current monotonic second and the previous 59 seconds; a fixed 60-bucket window |
| `slowest_answer_ms`, `slowest_note_ms`, `slowest_call_ms` | Largest completed handler duration in that window, with three decimal places; `none` if that class has no observation |
| `active_answer_ms` | Elapsed duration of a request still being handled, or `none` |
| `note_budget_ms`, `call_budget_ms` | 300 and 1500. Equality is allowed; greater than the budget warns |
| `timing` | The boundary described below, also carried in the report |

The note class is `kept` or `session_open`; other complete lines use the
1.5-second service budget. Voice's explicit calls use 1.5 seconds, but its
background append writer has a different deadline: this service rule does
not claim every caller waits 1.5 seconds. Timing starts after a complete
request line arrives, before classifying/parsing it, and ends when its
serialized answer exists. It includes store maintenance and durable writes.
It excludes connection queueing, request transfer, the health counter read,
logging and response delivery. It therefore does not prove Voice's total
deadline was met. An active handler over budget also warns, even if it never
finishes. Completed slow-answer warnings age out with their bucket.

One worker owns publisher construction, retries, publication and legacy
count scans. The socket owner writes fixed atomic state; it never locks or
waits for that worker. A legacy count is accepted only when no request
overlapped its scan. The scan streams one line at a time, at most 64 KiB;
larger lines make counts unknown and warn, without changing the store's
existing reader or files. This assumes the store's single owner; external
file edits are not fenced. Scanning a large store can delay reports and
compete for disk bandwidth, but never creates another worker or queues
requests for it.

Days enables a TEMP count table and TEMP triggers on its owning connection,
initialized once before readiness. They follow the same transactions,
rollbacks and deletions as the records; reading the two totals after an
answer takes constant work. No second database reader holds a lock against
the writer. No durable schema changes, second database or persistent health
records are created. Reopening without `--bus-root` creates none of these
counters.
Both counting methods assume the service is the only writer; editing its
files or database from another process bypasses that ownership contract.

Nothing is reported before the ready file is written. A store-open failure
after socket ownership gets one best-effort final warning. Invalid arguments,
private-directory validation and refusal of an already owned socket still
exit before reporting; this avoids a rejected second process speaking for
the real owner. A missing/unusable bus does not stop Memory. The worker
retries once per reporting cycle and logs delivery failure/recovery separately;
Health detects missing or stale reports. There is no catch-up queue.
Shutdown waits at most 100 ms for the worker. Filesystem calls cannot be
cancelled, so a held worker can outlive that wait until its call returns or
the process exits; it is never replaced. SIGTERM behavior is unchanged.
An already blocked publication can finish with its earlier snapshot; a final
warning is not guaranteed, and Health's missing/stale detection remains
necessary.

### Reporter scheduling in local fixtures

`Reporter::start_with_schedule` accepts an explicit `ReportSchedule` with a
pure, nondecreasing `Instant` source and an interruptible wait. It uses that
same source for the publisher's cadence, installed before the first presence
write. Ordinary `Reporter::start` keeps the host clock and `park_timeout`;
both paths keep the one-second period, original clock sample positions and
100 ms shutdown wait. State's request latency and count-age measurements
remain on their real clock. No process-wide clock or CLI mode is installed.

The schedule's wait must use the worker's thread park token so the existing
shutdown `unpark` wakes it, including a wake before parking. Observations must
remain local and nonblocking. `CycleComplete` follows the real count scan,
snapshot, optional publication and failure/recovery log decision; its
publication outcome records only whether that call returned success or
failure, or was not attempted. `WaitChecked` reports a positive remaining
wait after the deadline check. It does not prove that the thread has parked.
Neither observation acknowledges Event delivery, a flushed downstream log,
publisher cleanup or worker exit. A controller must account for those real
participants separately before advancing time or claiming evidence.

The newer-database set-aside fixture uses that explicit schedule too. It
still receives a real warning report naming the kept file, checks its
original bytes and completes a memory write; a controller acknowledgement
alone cannot satisfy it. The rule-acknowledgement fixture holds the real
store's committed answer until Voice's original 1.5-second call returns
unsuccessfully, then releases it immediately. Its release token also drops
before the fixture joins its worker during an assertion unwind. A ten-second
host watchdog fails a stuck fixture; it is not the release condition.
Joining a failed worker propagates its failure on the normal path and
avoids a second panic during an existing assertion unwind. Rule listing,
unlinked-journal rejection, forgetting and empty recall checks remain.

## Recall ahead of the turn (`memory/ahead`, Brain v3)

With `--bus-root`, memory recalls when a person's line opens, so the mind
reads what it knows of them at the end of the line with no search on the
answer's path (`docs/brain-v3.md`, the hippocampus; `src/ahead.rs`).

- **A line opens** in `world/state` (`signals.steps.lines`), a line id not seen before: the id
  the mind answers the same line under.
- **For whom:** only the person the line is placed on. `hearing/line`'s
  `who` is that person's slot, and the voice gives it only for the one seen
  saying the line (the contract). The slot must be the one person in view
  and known in `world/state` (`people_in_view` and `known_in_view` both 1,
  and `people[who].known`), and the eyes must know them at the lamp
  (`eyes/who` `{"known": true}`, asked as `pai-memory.service` within
  300 ms; their memory id, or the id of their name as the voice keys it).
  A line placed on nobody (someone speaking off camera), a room of more
  than one, no world view or no eyes' answer: nothing is recalled. A line
  placed only after it opened is recalled then; a later message of the line
  that takes its placement back, or moves it to another slot, drops what was
  kept (and recalls again for the new slot). Until the world tells
  of a line, nothing is recalled ahead. The name is read and never
  kept or said; the id stays in pai-memory.
- **Still them:** while a recall is kept, memory asks the eyes again every
  0.5 s, on its watcher's thread (never the store's loop), with the same
  world view check. Another person or nobody at that slot drops what was
  kept at once.
- **The recall** is the person's own `about_me` (their summary and newest
  kept, preference and profile lines), sent on memory's own socket, so the
  one loop that owns the store serves it in order with every other request.
- **Kept** in pai-memory until the next line opens or 60 s pass. Any forget
  drops it, and drops the person named too.
- **Said** on `memory/ahead` (kept, on change and each second; type
  `pai_msgs/MemoryAhead`): `{line, known, state: "recalling" | "ready" |
  "none", entries, took_ms, at_us}`. No words and no id: the recall is a
  person's words, and no topic carries those.
- **On a scene's clock** (`--clock-file FILE --boot-id ID`, the virtual
  lamp's `DIR/scene-clock` and `pai-sim-scene`): the lines and the world
  view it reads, its times above and what it says follow the scene, and so
  do the forgets it tells (`memory/forgot`, `memory/forgot_one`). Every
  service and the store's days stay on the lamp's own clock. A clock file that can't be read ends the start.
- **Taken** with `memory/recall` and `{"ahead": "<line>"}`, the caller's
  own line: the kept `about_me` answer with `"ahead": "<line>"` added, only
  while the eyes said within the last 1.5 s that it is still the same
  person. Otherwise the error `none` (nothing kept for that line, another
  line's id, `{"ahead": true}`, or not confirmed lately), `not_ready` (still
  recalling) or `bad_ahead`. A caller that names whose turn it is
  (`"person": "<id>"`, as the voice can) gets it only if it is that same
  person. The store is not asked. pai-voice and pai-mind may ask.

## What is remembered, told on the bus

With `--bus-root`, memory says what it holds for the mind to have before it
(contract [0.150](contract/0.150.md), `src/told.rs`), each as it changes:
`memory/today` (today's page, and what the room asked of the lamp),
`memory/week` (the pages of the seven days before) and
`memory/people/<person>` (one person's `about`, their newest week as the night
wrote it, and what they asked). Everything longer stays in memory, and
`memory/recall` finds it.

Every part of a `memory/page` reply for `told` carries the same `forgot`
mark, including the empty day and week when the clock is unset. Marks are
compared for equality. They do not give a time or an order.

- **`about`** holds their routines whole, then the notes, in 60 lines and 2 KiB.
  When that is too long, the oldest notes give way. Who they are is `pai-learn`'s
  list alone (contract [0.287](contract/0.287.md)), so nobody is told it twice,
  in two wordings.
- **`last`** (contract 0.245) is the newest of what they and the lamp said to each
  other, at most 6 lines: their own, and the room's they were seen saying. An
  appended line of theirs is told right after its answer, on their topic alone, so no turn
  waits on it. `left` (contract [0.527](contract/0.527.md)) is on one in which the lamp asked something and they left it
  there, as `pai-learn` says it: it isn't told as they come back. **`owner`** says whether they are the one the lamp lives with, and
  **`name`** is told of everybody the eyes have a name for, asked of them
  (`eyes/who`, `{"list":true}`) each time this is made again.
- **Made again from the pages and the store** after each ask that may have
  changed them, and said only when it differs from what was last said. A
  recall, a search and an appended line aren't such asks, on a socket or over
  the bus, so a turn never waits on this. At midnight another page is today's:
  the first ask of the new day tells it, after its answer, and without one the
  loop looks once a minute.
- **A forget** empties them before `memory/forgot` is said, and each says the
  newest forget's mark (`forgot`, as `memory/pages` has it), so a reader that
  missed the event still finds it. A person's topic
  from an earlier run is looked at too, and emptied when memory no longer knows
  them.
- **Asked for:** `memory/page` with `{page: "told", who?}` answers the same in
  one reply, read at the ask, to `pai-mind` alone (contract 0.239). `pai-thought` has of it only the one
  person it names, and neither the day nor the week (0.245).
- **A lamp whose clock isn't set** says no day.
- **A page that can't be read, or a bus that can't be written to:** the journal
  says "what is remembered could not all be told on the bus". It is still to
  tell, so it is tried again at the next look: after the next ask, or within a
  minute. At midnight too, or the talk would keep the old day's page.

## Forgets told on the bus (`memory/forgot`)

With `--bus-root`, each `forget_all` that was done is told on
`memory/forgot` (`pai_msgs::MemoryForgot`), so the lamp's other parts let
what they keep under that person go too (the first builder, 10:5x on #2467).
A `forget_person` that was done is told the same way, with the person's id
([Forgetting a person](#forgetting-a-person)). That covers a forget asked by
the app (pai-cloud's `faces.rs`) and one asked by voice
(`forget_everything`).
- **What it says:** the person's id only (`p-…`, `r-…` for their rules,
  `everyone` for the room's), or no person for a forget of every person.
  Never a name or anything kept: a forget of any other id memory takes (a
  slug a caller chose, such as a name) is told on `memory/forgot_one`: that
  something was forgotten, never whose (`MemoryForgot::check`, the
  reviewer's P3 1 on #2488).
- **When:** after the asker has its answer, and after what is told of the
  days and the people is without it, so a forget never waits for the
  bus, and whether or not the asker took the answer, since the forget was
  done either way.
- **Not told:** a refused forget, a forget of one thing, and every other
  request.
- **One thing** (`forget_about`, contract 0.105, and over the socket each other
  request that forgets: `forget_last`, `exchanges_forget`) is told on
  `memory/forgot_one` instead (`pai_msgs::MemoryForgotOne`, contract 0.108),
  with only the opaque revision after a [private handoff](contract/0.493.md)
  to the thinking, otherwise empty. This also applies if memory held none of
  it: what `pai-thought` saw that day may hold it, or a line `pai-mind` heard
  in the room, and memory can't tell. A
  moment whose picture is from before the last forget of any kind is refused
  (`forgotten`), as far back as this start of memory.
- **A changed page** is told on `memory/pages` (`pai_msgs::MemoryPages`,
  contract 0.115), on a change and each second: this start of memory (`run`)
  and how often each page was written since, a forget and the day's turn
  included. No word, and no name: `person` counts any person's page. A reader
  asks `memory/page` when a count moved, never on a clock.
  On a scene's clock it has the scene's time, as the forgets told have.
- **A program that was down during a forget** learns of it from `forgot` on
  the same topic: a mark that is another one after each forget of any kind
  (one thing by the app's socket too), kept in `pages/forgot`, so a restart
  keeps it. The program stores it beside what it keeps of a person, and lets
  that go when the mark differs. It says nothing of who or what.
- **A bus that can't be written to:** the journal says "a forget could not be
  told on the bus (memory/forgot)", and the publisher is made again at the
  next forget. Without `--bus-root`, nothing is told.
- With `PAI_CONVERSATION_SUMMARY=on`, the
  second route's conversation thread and running notes
  ([Talk notes](#talk-notes-and-the-running-summary)): a forget of a person,
  the room's or every person's drops them all and any note being made, as a
  voice-tool forget does, looked at every half second off any turn's path
  (`conversation_summary::memory_forgot`, the reviewer-lead's P2 on #4479).
- **Tests:** `tests/forgot.rs` (the real server with a bus: a person's
  forget, every person's, and four that aren't told, one of them an id
  memory doesn't make), and each protocol's
  `only_a_forget_all_that_was_done_says_whose`.

## Local forgets and account history

Voice no longer uploads exchanges or sends account deletion requests.
Old settings for either operation have no effect, even when both are set.
Forgetting on the lamp removes local data. It does not delete any copies
previously uploaded by an older build.

### Historical protocol (#7771)

The following describes the older account integration for interpreting
existing files and tests. The current voice worker starts neither service.

- **What memory says:** with `--memory-days`, the answer to `forget`,
  `forget_last`, `forget_all`, `forget_said` and `exchanges_forget` names the
  exchanges it removed, by scope, each by its turn id on the account:
  `"exchanges":{"p-…":["0a1b2c3d.p-…:4","0a1b2c3d.p-…:6"],
  "everyone":["0a1b2c3d.everyone:3"]}`. Ids only, never words. A known person's `forget_all`
  leaves their own out (the voice deletes that person's whole history), so
  it names only the room's lines it took with them; the room's own
  `forget_all` names its ids. Every removed id is told: at most 100 in the
  answer, which then says `"exchanges_more":true` and
  `"exchanges_token":"<16 hex>"`, and the rest paged by
  `{"op":"forgot_exchanges","token":…}` (900 a page, `"more"` while some
  remain). Each forget's rest is kept in RAM under its own token until paged
  out, so a forget between never replaces another's; at most 8 wait (the
  oldest is let go past it). A token not kept (no token, paged out, let go,
  or from before the memory restarted: tokens are each open store's own
  random base and a count) is refused `rest_gone`, never answered with another forget's
  ids. Nothing removed, no field. The legacy store names none.
- **The turn id** is `<epoch>.<scope>:<id>`, made only by
  `pai_msgs::history_turn_id`. The epoch is the store's own, 8 hex
  characters in its `settings` (`history_epoch`, in the 0600 database),
  minted when the store is made (or first opened by a build with epochs)
  and again by a forget everything of every person (`forget_all` with
  `"person":null`). A reset makes a new store, so a new epoch. Exchange ids
  start again at 1 in a new store; the epoch keeps a turn id given after a
  wipe from ever naming a turn deleted before it (the account keeps the ids
  it deleted). What a wipe removed is told under the old epoch.
  `{"op":"history_epoch"}` answers `{"ok":true,"epoch":…}`, for the turn's
  save to make the same id.
- **For the save** ([memory-days.md](memory-days.md)):
  `{"op":"history_issued"}` answers the epoch and each scope's last id given,
  `{"ok":true,"epoch":…,"issued":{"<scope>":<id>}}`, never a word;
  `{"op":"exchanges_after","person":…,"after":N,"limit":L}` answers that
  scope's exchanges after id N, oldest first (at most L, 20 by default and
  100 at most, about 48 KiB of text), as `{"ok":true,"exchanges":[{"id",
  "at_unix_ms","heard","said"}],"more":bool}`, for a restart to send what was
  handed to the sender and never taken.
- **What the voice queues** (the second route's worker, `history_forget`):
  for a known person's forget everything, `{"all":true,"person":<their p-
  id>}`; for every other forget, `{"ids":[…]}` of the turn ids named, as
  memory told them (one not of that form, or of another scope, is let
  go). The person key is memory's own scope id: a known
  person's `p-` id, `""` for the room's. A forget never deletes more of the
  account's history than the lamp forgot: a whole-history delete is a known
  person's forget everything only, and never sent without a person, but
  the lamp's whole history (below). Only memory's forgets and their pages
  are read (the list shared in `pai_msgs::MEMORY_FORGETS_TELLING_EXCHANGES`).
  A page that can't be read or is refused (`rest_gone`) is read again from
  what the memory kept (below).
- **The lamp's whole history** (the first builder's privacy read on #8125,
  item 2): a forget of every person's memory, or a memory found wiped at a
  start (a reset: the store's epoch differs from the one kept on the queue
  at the last start, `history_forget::epoch_seen`; a forget of everyone
  keeps the new epoch with it, so it is not taken for a second wipe), queues
  one delete of the lamp's whole history, every person's and the room's,
  sent before anything else (`Call::Lamp`, body
  `{"all":true,"every_person":true}` on the same delete call,
  `WHOLE_LAMP_BODY`; Backend3's server, 18:26 on #8125: it removes this
  lamp's turns and actions for every person, nothing of the owner's other
  lamps, works with the account's history switch off, and refuses a later
  save stamped at or before it). Until it is done, the save sends nothing.
- **A forget is never let go, and holds the save** (item 1): while a forget
  is in the worker's hands, owed a read again (a hand-off that failed, a
  start whose read failed, read again every 5 s, `RECOVER_AGAIN`), or its
  delete waits on the queue (that person's ids or whole history, or the
  lamp's), the save sends no turn it could reach
  (`history_forget::holds`, looked at again every 1 s,
  `history_send::GATE_AGAIN`). A turn already on the wire when a forget
  covering it came (by id, a forget everything, or one naming no ids) is
  let land, and once its POST answers, its id is queued for delete
  (`history_forget::delete_posted`, the Reviewer-lead's must-fix on #8091).
- **Nothing is sent while the privacy switch is closed** (item 3): the
  save and the delete each send only while the voice's own
  `voice/privacy` lease is valid and permits (`history_privacy`, open for
  50 ms after each lease, renewed every 10 ms); closed, stale or unread,
  both queues wait, looked at again every 1 s
  (`net::history::PRIVACY_AGAIN`, `GATE_AGAIN`). A turn said just before
  the switch closed goes only after it opens.
- **Never on the reply's way:** "forgotten" follows the lamp's own delete, as
  before. On the voice's way the answer's ids are only held from the save
  (`history_send::deleting`, in memory) and the answer handed to one worker
  thread (`history_forget::Worker::hand`, at most 256 waiting, never
  blocking; past it, journalled and read again below; a worker that has stopped is
  journalled as stopped and started again once). The worker, in the order
  the forgets were answered, writes the queue (fsync) and reads the rest's
  pages by its token, each page's ids held from the save too, so neither
  the SD card nor a page read is paid before the reply or its deadline. On
  a clean stop (`pai-voice`'s `main`, after its run) the worker is given
  at most 2 s (`DRAIN_WITHIN`) to write what it holds, pages cut short;
  what it still holds is journalled as a count, and both are read again at
  the next start (below).
- **Nothing lost to a restart or a crash** (the first builder's switch-on
  condition on #8086): with the switch on, each of the five forgets is sent
  to the memory with `"history_unsent":true` (`history_forget::asking`), and
  the memory keeps what it removed in its `history_unsent` table, in the
  forget's own transaction (no commit of its own, so no sync more before the
  reply): each turn id, or one row for a known person's whole history, never
  a word, never let go but by the voice's done. The answer says the rows' range (`"unsent":[from,to]`). Once the
  worker has every id of that forget on its queue file (its told ids and
  every page of its rest), it says them done
  (`{"op":"history_unsent_done","from","to"}`) and the memory lets them go.
  What it never said done (a forget in the hand-off at a crash or a stop, one
  not handed, a page not read, a rest let go or lost to the memory's
  restart) is read again: at the second route's start
  (`history_forget::recover_at_start`, the worker's first job, before any
  forget handed after), and after the next job when one was not handed or
  could not all be queued. It is read oldest first,
  `{"op":"history_unsent","after":N}`, at most 900 rows a page and 64 pages
  at once; each page's ids are held from the save, written to the queue,
  and only then said done up to the page's last row. A page not written is
  never said done. Read twice is harmless: the queue is a set and the server
  takes a turn already gone as done. Without the field nothing is kept, as
  before. The queue is a file
  in the voice's state folder
  (`/var/lib/pai/voice/history-forget.json`, 0600, synced with its
  folder), kept across a restart, its memory epoch kept beside it
  (`history-forget.epoch`) so a queue file found corrupt (journalled,
  started again empty) still sees a wipe; every read again owed (a
  hand-off missed, not only a start) checks the epoch too, at most 20,000 ids (past it, the known person with the most
  waiting is coalesced into their whole history, never the room's, whose
  turns past it are kept, never let go; each journalled as a count). It is
  sent in the
  background with the lamp's key in `x-api-key`, 100 ids a call, and only
  to the lamp's own cloud API (`https://campaign-api.autonomous.ai`); with
  any other base, nothing is sent and the forgets wait on the lamp.
- **Done or kept:** a 2xx answer is done (`deleted` and `missing`, `missing`
  meaning already gone; `deleted_count`; `{"enabled":false}`, the account
  keeps no history). A 400 is let go. No answer, 5xx and any other status
  keep the call, tried again after 5 s, doubling to 15 minutes. The journal
  says counts only.
- **Not covered yet:** the app's removal of a person (`forget_person`, asked
  by pai-cloud) and a forget on the Live route.
- **Tests:** `history_forget`'s (among them
  `two_forgets_in_a_row_each_send_their_own_rest`,
  `a_stale_rest_is_never_sent_for_another_forget`,
  `the_forget_turn_does_no_disk_or_page_on_the_voice_path`,
  `a_stopped_worker_is_started_again`,
  `a_clean_stop_drains_what_the_worker_holds`,
  `a_forget_lost_to_a_restart_is_queued_at_the_next_start`,
  `a_forget_said_done_is_never_queued_again`,
  `recovery_keeps_order_and_says_done_only_what_it_wrote`) and
  `second_provider::net::history`'s (a fake server, among them
  `a_forget_lost_to_a_restart_reaches_the_server_after_start`,
  `a_forget_while_the_server_is_down_reaches_it_after_a_restart`,
  `nothing_is_sent_while_the_switch_is_closed_and_the_lamps_history_goes_first`),
  `history_forget`'s `a_reset_deletes_the_lamps_whole_history`,
  `a_waiting_forget_holds_the_turns_it_could_reach` and
  `turns_posted_before_a_forget_came_are_queued_for_delete`, `history_send`'s
  `a_turn_said_just_before_the_switch_closes_is_sent_only_after_it_opens`,
  `a_turn_waits_while_its_scopes_forget_has_not_reached_the_account` and
  `a_post_in_flight_when_a_forget_naming_no_ids_came_is_deleted_after`,
  `history_unsent`'s (a real store, reopened), and `days_protocol`'s
  `a_forget_names_the_exchanges_it_removed_by_scope_and_id` and
  `each_forgets_rest_is_kept_under_its_own_token`.

## Forgetting a person

The app's removal of a person (pai-cloud's `face.remove` with `entirely`,
[cloud.md](cloud.md)) forgets them entirely, not only their face. Memory
gives the app one narrow call for it and no read access.
The same removal can be run by hand on the lamp, as root, with no app:
`pai-cloud face-remove NAME` asks the main socket for each id
([cloud.md](cloud.md), "The faces it knows"). A user who can't open that
socket is refused before the eyes forget anything.

- **The request:** `{"op":"forget_person","person":ID}`. With
  `--memory-days`, `Days::forget_person` erases the person's entries and
  every rule in their `r-` scope in **one SQLite transaction**, the same
  erase as `forget_all` of each: entries, their search rows, links,
  follow-ups, jobs, session notes (emptied and invalidated), and the
  skipped count; a set-aside newer database goes too (#2067). In the same
  transaction their id comes off every room line they were seen saying
  (`speakers`), so no one later remembered by
  the same name takes those lines over; the lines stay, as they did before
  that table (reviewer-three's P2 on #3213). The person's
  row keeps its id high-water mark, so a stale reference never names a new
  entry. The legacy store removes the person's directory, then the `r-`
  one's; asking again finishes a removal a failure stopped half way. Such
  a half-done removal answers a disk error, so `memory/forgot` isn't told
  until the retry that finishes it; the app's retry still reaches memory
  with the face already gone (pai-cloud asks by the name's id).
- **Asked at the lamp** ("forget everything about me", contract
  [0.297](contract/0.297.md)): `pai-mind` sends `"said":true` beside it, and
  the room's lines they were seen saying go first (`Days::forget_said`), with
  what the night made of them. `removed` counts both. A failure between the
  two leaves their own entries; asking again finishes.
- **The narrow socket:** `--forget-socket ABSOLUTE_SOCKET_PATH
  --forget-group NAME` (both or neither; off unless set) opens a second
  socket beside the main one, mode 0660 and owned by group `NAME`, looked up
  in `/etc/group` at the start. One that can't be made (an unknown group,
  or a group memory's own user can't give the socket, EPERM) is logged as
  `the forget socket is not open` and left out: memory still serves its
  own socket, and an app removal answers that memory was kept. So memory's
  user must be in that group too, as pai-cloud's. The product unit opens
  it at `/run/pai-memory/forget.sock` for `pai`, pai-cloud's group,
  which memory's user is in (A8, #6852). The main socket stays
  0600. A line on it must be exactly
  `{"op":"forget_person","person":ID}`, those two keys and an id of the
  shape above, or `{"op":"forget_app_facts","source":"app:<name>"}`, those
  two keys and an installed app's source (pai-control's remove of an app,
  #7415 C166, [memory-days.md](memory-days.md), which now asks it on the
  bus's `memory/forget` instead, with the same checks; another source is
  `bad_source`); it is re-encoded before the store sees it
  (`protocol::narrow`). Anything else (`recall`, `search`, `kept`, `status`,
  `forget_all`, an extra key, non-JSON) is
  `{"ok":false,"error":"not_allowed",...}`, and a bad id `bad_person`,
  without the store being asked anything. Both sockets are served by the
  one loop, a request at a time.
- With `--bus-root`, each request on the narrow socket that produces an
  answer also produces a numeric `memory/forget_calls` event. Timing starts
  when the server has a whole line or an overlong request and ends after
  the reply write attempt. Idle waits and incomplete requests dropped
  without an answer are excluded. A failed write takes precedence over
  the operation result and cannot tell you whether data changed.
  The shared `pai_ipc::service_call` worker publishes in order from a
  bounded queue of 64. A full queue, shutdown or bus failure can lose
  events. When the worker drains again it logs the number of queue drops.
  Never infer a successful deletion or a complete count from this
  best-effort feed. See [the message fields](msgs.md).
- **Told:** a `forget_person` that was done is told on `memory/forgot` with
  the person's `p-` id, as a `forget_all` of that id is
  ([below](#forgets-told-on-the-bus-memoryforgot)). Its rules scope went in
  the same request and is not told apart. A refused one is not told.
- **Not done here:** the household's `room_sounds` consent is not removed,
  and `memory/rules` is not published again.
- **Tests:** `tests/forget_person.rs` (a real Days server and the legacy
  store: nothing left for the person or their rules scope, another person's
  and the room's unchanged; the narrow socket's refusals, modes and bus
  telling), and the protocols' `forget_person` unit tests.

### The owner's face and typed name (#7501)

On a lamp set up before onboarding kept an `owner` (29 Oct), or whose
owner's face was saved outside "who you are", the owner is the typed name
alone (`person::by_default_owner`, `person::owner_ids`). When the owner's
face is kept under another name (the face name), its memory id is not one
of the owner's, so the lamp treats one person as two: the name is held back
("a known face that isn't theirs"), services read nothing in full outside
the private room, and the owner's own "forget everything" under the face
name leaves the typed name, place, voice print, tasks and every service
record and contact under the typed name's id
(`remember::owner_forgets_rows_of`). Seen on lamp-06c1 (build 13706).

The voice says once a run, when the eyes first answer
their names, `pai-voice: owner: typed name only, no face linked (N known
faces)` when a typed name has no owner kept and no
known face is kept under it (`owner_link::startup_line`), with no name, so
the lamps in this state can be counted. Tests: `owner_link::tests`,
`person::tests::the_owners_face_under_another_name_is_theirs_only_once_linked`,
`remember::tests::the_owners_face_forgets_the_typed_names_rows_only_once_linked`,
`onboarding::tests::the_owners_face_linked_is_kept_once_and_never_over_an_owner`.
Not shown on a lamp yet: the row on lamp-06c1 (link, then a forget
everything that leaves nothing of either name).

## On the disk

This layout is the default. Enabling `--memory-days` imports it into one
private SQLite database, then removes the imported files before serving.
The conversion is one way: later starts on that directory require the flag.
Read the [migration and durability contract](memory-days.md#storage-and-migration)
before using an existing store.

    <dir>/<person>/journal-YYYY-MM-DD.jsonl   {"id":1,"at_unix_ms":1791892800000,"heard":"...","said":"..."}
    <dir>/<person>/kept.jsonl                 {"id":2,"at_unix_ms":1791892800000,"text":"..."}

With `PAI_MEMORY_TIERS` set (off unless set; the product sets `shadow`), `<dir>/memory-tiers.d/` holds
the tiered store beside Days ([below](#the-tiered-store-beside-days-pai_memory_tiers)).
Its dot keeps it from ever being read as a person's directory. A
`--memory-days` start with the switch off removes one left there.

Directories are 0700, files 0600. A person id is `[a-z0-9_-]{1,32}`; anything
else is refused before it is near a path. The day is the local day of
`at_unix_ms`, `--utc-offset-minutes` east of UTC (default 0; 420 for UTC+7),
the same all year. `--zone system` (or `--zone America/New_York`) takes the
zone's offset at each moment instead, so a day under summer time turns at
local midnight too (#820). `system` follows `/etc/localtime`, which setup
points at the home's zone, and takes up a new zone at the next request, with
no restart; a change that cannot be read keeps the last zone. The two flags
together, or an unknown zone, end the start; never a silent UTC. The start line
says `zone=` in place of `utc_offset_minutes=`.
Ids rise for each person across both files, and after a restart go on from the
highest on the disk. A line is added with one `write` and `sync_data`; a
removal writes the file anew beside the old one and renames it into place. A
line that does not read as an entry, such as one a power cut stopped in, is
skipped and counted (`skipped_lines`), and the rest of the file is used.

## Requests

One JSON object on a line, answered by one on a line: `"ok":true` and the
result, or `"ok":false`, an `"error"` (`bad_json`, `bad_request`, `unknown_op`,
`too_long`, `bad_person`, `bad_day`, `bad_time`, `empty`, `storage`) and a
`"message"`. A refusal never ends the connection. Each takes an optional
`"person"`, `everyone` if left out.

    {"op":"append","at_unix_ms":1791892800000,"heard":"How do I take my coffee?","said":"Black."}
    {"op":"remember","person":"mai","at_unix_ms":1791892800000,"text":"takes her coffee black"}
    {"op":"kept","max_bytes":2000}
    {"op":"recall","query":"coffee","day":null,"limit":8,"max_bytes":4096}
    {"op":"forget_last","kind":"kept"}
    {"op":"forget_all","person":null}
    {"op":"forget_person","person":"p-0123456789abcdef"}
    {"op":"status"}

- `append`, `remember`: `{"ok":true,"id":3}`. `heard` or `said` may be left out.
- `kept`: `entries` of `{id, at_unix_ms, text}`, the newest that fit in
  `max_bytes` of text, oldest first; the Days store adds `on`
  (`YYYY-MM-DD`) to a kept thing with an event day, as search does, so the
  voice tells that day apart from when it was said (#3987). With `"observations":true` (the Days
  store's, #3113) the person's current observations are listed too, by the
  same ids, for a forget by name; the legacy store ignores it.
- `recall`: `entries` of `{"kind":"exchange", id, at_unix_ms, heard, said}` or
  `{"kind":"kept", id, at_unix_ms, text}`, oldest first. With `day`
  (`YYYY-MM-DD`): that local day's exchanges. With `query`: what in the kept
  list and the journal has any of its words as a whole word, whatever the
  case; more of the words rank first, then the newer. With both: that day's
  exchanges that match. With neither: the newest exchanges. The Days store
  adds `on` (`YYYY-MM-DD`) to a kept entry with an event day, as `kept`
  does (#3987); the voice tells it as `event_on` beside today.
- `forget_last` removes the entry with the person's highest id, of either kind:
  `{"ok":true,"removed":{"kind":"kept","id":2,"at_unix_ms":1791892800000}}` or
  `"removed":null`. Which entry, never its text. With `"kind"` (`kept` or
  `exchange`) it is the highest of that kind, whatever came after it:
  "forget what I asked you to remember" means the last kept thing. Any
  other `kind` is `bad_request`.

  **"Forget that" right after a follow-up** (the first builder, 03:29;
  with `PAI_MEMORY_THREADS`, no switch of its own). When the lamp has
  just asked a person about a follow-up (`follow_up_asked`), a bare
  forget (no `about`, no `source_id`) from that same person in either of
  their next two lines, and within 60 s of the ask (`HELD_FORGET_FOR`),
  sends `{"op":"forget","id":<the follow-up's id>}`
  instead of `forget_last`, whether the follow-up was kept by `remember`
  or by the end-of-talk pass as an observation, so it goes with its
  follow-up, offer and event rows. The lamp's ask and the person's reply,
  journalled before the forget, cite the follow-up the session was shown,
  so the store's targeted walk takes those that carry the named fact's
  words; a turn only shown it stays ([memory-days.md](memory-days.md),
  the targeted forget). The evidence exchange goes, and the end-of-talk
  pass is given none of what went. Reading the slot waits for the voice's context rather
  than failing on a busy one. The voice logs the id only, never the
  words. Before the `forget`, #3113's older-memory probe (the
  `kept` listing with `observations`) is sent: an older pai-memory, which
  could take another kept thing citing the same exchange, refuses it, and
  the voice then sends no forget and answers as a refused named forget
  does ("I couldn't forget that just now"), keeping the slot (Second's
  second P2 on #3130). It is let go only once the store confirms a forget of theirs:
  one the store refuses, or whose answer is lost, leaves it and gives
  back its line of their two, so their next retry within the 60 s
  forgets the same id again and never falls to `forget_last` of another kept thing (Second's
  P2 on #3130). Another person's or the room's forget is their own
  `forget_last` and leaves it. A third line, 60 s past the ask, a
  `remember` of theirs after the ask (the newer kept thing is then
  "that"), a session closing, a session opening for another person or
  nobody known, or a confirmed forget of theirs leave `forget_last` as
  before. A session opening for the same person within the bound keeps
  it: an attempted forget makes the second route ask its note again, and
  that refresh opens the next session before their retry, which must
  still forget the same id (Second on #3130). `forgotten: true` is told only when the
  store removed something. The one picker decides it:
  `remember::bare_forget_target` fills `Recent::asked`, and `pick_forget`
  returns `ForgetPick::Asked(id)` for a bare forget only; a forget that
  names a thing still picks what it names. Tests:
  `voice::forget_that_right_after_a_follow_up_forgets_the_entry_it_was_about`,
  `voice::forget_that_with_no_follow_up_asked_still_forgets_the_newest_kept_line`,
  `voice::forget_that_after_a_follow_up_leaves_nothing_of_its_conversation`,
  `voice::a_follow_up_forget_preserves_an_unrelated_keep_with_shared_evidence`,
  `voice::a_refused_follow_up_forget_survives_the_next_turn_note_refresh`,
  and `remember::tests` `a_bare_forget_in_their_next_two_lines_forgets_the_follow_up_asked`,
  `a_refused_forget_of_the_follow_up_is_retried_by_id_never_forget_last`,
  `a_refused_forget_leaves_the_slot_and_another_s_forget_is_forget_last`,
  `a_bare_forget_past_a_minute_of_the_ask_is_forget_last`,
  `another_speaker_s_bare_forget_never_takes_the_follow_up_asked`,
  `a_remember_after_the_ask_makes_the_bare_forget_forget_last`,
  `a_session_change_lets_the_follow_up_asked_go`,
  `with_threads_off_a_bare_forget_is_forget_last` and
  `pick_forget_takes_the_follow_up_asked_only_for_a_bare_forget`.
- `forget_all` empties one person's directory, unreadable lines included:
  `{"ok":true,"removed":14}`. With `"person":null`, everyone's; every other
  request but `status` refuses `null`.
- `forget_person` empties one person the eyes know and their rules scope
  (`r-` for `p-`) together: `{"ok":true,"removed":14,"rules":2}`, counts
  only. It takes only an id of `pai_msgs::known::is_person_id`'s shape
  (`p-` and 16 hex digits, maybe `-N`); the room, an `r-` scope, `null` or
  any other id is `bad_person` ([Forgetting a person](#forgetting-a-person)).
- `status`: `people`, each `{person, exchanges, kept, bytes, oldest_day,
  newest_day, skipped_lines}`, everyone's unless one is named.

### Additional requests with `--memory-days`

Voice's `recall` description asks the model to call it before saying it
does not remember a person's own preference, such as their favourite
drink, unless the answer is already in the conversation
(`remember::RECALL_OWN_PREFERENCE`; lamp-06c1, 26 Oct: P09 answered "I don't
know" with no call, P40 called it and said black coffee). Words for the
model, not a guarantee; memory still searches only the asker's scope.

Since #4339's third long run on lamp-06c1 (30 Oct: 3 recalls in 96 turns,
four "I don't have anything" answers about the person's own life while the
fact was kept, observed or in a talk note), the same words cover their own
life too: plans, people, work and what they talked about. Recall is "not
for what you still see of this talk"
(`remember::RECALL_NOT_FOR`); it said "not for this conversation" before,
which kept the model from asking for a long talk's earlier part, now in a
talk note. While work can be handed over (a tasks part declared), recall's
description also says what became of earlier work is its own: call it for
each piece asked about, even when this talk already told of others, unless
a line it was given (a told episode of theirs) states it, and never guess an
outcome (`remember::RECALL_TASKS_TOLD`, #10672). In #10703's ROW on Alex on 19 Dec,
answers that did not call recall, mostly mid-talk after other tasks were
told, told outcomes they had not read. It is added only within the route's description bound, so
Live's 1,024 never drops recall for it; the product's second route has
16,384. `check_agent_task`'s list and its "none" answers leave earlier
work to recall too
([tasks.md](tasks.md)). The spoken turn says it as well, after the memory's calls
(`worker::RECALL_BEFORE_NOT_KNOWING`): before saying it doesn't know or
remember something about their own life, call recall first, say "I don't
remember" only if it finds nothing, and use what it finds only to answer
what they asked (never recited unasked). Before telling how something from
an earlier conversation turned out, such as work handed over, it calls
recall too unless a line it was given states it, and never guesses it
(#10672: in the OpenClaw agent-task ROW on Jade on 24 Dec, 7 of 11 misses
told a past task's outcome with no call, while memory held the right one;
the rule asked for recall only before a don't-know; #10672 comment 8005727667, memory-builder `kit-agenttasks-pai/out-at2-261224-002304-361f`). Not
measured on a lamp yet. A joke, a fact, the time or small
talk asks nothing first, so an ordinary turn has no recall round before its
first audio. Talk notes stay recall-only: none is shown at a session's
start. `probe-tools ... --recall` measures the rule against the words
before it on the real model ([second-voice.md](second-voice.md)).

A known person's recall whose words ask only about themself ("myself",
"what I told you about me", "về tôi", "bản thân"; every word in
`remember::ABOUT_THEMSELF`, one of them "me", "myself", "mine", "mình",
"tôi", "bản" or "thân", and no day or span) is also told their kept things,
first: voice asks their `kept` list (`NOTE_BYTES`) after the search and puts
at most six that the search did not give before its entries, marked theirs
(`remember::about_themself`, `kept_as_found`). Without it, "what have I told
you about myself this week?" matched only their small talk and was answered
"nothing much about yourself" though they had six kept things (lamp-06c1, 28
Oct night, R2). Any other word asks as before.

A known person's recall that found lines and none of theirs (no item
`theirs`, no service record) says so in its answer's `own`
(`remember::OWN_NONE`, #11510, both the Days and the legacy memory): nothing
in their own memory matches, the found lines are the room's (said near the
lamp, not known to be theirs), and if they asked what they said or did, say
plainly you don't remember, never that they didn't say it, and never retell
these as theirs. The room's lines stay, labelled as the room's as before (a
room line can still answer a question that is not about them), within the
same one tool answer: the marker is decided on what is left as the answer is
cut to fit (`fit_found`), so a line of theirs cut off the end (a talk note,
told after the room's lines) never leaves the room's told without it, and it
is left out of a lone item it would push over the bound. It is words for the model, not a rule on the question's
words. Before, on lamp-52e6 (PROD 21434, 18 Dec 09:11), the owner asked what
they had asked the agent the day before; their own search found 0 and the
room's 10, and the model spoke a ~15 s answer from the room's lines.

An asker nobody could place (no known face or name) is told nothing kept by
`recall` when their line has a word about themself
(`remember::names_the_asker`: "my", "mine", "myself", "me", or "I", "I'm",
"I'd", "I've", "I'll", and "im"/"ive" as speech to text writes them (not "im
lặng", "quiet"), as the asker but not in "can/could/may I ask"; "của tôi",
"tôi", "mình", "em", "tớ" or "tao" as I; not "ta" or "con", common words in
other senses), whatever else it says. "I'll", "im", "ive", "tớ" and "tao"
count only with `PAI_MEMORY_HITS_TOLD` on
(#9624, carried by #9623); off, the rule is as before. The turn's hits use
the same word rule (#9624). A line with no such word
is told nothing kept either, unless it asks about the room or someone else
(`remember::asks_about_room_or_other`): a word of the room's ("room",
"office", "here", "we", "our", "us", "team", "meeting", "wifi"/"wi-fi";
"phòng", "ở đây", "chúng ta", "nhóm"), a pronoun for someone else ("he",
"she", "they", "his", "her", "their", "him", "them"; "anh ấy", "chị ấy",
"cô ấy", "ông ấy", "bà ấy", "họ"), or a name (a capitalised word after a
sentence's first word, other than "I", "Lamp" or "Hey"). The line is the one
voice held for the spoken request; a spoken request whose line is not
known (the thread busy, or nothing held) counts as about themself (it fails
closed). A call with no request is no voice asking (a typed text from the
app, whose memory is the room's by design, or a direct caller), and this
does not apply to it. Such a recall does not ask the memory.
Its answer's note (`remember::UNPLACED_SELF_NOTE`, 215 bytes, only in that
answer) says to tell them it can't tell who is asking and to ask their name
or a look at their face, never anything said in the room or anyone else's
as theirs. With `PAI_MEMORY_UNPLACED_NO_ASK` (#9695) the note is
`remember::unplaced_no_ask::NOTE` (259 bytes): the same rule, but the model
says in a few words that it doesn't have that to tell them and asks nothing,
neither their name nor to see their face. The journal says so in a line with
no word of the ask. A room
ask from them ("what's the meeting room called?") is answered from the
room's memory as before. A turn's hits never tell them a verbatim journal
line, whatever they ask (#9623, with
`PAI_MEMORY_HITS_TOLD`); their kept things are as here. The session note with nobody known adds
`remember::UNPLACED_ROOM_RULE` (99 bytes) after the room's rule: never tell
these as the asker's own, and if they ask about themself, say you can't
tell who is asking. Before, on lamp-4ace's 8327 round, an unplaced "how do
I take my coffee?" was told "someone here said you take it green tea",
another scene's room note (#4196). This is words for the model in the note,
and a hard stop in `recall`.

**The sole enrolled owner** (`PAI_MEMORY_UNPLACED_SOLE_OWNER=on`, off by
default and in the product unit; Leo's ruling of 9 Nov, "loosen checks that
protect little: one private room, one owner", restated by the Lead on 7 Dec):
when the eyes know exactly one person and that person is the owner
(`remember::sole_owner`: the eyes' own list, `known_faces::names_kept`, and
`known_faces::owner_snapshot`, read again for each request), a spoken line
nobody placed is the owner's private room, so its `recall` and `remember` run
in the owner's scope, ahead of the hard stop above and of
`PAI_MEMORY_PERSONAL_NEEDS_FACE`'s refusal. The turn's memory hits and a
don't-know's recall read the owner's kept things, and the session note with
nobody known tells the model to call recall for a themself-ask
(`remember::SOLE_OWNER_ROOM_RULE`) in place of `UNPLACED_ROOM_RULE`. It never
applies to a guest line (#8903), a line a face was seen saying (an unplaced
face is an unknown one), a call with no request (typed app text), two or more
enrolled, the eyes' names not read yet or no owner known: those keep the
stop above. Forgets and the room's exchanges stay the room's. The text sent
to the model is read with the switch: with it on, an unplaced asker's session
note keeps the room's kept things (`PAI_MEMORY_HITS_TOLD`'s strip is for a
room where the asker could be someone else). The switch reaches the second
worker through its environment list (`process.rs`).

The lamp is personal to its owner; the person is who the face says (rulings 9 Nov, 5 Dec, 9 Dec); a leak means one recognised person getting another's private lines.

Decided behaviour, not a gap (Leo, 9 Nov and 7 Dec; the privacy concern
dropped, leaks report-only): with the owner away or the camera off, a visitor
the eyes cannot place is taken as the owner. Their `remember` is kept in the
owner's scope, and the owner's kept things can be told to them. The rule
needs no face placed and exactly one enrolled face in the eyes' list, the
owner's. A person exists only by an enrolled face: a guest's kept things are
the room's rows marked as a guest's (#8639), not a person, so they do not
count. A seen unknown face or a guest line still stops it.

**Who said a heard line.** The voice gives a heard line no memory scope and
files nothing of it. `pai-mind` writes the talk down with who said it
([mind.md](mind.md)).

**A track never brings back a name the eyes removed** (#9112, carried over
from #9134). A box keeping its id is no proof it is still the same person:
the next sitter can take the chair without the eyes seeing a gap. Once the
eyes drop the name, the track alone cannot reopen that person's thread or
grant access to their memory. A fresh match can name a person on the same
track.

**The room's lines of the same conversation** (`PAI_CONVERSATION_ROOM_LINES_TOLD=on`,
#4339): a line still split off to the room's thread was unknown to the
person's next turn (lamp-3e83, 30 Oct: a web search answered in the room's
thread, then "I've lost the thread" to their own question about it). With
this switch, a known person's turn is given the room's exchanges of the
same conversation among its own, each person's line marked
`(said in the room)` (`worker::SAID_IN_THE_ROOM`;
`Thread::recent_with_room_lines`). The same conversation: back from now over
their exchanges and the room's only, each within 45 s of the next
(`GOING_ON_FOR`), another person's exchange, or a room's line kept for
another person by the one-face rule, ending it; every room's line of
it is told, those before their own first exchange in it too (#11506, the
memory owner's decision on 18 Dec: on lamp-52e6 the owner's face was placed
on the seventh line of a talk, the history fell from 18 messages to 9, and
"what was the first question?" lost the six room exchanges before it). A
room's line of an earlier conversation, or one before another person's
exchange, stays out. Within the chat's window
(`HISTORY_EXCHANGES`, 12, and `HISTORY_WITHIN`, 600 s), in RAM only: this
is the turn's history, and nothing is moved into their saved memory
unless the voice and face attribution rules move it
(`thread::tests::room_lines_told_to_a_person_are_their_conversations_only`,
`worker::recent_turn_tests::a_face_placed_after_six_room_exchanges_is_told_them`,
`worker::recent_turn_tests::a_room_line_of_an_earlier_conversation_stays_out`). One way only: a
turn of the room's, or an unplaced voice's (#4196/#4207), is never given a
person's lines, and a person's turn is never given another person's. The
thread text, the running summary and talk notes stay each scope's own: the
room's lines are never folded into the person's. A room's line whose keep
was written in their memory by the one-face rule
(`PAI_PERSON_SCOPE_ONE_FACE`, `remember::run_one_face_keep`,
`Thread::kept_for`) is told in their later turns too, marked the same,
whatever conversation it was in: their history is never older than their
memory (lamp-06c1, 5 Nov, the bike lock: the correction to 315 was the
room's line, and her next turn, told her own thread's 486, said 486;
`thread::tests::a_one_face_keep_on_a_rooms_line_is_told_in_their_later_turns`,
`tools::tests::a_one_face_keep_marks_its_rooms_line_as_kept_for_her`). Any forget drops them with
the rest (`Thread::forget`). Built in memory under the thread's one lock, in
the same read as before: no new I/O on the reply's path. Part of the "said
aloud" risk, accepted: a guest's
words, said aloud beside them, are told to the person's turn; never into
their running summary, talk note or saved memory.

**The lamp's own lines** (`PAI_CONVERSATION_LAMP_LINES_TOLD=on`, #9364):
what the lamp began itself, a skill's say (a wellbeing nudge), a reminder or
task news, is a written turn kept as the room's, so a known person who asked
"what did you just say?" right after a nudge was told nothing (the product
owner, 2 Dec): the nudge came before their own first line. With this
switch their turn is also given those lines, whenever said within the
chat's window (12 exchanges, 600 s), each as the words said aloud only,
never its note, marked `(said in the room)` (`thread::RoomTold::lamps`): a
note says more than was said and may be another person's, task news the
agent's answer, a reminder its text (the fifth reader's HOLD on #9392). A
reminder's note is told in full to its creator's turn alone, when
`PAI_SERVICE_RECORDS_REMINDERS` followed who set it
(`reminder_rows::creator`); every other line is tied to no one and told as
its words only, inside the person's own conversation too. A reminder said and an
agent's answer said as an add-on's quoted line are kept as the lamp's own
lines too, their words their note; off, a quoted line is kept for no turn,
as before (#2675). They were said aloud to whoever was there. Nothing else changes: another person's own lines are
never told, the room's spoken talk outside their conversation stays as
above, and the scopes' running summaries and talk notes stay their own.

**With `PAI_LAMP_LINES_OWNER` too** (#9373, "The lamp's own lines" below):
a line it admits in the owner's scope is not the room's, so it is the
owner's own exchange, told back to the owner's turn once, as their own
(note and words), and to no other person's turn. `worker::keep_written`
keeps each note under the one scope its answer has (`lamp_line`, from
`lamp_lines_owner::of`), so neither switch drops the other's note. A
reminder another known person set is never the owner's (#9373): it stays
the room's line above, its words told to the owner and its note to its
creator alone. One in the owner's scope keeps its note only when the owner
set it (`reminder_rows::creator`), not for an unknown creator. An agent's
quoted answer is never the owner's, so it stays the room's line above. Test:
`worker::tests::both_switches_keep_the_lamps_lines_in_the_owners_scope_and_tell_them_back`.

**Only faces at the desk are other faces** (`PAI_FACES_AT_DESK_ONLY=on`,
on in the product, [eyes.md](eyes.md), "Who counts as someone at the
lamp"): for the one face in view, no other face and alone in view,
a face under 0.6 of the reference face's height or under 0.70 sure is
nobody at the lamp. On lamp-3e83 (#4584) 30 looks had none with one face,
and on lamp-a0ae (2 Nov) far faces 0.02 to 0.06 wide came and went beside
the owner. Such a face is still tracked, and still read speaking.

**A face turned away and back is still theirs** (`PAI_FACE_REFOUND=on`
with `PAI_FACE_KNOWN_HOLD=on`, both on in the product's eyes, the
re-found face since the memory owner's call, C65; [eyes.md](eyes.md), "The
followed id"): a face back on a new passing id is recognised at its first
look, not up to 2 s later, and the eyes say which lost id it follows, so a
line across the turn is one face's ([second-voice.md](second-voice.md)).
Their name moves to the new id only by a print read as theirs (at least
0.363 to the eyes' own print of them); before that print the line waits up
to 1 s past its end, then is the room's. Someone else sitting where they
were is never given their memory on the link alone.

### Talk notes and the running summary

With `PAI_CONVERSATION_SUMMARY=on` (on in the product, the pai-memory
owner's decision on #4479; the second route only), this is what is kept of a
conversation beyond its exchanges, and for how long:

- **The running summary** of a long conversation: the exchanges about to
  leave the chat's view are folded, after the reply and off its path, into
  one note a scope (a person's memory id, or the room's): what is going on
  now, then the facts said. **RAM only**, never on disk; told only to that
  scope's own turns as background. It never takes a turn out of the
  history: every utterance is still sent the last 12 exchanges of the last
  10 minutes word for word, whatever the note holds (#11506: on lamp-52e6
  on 18 Dec, once 7 exchanges were folded into a 61-byte note, "how many
  questions did I ask?" saw only the newest few;
  `worker::recent_turn_tests::after_a_fold_the_last_twelve_of_ten_minutes_are_told_word_for_word`).
  Gone after 10 minutes with no exchange
  of its scope, and at any forget, by voice (`forget`,
  `forget_everything`) or from the app (`memory/forgot`, above): a note
  being made then is never kept. Each fold's job carries today's local day
  (`"today": "<Weekday> YYYY-MM-DD"`, `conversation_summary::today_here`;
  none while the lamp's zone cannot be read), and the prompt asks for any
  day as the day itself ("Friday 6 November"), never a bare weekday,
  "tomorrow" or "yesterday" (#4753: on lamp-06c1 on 30 October a talk note
  kept "is hosting a dinner on Friday", wrong when read on another day).
  Test:
  `conversation_summary::tests::the_job_carries_today_and_the_prompt_asks_for_whole_days`.
- **The talk note:** at each conversation's end, that scope's running note
  (the rest of the conversation folded in) is **kept on disk** in the lamp's
  memory as the conversation's talk note, in the same scope: a known
  person's in theirs, the room's in the room's. A conversation too short to
  have a running note keeps none, and says so with a count only
  (`talk note: none kept ... (no_note=N)`). A conversation ends 45 s after
  its last line, a remember line included: such a line is never
  journalled, but it moves the writer's idle clock as a journalled line
  does, so a talk that goes quiet on "remember that ..." keeps its note
  (#10486; before, it was cut 45 s after its last journalled line, before
  its note existed, and kept none). That remember line's words fold into
  the note like any other line's, as mid-talk ones always did. Only
  `remember` does this, and only for its own scope: a `forget` or
  `forget_everything` does not (it ends the talk, or would carry later
  lines into a talk that keeps no note), nor a rule or role call, nor a
  person's remember in a room talk, nor a remember in a request that
  also forgets, or is a reminder, app call or care line. A talk ended by a
  forget still keeps no note.
- **How long:** **until it is forgotten. Talk notes never expire** (the pai-memory owner's
  decision 1a), and nor do their own exchanges.
- **Who finds it:** only a `recall` finds it (never a session's note, a hit
  or the observation pass's previous): the asker's own, marked theirs, and
  the room's, told as the room's. **The room's talk note can be found by
  anyone in the room, an unplaced voice included**; that is intended
  ([switches.md](switches.md)). Another person's is never told. With
  `PAI_MEMORY_NUMBERS_RECALL_FIT=on` (off unless set, off in the product
  until the memory corpus gain; off, every note told as before, #8570
  S8), a
  recall's talk notes are told only while the whole answer, its partial
  span's note included, fits the 4,096
  bytes of one tool answer (`pai_gemini::MAX_TOOL_JSON_BYTES`, less the
  64 bytes `records_recalled` leaves), counted with the note a partial
  span is marked with after them (`remember::told_bytes`): the first note
  past that room, and every note after it (the room's after theirs), is
  left out whole, so what is told keeps the order asked, and the journal
  counts them (`remember::talk_fitting`); the recall's own entries are
  never left out. Records are sized against the same count. When everything fits, the ask and the
  answer are as before. On lamp-06c1 (25 Nov req 437, 26 Nov S8 req 146)
  6 entries and 2 notes passed 4,096 bytes, and the whole recall was told
  as the memory not answering.
- **What removes it:** `forget_everything` (and the app's forget of the
  person, `forget_person`/`forget_all`); a targeted forget of one of its
  source exchanges, or of a kept thing or an observation from the same
  exchanges, even after those exchanges expired (their ids are kept,
  [memory-days.md](memory-days.md)); and, for a room's note, room lines
  adopted by someone known take it.
- **Not kept:** under `PAI_MEMORY_PERSONAL_NEEDS_FACE=on` (in the product),
  **a room conversation keeps no talk note**, since a conversation nobody
  known was seen in keeps nothing (reviewer-three's P1 on #4479). A line
  answered in a held scope (a face's gap) is never
  folded into a running note or a talk note.
- **The journal** has counts and sizes only, never a note's words.

The old request and response shapes remain accepted. `recall` now selects
by FTS5 rank and still returns the selected raw entries in chronological
order; it does not return observations. New operations are:

For a `recall_v2` day or span without a query, current kept facts receive
bounded result slots before recent exchanges. A voice span result the
store says has `more` (one past its count, or one its bytes left out;
theirs or the room's), or, from an older memory with no `more`, whose
entries and the room's together fill the six-entry cap, carries
`partial:true` (#3627), as does a known person's whose answer used the
whole budget so the room's was never asked, with a note telling the model not to
claim that other days in the span were empty (lamp-06c1, 26 Oct: F39 said a
broad week had no earlier memory, F55 showed six recent exchanges filling the
cap; F56 on this rule told an Oct 21 allergy and said it was partial). A
broad request can still need a narrower topic or day for a complete answer. The content-free voice log
`recall shape query=... day=... span=... history=...` records which form was
sent without recording words or dates.

```json
{"op":"search","person":"everyone","query":"cà phê","limit":8,"max_bytes":4096,"history":false}
{"op":"append_linked","at_unix_ms":1791892800000,"heard":"My coffee?","said":"Black.","source_ids":[2]}
{"op":"append_linked","person":"p-be9688998f085098","at_unix_ms":1791892800000,"heard":"Who am I?","said":"Minh.","source_ids":[],"rule_ids":[1]}
{"op":"forget","id":2}
{"op":"session_open","session":"voice_1","max_bytes":1200}
{"op":"session_close","session":"voice_1"}
{"op":"conversation_end","conversation":"turn_1","source_ids":[1],"previous_ids":[]}
{"op":"conversation_end","conversation":"voice_1","source_ids":[1],"submit":true}
{"op":"tidy_apply","job":"j1","observations":[{"text":"Prefers black coffee","category":"preference","source_ids":[1],"supersedes":null}]}
{"op":"forget_said","speaker":"p-be9688998f085098"}
```

These are shapes, not an ordered script: IDs must come from successful
responses in the same person's store. `search` returns ranked records with
their provenance; `forget` returns a count after removal and index checks.
The base `remember` may also name the person's own exchanges it came from,
`{"op":"remember",…,"source_ids":[3]}` (#1693); forgetting it then removes
them, one step back. The legacy store ignores them.
With `"once":true` (#2176, the voice's `PAI_MEMORY_REMEMBER_ONCE`), a text
the same person already keeps, active and the same words, ignoring case,
spacing and a final punctuation mark (and, in a person's own scope, a leading
"my" or "the": C81, stock 10538 on lamp-06c1, 6 Nov, "The gym locker code is
441." kept and "My gym locker code is 441." kept again; and before it the
"They said: " a line kept as heard leads with: C81, stock 11091, 10 Nov,
"They said: my gym locker code is 441." is "Gym locker code is 441."; never
in the room's, where "my" is whoever said it, `days::own_text`; and in
either scope a whole number word from "zero" to "nine" read as its digit,
with each run of single digits one number, so "four four one" and "4 4 1"
are "441": C81, stock 12226, 12 Nov, "They said: my gym locker code is four
four one." kept as heard and "My gym locker code is 441." kept again as a
new id; "someone" or "tone" stay words, "oh" is never zero, and the kept
text is never changed, `days::digit_text`), is answered
`{"ok":true,"id":24,"existing":true}` with that kept thing's id, and no
entry is written; it gains this conversation's `source_ids`, so forgetting it
removes both conversations' exchanges
([the rule](memory-days.md#request-contract)). The
legacy store ignores `once` and keeps the text again.
With `"replaces":8,"shown":[…]` (#2510, the voice's `PAI_MEMORY_REPLACES`),
the text corrects kept thing 8, which must be the same person's, kept,
active, not newer and among `shown`; it is answered
`{"ok":true,"id":9,"replaced":8}`, the old one only history, or refused
with a `reason` and nothing written
([the rule](memory-days.md#request-contract)). The legacy store ignores
both.
With `"on":"2026-10-24"` (#1693, the voice's `PAI_MEMORY_EVENTS`), the
kept thing has that day (`event_days`) when it is a real day from the
local day of `at_unix_ms` to 60 days after it; any other `on` is dropped
and the thing kept undated. The legacy store ignores it.
With `"profile":true` (the voice's `PAI_MEMORY_PROFILE`; the owner profile
idea of [memory-tiers](memory-tiers.md), adapted), `session_open` fills the
note with preferences and kept facts first, in at most 600 bytes, then the
rest as before under the same cap, from the same candidates
([the rule](memory-days.md#request-contract)). An older memory refuses it.
With `"rich":true` (the voice's `PAI_MEMORY_NOTE_RICH`, #9389, on in the
product unit), a known person's session note may be up to `max_bytes` (the voice's
`PAI_MEMORY_NOTE_BYTES`, default 16,384, at most 32,768, on the second
route; the room's, and the person's on the Live route, stay 1,200, within
Gemini's 16,384-byte instruction; the second route then sizes what it tells
after its steady prompt by its own 65,536 bytes, `SECOND_TOLD_BYTES`) and carries their summary in its own `"summary"` field (their latest
weekly chapter, else their newest talk note, at most 8,192 bytes), told as
background and never listed; every note's facts are ranked promises and
dated first, then kind weight times recency, at most 20 (so the room's and
the person's leave the voice's 64 sources room for recalls); the voice reads
the open's answer to four times the cap and 4 KB
([the rule](memory-days.md#opt-in-voice-client-task-29)). Absent, the note
is unchanged byte for byte; an older memory refuses it and the session has
no note. With `"nightly_summary":true` as well (the voice's
`PAI_MEMORY_NOTE_NIGHTLY_SUMMARY`, #9395, off unless set, on in the product (#9674), only with a rich
note), the known person's own note also holds their latest nightly summary
("Nightly summaries" below) in `"about"`, the note's first field, ahead of
`"summary"`, whole (#10529 removed the 640-byte `about_most` cut). With `PAI_PRIVATE_ROOM` off, a person's note, rich or not, is
never told to a turn in a name the eyes hold: that turn is told the room's; the lamp's own lines to its
owner keep the owner's ("Second route context scope"; S5).
With `"habits":true` (sent by the voice with the Days client,
#9425), the owner's own session note also holds up to 3
of their cited nightly patterns (each seen on at least 3 days spanning at least 14, #9425; at most 300
bytes, never one naming health, money or another person, "they"/"their"
or a capitalised name such as "Linh" included, even a place like
"Saltmarsh": safety over recall) in its own
`"habits"` field, and the voice tells them after the person's rules: the one
that fits the part of the day the owner opens a talk at (waking, after work,
evening, bedtime) is offered as one short question (once in a talk, never in the same reply as
something else of theirs from before), a skill asked for is done
first with at most one short hint, never said as noticed, never listed, never
an order. The voice sends `habits:true` only on the lamp owner's own open (Days itself answers any known person who asks); no other person, the room or a guest gets habits.
Profile lines are not repeated there (already told as preferences). A
forget of any cite takes the pattern from the next note. Absent,
the note is unchanged byte for byte; an older memory refuses it
([the rule](memory-days.md#request-contract)).
With `"role":true` (the voice's `PAI_MEMORY_ROLE`), `session_open` also
answers the known person's role (`"role"`, a name or null); `role_set_session` and
`role_end_session` keep and end it ([the rule](memory-days.md#request-contract)).

Role writes use the adopted person's session and generation, checked by Memory
in the same transaction as the mutation. An app forget invalidates that session,
so a delayed set cannot restore its role and a delayed end cannot erase a fresh
role. Voice never opens a new session to authorize an old role action. Updated
Memory refuses legacy unfenced operations; updated Voice sends only the new
operations, which older Memory rejects. An older Voice and older Memory pair
still has the previous unfenced behavior.
External forget notifications are polled every 500 ms off the turn path when
conversation summaries are enabled; the cached role can remain visible until
the notification is handled. With summaries disabled this notification path
does not run, so the interval does not bound cache visibility. The storage
fence does not promise an atomic cross-process speech cutoff.

An older memory refuses them.
`session_open` returns a frozen `snapshot`; default `conversation_end`
returns bounded model `input`, without invoking a model. With `submit:true`,
the current build validates references and returns
`{ok:true,submitted:false,reason:"model_unconfigured"}`, allocating no job.
`tidy_apply` returns the new observation `ids`.
See [the full wire contract](memory-days.md#request-contract)
for fields, errors, retries, invalidation and caller responsibilities.

### Nightly pass B

With `--memory-days`, `nightly_prepare` and `nightly_apply` run a nightly
model pass for one known person (the memory owner's extraction plan C, step
B, 3 Nov), asked by `pai-learn` ("The nightly pass"). It keeps episodes, facts, profile lines, patterns,
what is ahead and feelings from that person's own records of a day, each
item checked alone, a bad one dropped and counted: Tiers' kinds and rules
(memory-tiers, `tiers/recall-adapter`) without its all-or-nothing night.
No health, money or other person's private matter is kept unless the
person asked the lamp to remember it; an episode of a task they handed to
their agent may name it too (#10672, `nightly::own_task`; not their
reply to its news), no other kind. Profile lines join the session note's
preferences; the rest are found by `search` and `recall` with
`nightly:true`. Episodes, feelings and patterns fade after 90 days
unused (found by a search or recall, or a pattern seen again, is use), and
at the 512-item cap the least used of them gives way to a new item, never
one resting on a kept thing. Nothing is spoken or shown. Any forget a person asks
(`forget`, `forget_last`, `forget {about}` found or not) marks the day, and
the night passes over their exchanges of that day said before it and the
forget's own turn, so a line said, never kept and asked to be forgotten is
not kept overnight (El's option 2 on #5333). The legacy store answers
`unknown_op`. Rules and limits: [memory-days.md](memory-days.md), "Nightly
pass B" and "Forget marks".

### Weekly chapters

`pai-learn`'s night also writes one
short chapter (at most 600 bytes) of each known person's week, once, the first
night after the week ends, from the items the nightly pass kept that week
(`weekly_prepare`, `weekly_apply`). A chapter is never in the session note
(but as a known person's summary in a `rich` one, `PAI_MEMORY_NOTE_RICH`,
#9389, on in the product unit): only a known person's own recall naming a day or a span ("what did we talk
about last week") is told at most two of their chapters (`chapters`). Never
the room's; a forget of anything under it, forget everything and forgetting
the person take it; it closes 90 days after its week. Rules and limits:
[memory-days.md](memory-days.md), "Weekly chapters".

### Nightly summaries

Leo's proposal #9395. **Written by nobody since contract 0.295:** who somebody is comes from `pai-learn`'s list
([0.287](contract/0.287.md)). What a store holds of them stays until a forget takes it, and the old voice still reads it.
The old voice's night kept one short "who this person is" summary per
known person, rewritten after a day of theirs was applied that night: one
call, from their last summary and their current nightly items (episodes,
facts, profile lines, what is ahead, feelings), never from their words
(`summary_prepare`, `summary_apply`). It is checked as a chapter is (it
cites the items it rests on, a third of its words are in them, no health,
money or another person's private matter unless every cited item rests on
a kept thing or is an episode of the person's own agent task) and kept in place of the last one; one that fails is dropped
and counted, and the last one stays. The lamp's owner first: their days
and summary lead the night's queue, the night's last call is held for
their summary, and theirs may be 4,096 bytes, anyone else's 1,024 (1,024
each on a lamp with no owner). Never the room's, a rules scope's or a
guest's. A summary rests on every item it was given and what its last one
rested on that is still there: a forget of any of them, forget everything
and forgetting the person take it, and the next night writes it again
without what went. An item closing or fading only leaves its sources: the
summary stays. Never searched or listed: `summary` reads it, and a rich session
note holds it first with the voice's `PAI_MEMORY_NOTE_NIGHTLY_SUMMARY=on`
(#9395, off unless set, on in the product (#9674); with `PAI_MEMORY_NOTE_RICH=on`
only): the known person's own summary, never another person's and never in
the room's note, in its own field `"about"`, the note's first, told as
background ("The second's "about" is who they are, written from earlier
talks: let it shape how you talk with them, but never read it out, list it
or bring it up yourself."). It takes the summary's room first (8,192 bytes
and half the note's cap); the weekly chapter or talk note in `"summary"`
gets what it leaves, and one that no longer fits is left out. A forget that
takes the summary invalidates the person's frozen notes, and the next note
has none. Its own switch, not this one: this one's lamp row measured the
night alone, and the note's bytes and turns need their own. Off, no summary
op is sent and the night runs as before; with the note switch off, every
note is byte for byte as before. Rules and limits:
[memory-days.md](memory-days.md), "Nightly summaries".

### Habits over nights (knowledge)

#9425, no switch of its own, for the lamp's owner only (`person::owner_ids`; no
owner, none). A habit's evidence builds up night after night, in the same
nightly call (no call or token added). The owner's day prepare is sent
`knowledge:true`, so `existing` also lists up to 16 of their live
patterns (`nightly::KNOWN_PATTERNS`, most recently used first, each with
its `days` as a count and its newest day as `last`, so a long habit's day
list never crowds the records out of the 64 KiB input), and the prompt adds `night::prompt`'s `HABITS`: a
pattern shown again is given again citing its id and this day's record ids.

The grow check in `nightly_apply` is structural only, with no word
matching (`nightly::Apply::grow`): exactly one cite is a live pattern of
the person's that this job's `existing` listed; every other cite is one of
the job's own records (that day's, still there, not forget marked) said or
kept as the person, not a guest's line in their record (`lamp_words`); and
the pattern's own text, re-checked at each grow, names no health,
medicine or money (`nightly::private`, unless every record is a kept
thing) and no other person (`sensitive::sensitive_text`), else
`private_kind`; two live patterns cited in one item is `shape`, and with
patterns off every item is `off`. Then every cited record becomes the
pattern's source (`INSERT OR IGNORE`), always, with no cap, so a forget of
any record of any day it counted takes it; it is used now and the day joins
its `detail.days`. It counts as an accepted pattern with its own id. Its
day already there, the records are still linked and the answer is
`restates`. Only the person's own records of the job's day are linked, 7 an
item and at most a batch's 128, and they stay as long as the talk does. The queries that read a pattern's sources go by
`sources`' primary key (`child`) or its `sources_parent` index: the note's
count (`days::note_habits`), the forget walk (`nightly::with_doomed`) and
the fade check; a prepare's `existing` reads none. Known limit: the cites are not checked for
relatedness (no word matching, #10529), so an unrelated own record of the
day cited with the pattern adds that day and keeps the habit told.
It is never written again as a new row, and a cite of another person's
pattern is an `unknown_source`. A forget of any record it gained takes it
(`nightly::with_doomed`), as for its first cites; a record forgotten
before the apply adds no day (`forgotten`).

Told at session open as before (memory-days.md, "Habits in a person's
note"), owner only, never spoken, listed or treated as an order. A pattern
is stored at two days, but told only once its days hold at least 3
(`days::HABIT_LEAST_DAYS`) and its newest day is at least 14 days after its
oldest (`days::HABIT_LEAST_SPAN_DAYS`, #9425). A habit
whose newest day is more than 28 days old (`days::HABIT_QUIET_DAYS`) is
not told; grown on a new day it is told again; unused for 90 days it is
deleted (`nightly::FADE_DAYS`). Patterns off: no `knowledge` is sent and the
prepare, the prompt and the apply are as before, byte for byte. An older
pai-memory refuses the field (`bad_request`), so the voice and the memory
ship together. Tests: `nightly::tests::a_live_pattern_grows_only_from_a_cited_record_of_the_day`,
`a_restart_mid_night_grows_a_pattern_once`, `a_private_pattern_never_grows`,
`a_pattern_grows_only_from_its_own_persons_lines`,
`a_forgotten_record_adds_no_day`,
`a_quiet_habit_is_not_told_and_comes_back_when_seen_again`,
`a_habit_past_sixteen_sources_keeps_linking_and_a_late_forget_takes_it`,
`grown_sources_keep_a_habit_told_after_its_first_exchanges_expire`,
`with_patterns_off_nothing_is_listed_or_grows`; the voice's
`night::tests::a_habit_already_held_is_told_with_its_rule` (`pai-learn`).

### Nightly settle

#9682, asked by nobody: `pai-learn` doesn't send `settle`. With it,
each day's prepare also gives the person's older items that the day's
words find (`similar`: by each record's words, up to 8 current facts,
profile lines and kept things of the same person, 32 and 16 KiB in all,
so the day's records keep the rest of the 64 KiB), in the same
call, so the night's calls and tokens stay within the same caps. Each new
fact or profile line says how it settles against them: `add`; `update`,
which supersedes the old one (now a kept thing too) as a nightly
correction does, the old row inactive and linked to the new one; `retire`,
which makes the old one inactive with nothing new; or `skip`, a duplicate
that is dropped. An `update` or `retire` changes only an id that night's
`existing` or `similar` gave for that person; any other id (made up, off
by one, a row not shown) falls back to add. A kept thing is never retired, and is updated only
from the person's own records of that day (not the room's, not a guest's
line filed in their record); otherwise the item is added and the kept
thing stays. A superseded row is hidden from recall, search and the
note as any replaced one is, and still listed by a `history` search. Only
the person's own rows, never the room's, a rules scope's or a guest's; a
health or money row changes only from words the person asked to keep. A
forget of what the new item rests on takes it and restores nothing. Off,
the night runs as before.

## Meaning search (`PAI_MEMORY_SEMANTIC`, #9388, on in the product)

Off unless set; on in the product's pai-memory and pai-voice units. With `--memory-days` and
`PAI_MEMORY_SEMANTIC=on`, a known person's kept things are also found by
meaning through `{"op":"semantic"}`, by an on-lamp model (`local`, the
default) or, later, a hosted memory (`PAI_MEMORY_SEMANTIC_BACKEND=cloud`,
a stub today). A person's own only; every forget removes the vectors in its
own transaction. A keep is embedded off its write, on a bounded queue that
drops and counts when full; a find embeds only its question, and what has
no vector yet is queued there, at most 16 a find. Off, nothing is written or loaded and `semantic`
is an unknown op as before. With the same switch in the voice, a known
person's `recall` with words and no day also asks it, in their own scope
only, and tells what it alone found after every word result, within the
recall's caps and deadline; an older memory's `unknown_op` is asked once.
A turn's hits never ask it: a query took p90 ~179 ms on a lamp (7 Dec), over
the turn's 60 ms bound then. Rules, storage and the probe:
[memory-days.md](memory-days.md), "Meaning search".

## Recall fused (#9681)

Whenever the Days memory is in use, a known person's
own `search` that asks `"fused":true` (what the voice's recall with words
sends) ranks three lists together by
reciprocal-rank fusion (k = 60): its keyword hits, their meaning search's
(`PAI_MEMORY_SEMANTIC`, above) and their lines that name a capitalised word
of the question, such as "Gull and Lantern" (#10672: in the keyword hits'
order, then the other such lines newest first, not by how many names a line
holds). A question that shares no word
with the line kept ("best dish yesterday cooking dinner meal" against "the
crab salad at the Gull and Lantern was lovely") is still answered when
meaning finds it. Each list holds only what the keyword search could give,
in the same person's scope, days and limit; the room's search and a turn's
hits (which send `fused` only with `PAI_MEMORY_HITS_MEANING`, below) are
unchanged. Meaning search off, failing
or without a model adds nothing, and the search never fails. With the same switch, the voice stops
asking `semantic` after the word results, so a recall makes one meaning
query, not two.

`PAI_MEMORY_HITS_MEANING` (#9771, always on) brings meaning back to a turn's
hits: a known person's own search of the turn also sends
`"fused":true`. The room's search is never fused. Since #10529 the voice
sends no `"meaning_within_ms"` (until then `PAI_MEMORY_HITS_MEANING_MS`,
250 ms), so the memory waits on the question's embedding whole, and the
voice's own cut of the whole search (`PAI_MEMORY_HITS_WITHIN_MS`, 400 ms in
the product unit) is gone too: the kept list and the searches end on the
memory's answer or at `CUE_AFTER` (1.5 s) on the turn's one clock from the
words, and round 1 keeps the rest of that clock (to 8.5 s with the wait
sound, which plays once at 1.5 s while the searches run; to 3 s without,
5 s in mainland China, `CN_BEGIN_WITHIN`).
A search not in by then is let go and told as memory slow
(`remember::HITS_SLOW_NOTE`), which sends the model to `recall`, which
waits for the whole answer. A memory slow to start the turn's search (the
voice's blocking pool busy) lets it go at once at that instant, and the turn
waits for it no later than round 1's own end. Until #10529 the meaning leg
was cut at 250 ms and the whole search at 400 ms; the numbers below were
measured with those bounds.
Why: of the 87 misses read on 9 Dec (memory-builder `score-v2/C-MISSES-1209.md`:112-122), 33 of 87 were
lines sharing no word with the ask, and the model called recall in 0 of the
22 such not-found asks. With the turn's hits fused (arts 1208g/h), 62 of 726
lookups in 17 runs were cut at the kit's `PAI_MEMORY_HITS_WITHIN_MS=400`,
against hits p50 ~240 and p90 ~390 ms (same file, :158). Off, the search as
before, byte for byte. Its cost is time before the model's first word: at
1208j (`PAI_MEMORY_HITS_WITHIN_MS=400`) the person's own hits search took
p50 279-288 / p90 332-387 ms with it on, against 30-33 / 41-43 ms on the arm
without meaning search (+289 to +346 ms at p90), and 3 of 107 ON corpus asks
(2.8%) were cut at the bound and told nothing (memory-builder
`score-v2/R6-1208j.md`:25-29). The night kit's ON arms already ran it, and
only the heard clock's first-audio p90 ON−OFF holds its cost (the kit's
clock starts after the hits search, `score-v2/HEARD-P90.md`:15): the fixed
metric, `night_report.py`'s HEARD p90 ON−OFF at 1208h, is corpus4 +358 ms
(n 135/132) and corpus5 +224 ms (n 136/133) (same file, :87-88), both under
the release bar of +700 ms (memory-builder `score-owner/pr_row.py`:55, Leo
10 Dec). The same file's table B has corpus4 cells over that bar: untimed
+825 ms (n 113/109, :71) and time-matched +2713 ms (n 42/68, :72; 3 pairs,
morning only); corpus5 time-matched is +237 ms, or +385 ms with pairs n≥5
(:74-75). Each ON arm carries all the ON switches, not
`PAI_MEMORY_HITS_MEANING` alone.

The sentence meaning question (always on) acts only
with `PAI_MEMORY_HITS_MEANING`: the person's own fused hits search also
sends the line heard, past the lamp's name, as `"meaning_query"`, and
pai-memory asks its meaning search with it in place of `query`. Since #10672 that fused search's `query` is the same text, not a second reading of the words (`remember::tests::the_told_search_asks_past_the_lamps_call`): every line of a day opens "Hey Lamp", and the call's words, with its capitalised "Hey" and "Lamp" read by the store as names, matched each of them and filled its keyword and names lists. The room's search, never fused, and a search with the switch off ask the line heard as it is (with `recall_v2` the memory leaves out its own
common words; since #10529 group 4 no focus words are picked); the keyword
and names lists read `query`
(memory-days.md, "Request contract"). Still one embedding a turn, inside
the same search. A memory that refuses the field is asked again without it.
Why (#9633, when `query` held only the focus words): a paraphrase is
closer to the whole question than to its few focus words. The lamp's name is taken off only when the line opens with "Lamp" or "Lamb" set off by a comma or a stop, after one greeting at most (`second_provider::name_call_rest`); any other line is sent whole, which costs only how well it embeds, not privacy (it is the person's own line, to their own memory). Measured on the Mac Studio (bench numbers, not lamp hardware; memory-builder `bench-offline/sentence/`: `mf.py` runs, `fillcmp.py` and `lat.py` scores, `scores-1213.txt`; model-free `bench_hits`, the same binary with the switch off and on, every owner in both arms, two passes of each): each set on its own, never summed (10 owners and 7 gains are in both): the asked line told in 204 → 214 of n = 276 owner asks (13 owners, night 1211) and 236 → 250 of n = 317 (16 owners, 1208m) in both passes, 0 lost. Every gain is a rerank, not a pure append: in 0 of the 10 gains (1211) and 0 of the 14 (1208m) are the told lines off a prefix of those on, a told line off is dropped in 157 of 302 turns (1211) and 180 (`SQ`) or 181 (`SR`) of 350 (1208m), and only their order changes in 76 (1211) and 90 (1208m) turns (`batch/batchcmp.py` on `SQ0`/`SQ1`, `SR0`/`SR1`, output saved as memory-builder `bench-offline/sentence/batchcmp-1213.txt`). Off against off, the two passes differ in 0 of 302 and 1 of 350 turns, with no ask's verdict changed. Told lines a turn 4.92 → 4.92 (1211) and 4.92 → 4.91 (1208m); mean told bytes 303-305 a turn, off and on. The person's own search took, off → on, in the first pass and the second (`SQ`, `SR`): on 1211 (n = 302 turns a pass) p50 18 → 29 and 17 → 19 ms, p90 34 → 43 and 18 → 29 ms, max 55 → 104 and 31 → 43 ms; on 1208m (n = 350 turns a pass) p50 26 → 29 and 17 → 18 ms, p90 39 → 49 and 25 → 19 ms, max 71 → 64 and 41 → 52 ms; no meaning search cut at its bound.
Not measured on a lamp.
Off, byte for byte as before
(`remember::tests::meaning_sentence_asks_meaning_with_the_line_heard_on_their_fused_search_only`,
`semantic::tests::hits_meaning_query_asks_meaning_with_the_line_heard`).

the told lines by meaning (#9388, always on) is what
lets a line found that way be told. With `PAI_MEMORY_HITS_MEANING`, the
person's own told-lines search also sends `"meant":true`, and pai-memory
marks each entry its fused search found only by meaning, not by its
keywords, `"meant":true`. With `PAI_MEMORY_HITS_TOLD` enabled, the voice
uses the number of entries returned by both searches as its bound.
Lines found only by meaning use the places left by the other ranked
lines, including those from the room. A noticed preference, promise or
thread counts like a line sharing a word (#9996 with #9921). The
conversation going on,
`private_line`, `secret_line` and the told-kept-thing dedupe hold for it as for any line;
the room's search is never fused, so the room's lines are never marked. It
acts with `PAI_MEMORY_HITS_TOLD`, and the
don't-know net (`remember::dont_know_note`) gets these lines too. It needs a
same-build pai-memory: an older one refuses `meant` (`bad_request`), and the
voice sends the search once more without it (`remember::send_with_stem`). Why: on 1208j's ON arm
the turn's own search ranked the asked line 1-5 with no shared word in 17 of
97 owner asks and 16 were never told (memory-builder
`score-v2/C-MISSES-1208j-partial.md`, R7a). A replay on those journals at the
product's cap of 6 then (`FOCUS_JOURNAL`, removed by #10529 group 4) tells the asked line in 5 of the 7
such misses, with no line sharing a word pushed out in either scope; of the
other 2, 1 had the places full and 1 had its 2 marked places taken by earlier
lines only meaning found (memory-builder `score-v2/r7a-replay-1209/code-cap6-prod0.jsonl`). Off, the request and the told lines byte for byte as
before (`remember::tests::told_meaning_tells_marked_lines_in_free_places_only`,
`told_meaning_keeps_the_rooms_places_and_tells_meant_lines_last`,
`an_older_memory_refusing_meant_still_tells_their_lines`,
`told_meaning_counts_noticed_things`,
`told_meaning_keeps_all_six_answered_lines`,
`a_recall_with_alias_an_older_memory_refuses_is_asked_again_without_it`;
`semantic::tests::hits_meant_marks_only_the_line_meaning_alone_found`).

The meaning fill is gone (#10529): with no count of marked lines, the
places left by other lines (including the room’s) take every marked line, in the
answer's order (`remember::journal_told_up_to`), so the separate pass that
told more of them last, after every other line, has nothing left to do.
What it was measured for, before #10529: on the offline bench
(memory-builder `bench-offline`, model-free), owner asks had the asked line
in their own search with told places left free, yet not told, behind the 2
marked lines already told ("what do I feed my lizard?" for "he only eats
crickets": rank 6, 2 lines told); the switch tells 4 more of them on night
1211's 13 owners (U) and 6 more on 1208m's 16 owners (V)
(`bench-offline/fill/scores-1213.txt`). On the Mac Studio (bench numbers, not
lamp hardware; `bench-offline/fill/`, every owner in both arms, two passes
each), the asked line is told in 204 → 208 of n = 276 owner asks (1211) and
236 → 242 of n = 317 (1208m), each gain a pure append (4 of 4, 1211; 6 of 6, 1208m), none lost; the two
passes agree on all n = 302 (U) and n = 350 (V) turns; told lines a turn 4.92 → 5.75 / 5.77,
told-line bytes a turn mean 303 → 347 / 304 → 350, p90 422 → 426 / 419 → 429, max
unchanged (683 / 517). Since #10529 a marked line counts in the told next
lines' character room like any told line, and a change only meaning found
is moved just before the line it changes and marked as what holds now
(`remember::tests::told_meaning_tells_more_marked_lines_only_in_places_left`,
`told_meaning_fill_keeps_the_rooms_places`,
`the_follow_room_counts_every_told_line_and_none_is_dropped`,
`a_change_only_meaning_found_is_moved_and_marked`,
`told_lines_have_no_day_window_and_no_line_counts`).

## The ids-only memory journal lines (always on)

The voice journals four lines the memory kit's strict scoring reads, always,
with no switch (`PAI_MEMORY_LOOKUP_DEBUG` no longer exists). Each carries
ids, counts and fixed reasons only: never an entry's text, a note's text, a
person id or a word heard.

- Each memory lookup the voice sends (`search` or `recall`: a turn's hits, the
  recall tool, a don't-know's search; `remember::log_lookup`):
  `pai-voice provider: memory lookup op=… scope=… terms=N [h1 h2 …] limit=… ids=[…] ms=M`.
  The scope is `theirs` or `room`; each term (lowercased, split on anything not
  a letter or digit) is the first 4 hex of sha256(salt + term) only when
  `PAI_MEMORY_LOOKUP_SALT` is set (a kit run's drop-in sets it and removes it
  at put-back; the coordinator passes it to the second route's worker; never
  logged), else `-`; the ids are the entries the memory answered, in rank
  order, or `none (no answer)` / `none (not ok)`; `ms` is the exchange's time,
  a cut one's its bound (`remember::lookup_line`).
- Each spoken turn's hits: `pai-voice second: request N: told ids journal=[…] kept=[…]`,
  the journal lines' ids in told order, then the kept things'
  (`remember::told_ids_text`), so the scorer counts a turn grounded when the
  asked fact's line was told, not only recalled.
- Each session note opened into the context:
  `pai-voice provider: note ids room=[…] theirs=[…]`, the room's note's ids,
  then the person's (`remember::note_ids_line`).
- A finished exchange not handed on to the store:
  `pai-voice provider: exchange not kept: request N: <why>` (the context was
  busy, journalling held back, too long, the write queue was full, or its
  answer opened with a function's name; `remember::exchange_lost_text`), the
  request number and the reason only; `-` for an unknown request.

pai-memory's own line for each request Days answers,
`pai-memory: <op> person=<scope> ok entries=N`, also names the ids it
answered (#10740): ` ids=12,34,56`, in answer order, at most 32
(`days_protocol::LOGGED_IDS`), then `,+N` for the rest; no field when no
entry has an id (an add); `talk_notes` notes carry ids, so
they are named too. A forget logs `ok removed=N` (how many it took), and a
forget by subject adds `subjects=S words=W`, counts only, never the words. So a `recall` the mind
sends, which has no voice lookup line, can be scored strict. Ids only, never
a word (`days_protocol::tests::a_lookup_log_line_names_its_entry_ids_and_no_words`).
The legacy store's line (`… entries=N bytes=B`) is unchanged.

For a fused recall, the local model's wait also appears as `vector_wait_us=N`
in that line and the private reply. It runs from asking for the query vector
to its return or failure, excluding work already completed during the words
pass and the subsequent search over stored vectors. Memory records this even
when the caller has stopped waiting. A missing field means there was no
measurement. A measured zero is valid.

The told drop trace (`told drop id=… rule=…`) stays tests only. Tested in
`remember::tests::a_lookup_is_logged_with_ids_and_no_entry_text` and the
exact-line asserts beside `told_ids_text`, `note_ids_line` and
`exchange_lost_text`. Each call site is held by a test that fails when the
call is cut (#10869): `remember::tests::every_lookup_is_journalled_with_ids_only`
(`legacy_exchange`, `exchange_guarded`),
`remember::tests::the_told_ids_line_is_said_on_the_second_route` (worker
`serve`), `remember::tests::the_note_ids_line_is_said_from_both_opens`
(`adopt`, `open_fresh_session_why`) and
`remember::tests::a_lost_exchange_is_journalled_with_its_reason` (`lose`,
`thread.rs` `record_lamp`).

## The tiered store beside Days (`PAI_MEMORY_TIERS`)

Off unless set. The product's units set `shadow`, in pai-memory's and
pai-voice's (the owner's call of 27 Nov, tracker rows C143 and C144; a row
on lamp-06c1 follows); `on` is set in none until its 50 ms wait is measured
on a lamp's eMMC. With `--memory-days`,
pai-memory reads `PAI_MEMORY_TIERS` at start (#4746/#4747; the design is
[memory-design.md](memory-design.md), "Wiring into pai-memory"):

- **unset, empty or `off`:** Days alone, exactly as before. Any other value
  but `shadow` or `on` is said (`PAI_MEMORY_TIERS is not off, shadow or on;
  the tiers stay off`) and the tiers stay off. Set without `--memory-days`,
  it is said and ignored.
- **`shadow`:** every exchange and kept thing Days takes is also written to
  the tiered store (`crates/memory-tiers`), every removal Days makes is
  applied there too, and the nightly sleep runs. Every answer is Days', byte
  for byte. The start line is `tiers mode=shadow`.
- **`on`:** as `shadow`, and a `recall` or `search` that Days answered, for a
  mirrored scope and with a `query`, also carries `"tiers"`: `{"items":
  [{"kind","text","strength","ids"}],"timed_out"}`, what the tiered store
  recalls for the same words, each with the Days ids it came from. It is
  spliced onto Days' line, whose bytes are otherwise unchanged, and waited
  for at most 50 ms (`tiers::ANSWER_WAIT`); later, it is left out and
  counted. Today's voice reads no such field, so `on` changes nothing the
  person hears until a voice reads it. The wait was measured only on a Mac
  (median 9 to 21 ms): it must be measured on a lamp's eMMC before `on` is
  set.
- **Off:** a `--memory-days` start with the switch off, or set to an unknown
  value, removes a `memory-tiers.d` an earlier `shadow` or `on` left, since
  no forget made while off would reach it: `tiers off: a left tiered copy
  removed stores= files=`, counts only. Days' answers are unchanged. A copy
  that can't be removed (a permission trouble) is said as `could not be
  removed` and counted in health for the process's life: the report warns
  "a left tiered copy could not be removed; a forget does not reach it",
  with `tiers_left_kept`.

How it is wired (`crates/memory/src/tiers.rs`, `tiers_log.rs`):

- **The change log.** With the switch set, Days' connection gets temporary
  triggers that write each added, removed or moved (`adopt`) exchange and kept
  thing to an in-memory table, in the same transaction as the change. Every
  removal deletes the entry's row (a forget by id, selective or not,
  `forget_last`, `forget_all`, `forget_person`, `forget_said`, the
  forgotten-source sweep, a kept thing taking the exchange it came up in,
  the days kept running out), so every one is told. After each request the
  table is taken and queued for the tiers' thread with one `try_send`: no
  file is read or written for the tiers on the request's path, and nothing
  of the request is parsed again (the op and scope come from the answer's
  log line). Switch off, none of it exists.
- **Its own thread, a bounded queue.** All tiered-store work (writes,
  forgets, the night, `on`'s lookups) runs on the `memory-tiers` thread, 256
  jobs deep. A change that does not fit moves the queue's epoch on: the
  thread drops everything queued before it and empties the tiered store, so
  a forget is never lost to a full queue. If the thread stops (a panic),
  the request side empties `memory-tiers.d` the first time a job can't be
  sent, so no later forget is lost either. If the tiers can't start after
  Days' change log did, the log's triggers are dropped, so nothing heard or
  said piles up in memory untaken. A tiered store that fails is said
  in the journal (`tiers ... failed: ...`, no words of memory) and counted,
  and never changes a Days answer.
- **What is mirrored.** Each known person's scope and rules scope, one
  SQLite store each under `<dir>/memory-tiers.d/<scope>.sqlite3` with its
  fingerprint key (`.forget-key`), all 0600 in a 0700 directory, and
  `mirror.sqlite3`, which maps each tiered record to the Days entry it came
  from (ids only). The room's scope (`everyone`, `r-everyone`) is never
  mirrored: an unplaced voice's words are no one's evidence. An exchange's
  heard words are the scope owner's record, its said words the lamp's; a
  kept thing is the owner's record kept at once as a fact (the tiers'
  explicit remember). Talk notes and observations are Days' own model
  output and are not copied: the tiers keep raw records and derive their
  own at night.
- **Forgets reach the tiers.** A removal in Days removes the mapped records
  with the library's own forget, which takes every fact quoting them, every
  owner-model or other line citing those facts, and every episode's topic,
  gist and detail, and fingerprints the words so a later night can't learn
  them again. It may take more than was named (a record sharing five words
  with a forgotten one), never less. A forget of everything of a scope
  (`forget_all`, `forget_person`) deletes that scope's store with its key,
  fingerprints and map rows; a `forget_person` deletes the person's rules
  scope's store and key too. A forget that fails deletes the scope's whole
  store, and so does one whose map can't be read (`tiers map read failed`).
  Each start
  removes whatever the tiers hold that Days no longer does (a forget the
  last process didn't live to apply, a set-aside database) and any record no
  map row names (a crash between a record and its row).
- **The night.** Once per local day between 03:00 and 06:00, for each
  mirrored scope: its open episode ends (also at `session_close` and
  `conversation_end`), expiry and fading run, and its bounded sleep input is
  prepared. pai-memory has no network (`PrivateNetwork=yes`), so the input
  is queued as a job for the voice (`tiers night person=<scope>
  model=queued records= facts= lines= episodes=`, counts only); the voice
  does the model call ([second-voice.md](second-voice.md), "The memory's
  night"). A model in this process is a `tiers::Sleeper`; the tests and
  the bench give one.
- **The night's two ops** (main socket only, and only with the switch set;
  Days alone refuses them as any unknown op; the narrow socket takes
  `forget_person` only):
  - `{"op":"tiers_sleep_take"}` → `{"ok":true,"job":null}`,
    `{"ok":true,"job":null,"busy":true}`, or
    `{"ok":true,"job":{"id":"<16 hex>","system":"<the tiered store's
    prompt>","input":{...}}}`: the oldest job never given out. `input` is
    the store's bounded sleep input (at most 64 KiB) less its `owner`: one
    scope's words, without its name. The id is opaque.
  - `{"op":"tiers_sleep_give","job":"<id>","reply":{...}}` →
    `{"ok":true,"outcome":"applied"|"invalid"|"stale"|"unknown"|"busy"}`.
    The job is removed first, so whatever the outcome it is never given
    out again. `reply` that is no JSON object (`null` from a voice that
    could not read the model's answer) is `invalid`. Memory checks that
    every source record is still in the store and still mapped to a Days
    entry, then applies it with the store's own validator (`apply_sleep`):
    a failing check is `invalid`, a store changed since is `stale`.
    `unknown` is a job that is gone: expired, dropped by a forget, or never
    queued. `busy`: the tiers' thread did not answer within 100 ms
    (`tiers::NIGHT_OP_WAIT`). The server answers one connection at a time,
    so a night op never holds the socket longer than that, well under a
    turn's first read (`remember::FIRST_READ`, 300 ms) or a spoken forget:
    the night stays off the turn's path, its socket included
    (`a_recall_during_a_slow_give_is_answered_within_a_turns_first_read`).
    A take the thread answers after that wait gave up is put back, untaken,
    for the next take (`jobs_put_back`), never left held by no one until
    its lease ends. A busy give that was queued is still applied, once,
    when the thread reaches it; one that could not be queued is not. The
    voice gives it again (every 5 s, at most 6 tries,
    `tiers_night::GIVE_AGAIN_AFTER`, `GIVE_TRIES`), and memory keeps the
    latest gives' outcomes by job id (`tiers::GIVEN_KEPT`, 64; ids and
    outcomes only), so a give again is told the same outcome and nothing
    is applied twice. A reply held to give again is dropped, and counted in
    the voice's journal (`held reply dropped`), when someone speaks, the
    slide closes or the night's hours end first, as the call itself would
    be: the job's words stay with the voice no longer than its call. An applied pass with more records pending
    queues the scope's next pass (at most 4 a night).
  - Jobs are bounded: at most 16 (`tiers::NIGHT_JOBS`; a night that finds
    the queue full is not queued, counted `jobs_expired` and
    `nights_failed`; a later pass that finds it full, `jobs_expired`
    only); a job taken and not given back within
    120 s (`tiers::JOB_LEASE`) is dropped; at 06:00, or on another day,
    every job is dropped (`tiers night jobs expired=N untaken=N`). A night
    whose first job no voice took is counted `unconfigured`. Any forget in
    a scope, its reset and a full wipe drop that scope's jobs (counted
    stale). The tally counts `jobs_queued`, `jobs_taken`, `jobs_applied`,
    `jobs_invalid`, `jobs_stale`, `jobs_expired` and `jobs_put_back`.

What is not done yet: no backfill of what Days held before the switch was
set (a product lamp starts its tiered copy empty on its first start with
the switch); a kept thing replaced (`replaces`) stays a fact in the tiers beside its
replacement (the library has no retire without a fingerprint); the tiers'
`Access.alone` is taken as given (Days already answers a scope to whoever
the voice asks for); and the weekly reflection does not run. The played
test is in [switches.md](switches.md) (`PAI_MEMORY_TIERS`).

## Limits, and what happens at each

- A request line over 64 KiB: `too_long`; the next line is read as usual.
- An accepted journal exchange keeps both sides in full (`heard` and `said`),
  including later words spoken from a lookup (`found` in the Days store).
  A reader's byte budget applies to that read alone. It never shortens a stored turn.
  A separate kept fact (`text`) still has its own 300-byte limit.
  Whitespace and control characters become single spaces. An entry with
  nothing left is refused (`empty`).
- 200 kept things for a person: the oldest is dropped as the next arrives.
  With `--memory-days` there is no such number: nothing is dropped and no
  write is refused for want of room, neither a kept thing nor a line.
- `--keep-days N` (default 30): a journal day is deleted once it is more than
  N days before today by the lamp's clock, at start and at the first request
  of a new local day. Kept things have no age. With `--memory-days` this holds
  only for what a guest said: the talk stays until it is forgotten.
- `recall`: `limit` 8 unless given, at most 50; `max_bytes` 4096 unless given,
  at most 16384. A larger value is lowered. The reader skips a turn that
  does not fit and keeps looking for shorter matches in the remaining
  text budget. The Days store reports omitted matches with `more`.
  A query's words are those of
  two characters or more, the first 16. `kept`: 4096 bytes unless given.
  The Days memory also takes `day_from`/`day_to` and `recall_v2` here
  (#2176, memory-days.md); this legacy store refuses them as unknown fields.
- `at_unix_ms` outside the years 1970 to 9999: `bad_time`.

## Who uses it, and how

`pai-mind` and `pai-thought` read what people have said and are remembered by, `pai-act` carries a `remember`, a note and a forget, and
`pai-learn` does the night's work; each asks a private service, listed with its callers in [the bus's list](topics.md#asks). What the talk does
with it is in [mind.md](mind.md), and the thinking's use in [thought.md](thought.md). How the old voice did it, with its switches and what was
played on lamps then, is in [memory-software-v2.md](memory-software-v2.md).

### The nightly pass

`pai-memory` has no network, so `pai-learn` asks the model for each day that is over ([learn.md](learn.md), "The night"),
through the private ask `memory/night` (contract [0.295](contract/0.295.md)). Memory says what is owed, gives the text of
each job and checks every item of the answer alone: a bad item is dropped and counted, the good ones are kept
([memory-days.md](memory-days.md), "Nightly pass B").

## What is taken from how others do memory

The owner's question on 2026-10-13: is rolling our own right, or should
the lamp use what the field has worked out? Three studies were made that
evening and are kept outside the repository, each claim with its source:
how agent products do memory (Claude Code, Codex, ChatGPT and others),
the open-source memory systems (mem0, Letta, Zep and Graphiti and a dozen
more) with their benchmarks and the disputes over them, and what a spoken
companion in a shared room needs that a chat agent does not. Their
findings are the studies', read from the sources named there and not
re-measured here.

The answer they support: **adopt none of them whole, and build on the
journal.** No open-source system fits as it is: each is a Python service
with a vector or graph store and a model call on every write, and in
independent tests the well-known ones do not beat plain keyword search
over the raw record. The products people use every day converged on
something simpler: readable text, a small part always in the prompt under
a hard cap, the rest searched on demand, and a pass in the background
that tidies up. The journal here is already the layer the evidence
supports most. **Except where the last column says so, this is a decision
record and not what the crate does.**

| What the best of them do, and the evidence | What the lamp's memory does about it | In the crate |
|---|---|---|
| Keep the raw record and search it; treat extracted facts as an index over it, never a replacement (the best-supported finding: replacing sessions with summaries lowered accuracy in LongMemEval) | The journal is the truth. Anything derived points back to the lines it came from and can be rebuilt | Opt-in raw records plus validated observation source links; scripted tests |
| A fast path for "remember this" | The kept list, written at once | Yes |
| A small part always in the prompt, under a hard cap, as it stood when the session opened | Open promises, recent threads, lasting preferences | Opt-in frozen snapshot, at most 1,200 UTF-8 bytes including its JSON framing; Voice client and service forwarding implemented, final host gate pending |
| Tidy up in the background, never during a reply (Codex, ChatGPT, Letta, OpenClaw) | A pass after a conversation has ended, with a model off the voice path: dated observations, each with its source lines | Bounded prepare/apply protocol and cancellable model interface; optional Voice handoff explicitly skips without an adapter and retains no job |
| Stamp time on everything; a newer fact supersedes an older one by a link, and both are kept (overwriting and model-decided deletion were wrong often enough that mem0 gave them up) | Supersession as a link. Nothing derived is destroyed by the pass that made it | Opt-in source-dated observations; correction links preserve history; stale results refused |
| Keyword search first; meaning-based search only where it is measured to help | SQLite FTS5 ranking; no embeddings without evidence | Opt-in Unicode-normalized English/Vietnamese retrieval; LongMemEval user-session recall-all@5: 69.69% whole-word, 81.86% FTS5, 419 questions on the development Mac |
| Forgetting that is real: it reaches every summary and index (regulators acted against a product that kept transcripts of "deleted" recordings) | Remove the thing and linked derivatives, and verify the index before acknowledging | Opt-in transaction covers records, source/replacement links, FTS, pending jobs and stored notes; callers must drop already supplied model context |
| Age out what goes unused (Copilot 28 days, Codex 30) | Derived facts lapse when unused; the journal goes at 30 days; what a person asked to be kept has no age | Opt-in observations lapse after 30 unused days or when their evidence expires; explicit kept facts do not age |
| Scope by person, and never tell one person what another said (rated the most damaging failure for a shared room) | Until someone asks to be recognised, everything is "said in this room": used when its subject comes up, never attributed, never volunteered | All records, jobs, links and snapshots scoped by person; default is everyone; identity remains caller-supplied. The voice uses a known person's scope since #764 |
| Treat what is heard as untrusted, and check a fact before leaning on it (the recorded errors of a deployed voice agent's memory came from mishearing) | The lamp says back what it kept; names, times and promises need confirmation | Structured untrusted snapshot and strict output/provenance validation; no semantic truth check or new voice confirmation flow |
| Reminders are not memories: their own store, and a clock outside the model | Not part of this crate: a part of its own. A question about a reminder (what, when, when it was set) is answered from `list_reminders`, which says when each was set, never from `recall` ([schedule.md](schedule.md)); each keeps who set it as their memory id, a line hears only its own, and a person's "forget everything about me" cancels the ones they set (#4527's P2) | No |
| A page where people see what is kept and can delete it | With the operator pages | No |

Not taken: a knowledge graph (it added 1.6 points for mem0 and costs a
model call or several for each write), a vector database as the store,
scores of importance and forgetting curves set by hand (no evidence they
help anyone), and any hosted memory service (every conversation in the
office would go to one more company).

**How it will be known whether this is good.** Three numbers, reported
together: accuracy, how long a read takes on the lamp, and how much text
leaves the lamp for a third party in a day. Accuracy on LongMemEval-S
(public, five abilities scored apart, and its retrieval score needs no
model) beside three baselines on the same harness: the whole
conversation in the prompt, today's whole-word match, and ranked keyword
search. And a set of the lamp's own: scripted conversations over several
days played to it, with questions whose right answer is "I don't
remember" or "that was someone else". The public retrieval comparison and
scripted multi-day store tests now run on the development Mac; see
[memory-evaluation.md](memory-evaluation.md). Full context is a retrieval
ceiling only, not a measured answer score. No daily provider traffic or
new lamp performance has been measured.

## What it deliberately does not do

No audio, no pictures. Nothing is sent anywhere from here, though a line
leaves the lamp, to the voice provider, whenever the voice uses one in an
answer. The default has whole-word matching; the opt-in mode normalizes
Unicode and ranks with FTS5, with no embeddings or semantic answer model.
Its observation pass has a DeepSeek adapter on the voice's second route
(`PAI_MEMORY_OBSERVE=on`, off unless set; above); the memory itself calls no
model. It does not know who speaks: the person is
whoever the caller says, and the voice says whom the eyes know at the lamp. Files are not encrypted; forgotten text is unlinked,
not scrubbed from the flash. `--utc-offset-minutes` is fixed all year;
`--zone`, which the product unit uses, follows summer time.

## Not shown

Task 29's new Voice client still awaits its complete gate; its first and
repeated Mac client timings are retained in
[the host evidence](verification/memory-voice-host-20261014/README.md).
The historical results below do not validate its new reply order, snapshot
context, linked journal or background handoff on the lamp.

Host tests on a development Mac: store and protocol in unit tests, the real
server on a socket in a thread, the built binary killed with SIGKILL and
started again. On 2026-10-13 the same 34 tests passed once as a Linux ARM64
build under emulation in a container; `forget_last` with a kind was added
after that run (36 tests on the host). The voice's side is host tests: the
three functions against a scripted memory, the journal's queue and writer,
and the provider worker with the scripted provider and a memory on a
socket. On a lamp: the played run above, once. A power cut was imitated by cutting
a file short. Moving the socket to its path after binding it has run on macOS and in
that emulated Linux run. Times, on that Mac through the socket with thirty days of 200 exchanges
(`tests/it/timing.rs`): `append` 19 ms, `recall` by words 15 ms, by day or newest
under 1 ms, `forget_last` 50 ms. None is known for the lamp.

The opt-in implementation's host results and current limitations are in
[memory-evaluation.md](memory-evaluation.md) and
[memory-days.md](memory-days.md#not-shown). The historical lamp and emulation
runs above do not validate SQLite, its native ARM64 build, the new protocol,
a real extraction model, or any changed voice behavior.

Task 28's health report has no lamp measurements. Its host gate, failure
fixtures and exact timing boundaries are in
[the host evidence](verification/memory-health-host-20261014/README.md) and
[Fourth's log](https://github.com/autonomous-ai/physical-ai/blob/lamp-fourth/os/docs/work-log-fourth.md). Flash contention during count scans,
long-lived bus filesystem stalls and the real Health unit remain for First.
