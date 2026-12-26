# pai-learn: what the lamp has learned about the people

`pai-learn` keeps short lists in plain sentences of what the lamp has learned about the people it
talks with. It reads the talk from `pai-memory`, asks a model, and gives the lists back to
`pai-memory` to keep. Off `world/state`'s `happened`, the one list `pai-world` keeps of what just
happened, it takes one thing: that somebody was heard, so it can wait for a quiet.

What a person did just after one of the lamp's acts is told to the thinking itself, in order
(`pai-thought`); the notes this program made of it are gone (contract 0.181).

## Running it

The product unit `pai-learn.service` starts `pai-learn --bus-root /run/pai-bus
--second-config /etc/pai/voice/second.json` as root, with `pai.target`, after
`pai-world`. It runs as root, as `pai-thought` does, to read the voice's
private settings and key for the list's model, with `/etc/pai/voice` read-only
and the network allowed. Without `--second-config` it doesn't start. It reports on `diagnostics`
once a second as `learn`, with `received`, `unreadable` and `failing`, and it says that it stops
on purpose on SIGTERM. The virtual lamp doesn't start it: it has no model settings to give it.

## The list

The PM's 23:28 point 4 on #12464: what the lamp has learned
about the people it talks with, as a short list of plain sentences. Who the person is, their
things, their days, and what they like and don't like from the lamp. Its whole contract is
"read what's new, write the list", so another engine (Mem0, for one) can take its place.

**On the lamp** (contract 0.100), a thread of its own
makes the list. It runs after 60 s with no line heard (any `hearing/line`), at
most once every 5 minutes, and once at the start, so it never holds up a reply:
- **One list for each known speaker.** Memory identifies the speaker even for a line stored with the room.
  The learner uses `said_by` to find personal ids and `said_after` with that id to read just their lines.
  No speaker means no list entry. Today's events stay in the journal. The old room list stays on disk.
- **What's new** starts after the last exchange processed for that speaker. The learner reads up to 6,400
  lines per round in groups of 100, with local times. It compares the newest exchange id
  (`said_by` with `back: 0`) with each speaker's saved progress. It skips the model when
  there is nothing new. A failure for one person leaves the others free to update.
- **A conversation at a time** (a pause of over 5 min ends one; at most 40
  lines), since small pieces are learned better, oldest first, each asked with the list the one
  before made.
- **Resume after a restart.** Each successful batch sends `{op: "learned", from, person, list, through}`
  to `memory/remember`. Memory saves the list and its last exchange id (`through`) together.
  The next `memory/page` read for that person returns both from the same file. The learner
  passes that id to `said_after` even when the list has no facts. It starts with the first
  surviving line if the page is missing or predates saved progress. A crash before the
  replacement leaves the previous batch intact. A crash after it resumes at the first
  unread exchange, even if the acknowledgment was lost.
- **A failure** (memory not answering, no key, the model's refusal, no list in
  its answer or an entry that isn't text) leaves the list as it was and tries
  again 5 minutes later, said once in the journal until it changes. **An empty
  list never replaces one:** one bad answer must not empty it.
- **A conversation the model never answers** is passed over after two rounds
  that got no further, but only once a later one is answered (at most three in a
  round), so while the model is out of reach nothing is lost.
- **A forget** of one thing or everything that removed any talk
  removes every list in `pai-memory` itself, since it can't be told which entry
  came from what was forgotten; one of a person removes theirs and the room's. Each moves
  the lists' one mark on. `pai-learn` takes
  the mark (`{op: "learned", begin: true}`) before it reads the talk and gives it
  back with the list, so memory refuses a list made across a forget
  (`forgotten`). A change of mark clears the in-memory cache. Surviving lists retain
  their own positions. Each removed list is rebuilt from its speaker's remaining history.
  Each round that made any is one journal line:
  the entry count, line count and elapsed milliseconds.
- **Both readers** ask for the same `learned` page by id. The talker reads it for a known speaker or
  a sole known addressee when the lamp initiates a remark. The thinking reads it for a known person alone
  in view. A missing list stays absent. Neither reader falls back to the old room list or personal notes.

**Off the lamp**, the engine runs once, off the bus:

```sh
pai-learn list --second-config second.json [--model NAME] < new.json > list.json
```

**In (stdin, JSON, at most 4 MiB):**

```json
{"now": "Wed 23 Dec 2026 23:40",
 "who": "Sam",
 "list": ["The person is called Sam."],
 "talk": [{"at": "Wed 23 Dec 21:10", "heard": "My dog is called Biscuit", "said": "What a lovely name!", "feeling": "happy"}],
 "notes": [{"at": "Wed 23 Dec 21:30", "text": "Sam leaned back and sighed", "feeling": "caring"}]}
```

Every field may be left out. Each request covers one speaker. `who` is their name from
the learned page reply, or `null` when memory has no name or omits the field. Every
`heard` line belongs to that speaker, even when it names somebody else. The speaker's
internal id stays on the lamp. Even without a display name, all the lines belong to
one speaker. A name in their story can refer to someone else. The list keeps relationships
and the speaker's own news. The learner sees one side of a shared history. It keeps
names with actions even when the other party's identity or relationship is unknown.
Relative dates use the original line's `at` because the list carries no timestamps of its own.
`list` holds strings. `talk` lines carry `heard` and `said`, and
`notes` carry `text`. `at` and `feeling` are passed on as text when given, and any other field
is dropped. A line or note with no words is dropped. Each side is cut at 1,000 characters,
each kept entry at 200, and only the newest 200 lines and 200 notes are sent.

**Out (stdout, JSON):** `{"list": ["...", ...]}`. It holds at most 40 entries of at most 200
characters each, with empty and repeated entries dropped. When the model's answer holds no
such list, the status is 1, nothing is written, and the old list stands. Status 2 is the usage
line. One line on stderr gives how many entries came back, from which model, and how long it
took, never the words.

**The model** is asked as `pai-mind` asks its own, from the second route's settings file
(`docs/second-voice.md`, "The configuration"). On a lamp that's DeepSeek through the relay,
`deepseek-flash` unless the file's `deepseek_model` names another, with thinking off; a
`deepseek_base_url` in the file takes DeepSeek there instead. With neither, it's the file's
`llm_*` chat. `--model` overrides the name. It's asked at
temperature 0.2 with no tools, and its whole answer is waited for up to 120 s. The
instructions are `crates/learn/src/list-prompt.md`, sent as they are; the input goes as the
user's message, in the shape above.
