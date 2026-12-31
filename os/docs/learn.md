# pai-learn: what the lamp has learned about the people

`pai-learn` keeps short lists in plain sentences of what the lamp has learned about the people it
talks with. It reads the talk from `pai-memory`, asks a model, and gives the lists back to
`pai-memory` to keep. The list and the night use `conversation_open` in `world/state`.
`pai-world` keeps the conversation open through a call, an answer and a follow-up
([0.318](contract/0.318.md)). A radio or people talking among themselves can
keep making sound after it closes. Their words in `happened` play no part in scheduling.
The reader wakes on `world/state` or `gate/senses`. It waits for a valid world update at
startup and again if the last one becomes unreadable or expires (`WorldState::LASTS`).

What a person did just after one of the lamp's acts is told to the thinking itself, in order
(`pai-thought`); the notes this program made of it are gone (contract 0.181).

## Running it

The product unit `pai-learn.service` starts `pai-learn --bus-root /run/pai-bus
--second-config /etc/pai/voice/second.json` as root, with `pai.target`, after
`pai-world`. It runs as root, as `pai-thought` does, to read the voice's
private settings and key for the list's model, with `/etc/pai/voice` read-only
and the network allowed. Without `--second-config` it doesn't start. It reports on `diagnostics`
once a second as `learn`, with `received`, `unreadable` and `failing`, and it says that it stops
on purpose on SIGTERM. The virtual lamp starts it with `--learn FILE` (or `--learn scripted`, for a scene: the stream's scripted model), FILE
being a settings file for its model (`docs/second-voice.md`, "The configuration"), beside `--brain`, `--kit` and `--full`.

## The list

The PM's 23:28 point 4 on #12464: what the lamp has learned
about the people it talks with, as a short list of plain sentences. Who the person is, their
things, their days, and what they like and don't like from the lamp. Its whole contract is
"read what's new, write the list", so another engine (Mem0, for one) can take its place.

**On the lamp** (contract 0.100), a thread of its own
makes the list. Every 5 seconds it checks whether the conversation is closed.
It starts a round on the first eligible check and at most once every 5 minutes after that.
A check during a conversation leaves the round due.
- **One list for each known speaker.** Memory identifies the speaker even for a line stored with the room.
  The learner uses `said_by` to find personal ids and `said_after` with that id to read just their lines.
  No speaker means no list entry. Today's events stay in the journal. The old room list stays on disk.
- **What's new** starts after the last exchange processed for that speaker. The learner reads up to 6,400
  lines per round in groups of 100, each with its local time as `at` ("18:30 on Sunday 27 December
  2026"), and `now` the same way; the prompt asks for a day said in a line to be read from the day
  it was said (the M10 kit on #13165, 30 Dec). It compares the newest exchange id
  (`said_by` with `back: 0`) with each speaker's saved progress. It skips the model when
  there is nothing new. A failure for one person leaves the others free to update.
- **A conversation at a time** (a pause of over 5 min ends one; at most 40
  lines), since small pieces are learned better, oldest first, each asked with the list the one
  before made.
- **Every entry that still holds is carried over in its own words**, unless the talk changes what
  it says or it breaks a rule of the list; something new of the same kind (another trip) is an
  entry of its own and never takes an older one's place. Memory gives each entry a number on its
  page (`<!-- learned-through: N; entries: ... -->`, one an entry, in order): the newest exchange
  it can have anything of, which a forget goes by. It is no list of sources: two entries can have
  the same one, and an entry the model rewords takes the newest number given with that
  conversation, its last line's or a later one already on the list (the M10 kit on #13165, 30 Dec:
  a ticket bought took the place of a flight still ahead, and an entry reworded with nothing new
  took the next line's number).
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
- **A conversation the model never answers** is asked a line at a time after two
  rounds that got no further, so what else was said in it, a correction too, still
  gets to the list. A line with no list is passed over; behind three of them in a row, what
  is left of that conversation is too, so it holds up none of the talk after it. Both only
  once something later is answered (at most three conversations on end), so while the model
  is out of reach nothing is lost.
- **A forget** of one thing or everything that removed any talk takes off each person's list, in
  `pai-memory` itself, each entry whose number is that of the oldest exchange that went or later,
  and a list that lost one or had read that far is read again from its first line; the room's list
  goes whole, and without that number every list goes. One of a person removes theirs and the
  room's. Each moves
  the lists' one mark on. `pai-learn` takes
  the mark (`{op: "learned", begin: true}`) before it reads the talk and gives it
  back with the list, so memory refuses a list made across a forget
  (`forgotten`). A change of mark clears the in-memory cache. Surviving lists retain
  their own positions. Each removed list is rebuilt from its speaker's remaining history.
  Each round that made any is one journal line:
  the entry count, line count, how many of them were passed over and elapsed milliseconds.
- **Both readers** ask for the same `learned` page by id. The talker reads it for a known speaker or
  a sole known addressee when the lamp initiates a remark. The thinking reads it for a known person alone
  in view. A missing list stays absent. Neither reader falls back to the old room list or personal notes.

## The night

What a known person said on a day that is over is read once more, and what is worth keeping of it is written down: what they
told, what happened, what they do again and again, what is ahead of them, how they said they felt. Once their week is over it
gets a short chapter. `pai-memory` knows what is owed, gives the text of each job, and checks and keeps the answer; it has no
network, so `pai-learn` asks the model in between (`memory/night`, contract [0.295](contract/0.295.md)). What is kept, and by
which rules, is memory's: [memory-days.md](memory-days.md), "Nightly pass B" and "Weekly chapters".

- **When:** in the same quiet as the list, at any hour, while anything is owed. Memory is asked at the start and when the local
  day turns, so a restart loses nothing.
- **The days first**, the oldest first, then the weeks, for a week is written from its days. A week waits while one of its days
  couldn't be read yet.
- **A talk goes first.** The night checks that the conversation is closed before starting a job
  and again before handing the model’s answer to memory.
- **Only with the slide open.** While `gate/senses` says the slide is shut, or says nothing, no word of anybody's is sent. Shut
  while the model answers, the call is dropped and the job stays owed. A mute or sleep doesn't stop it: nothing is heard for it.
- **A failure** (no answer in time, or one that isn't a JSON object) keeps nothing. The job is asked once more that day, and
  then left until the next, so one bad day holds up no other.
- **The journal** has one line for each job: which kind, how many entries were kept and how many not, by memory's own short
  codes. Never whose, and never a word.
- **The model** is the list's, asked with no temperature of its own. The instructions are `crates/learn/src/night/prompt.rs`; the
  text goes as quoted data in the user's message.
- **To try one:** `tools/night-pages/night_pages.py` plays a night on the virtual lamp over a made-up month and writes down every
  entry beside the lines it rests on.

## What they left there

Contract [0.527](contract/0.527.md), `src/left.rs`. The lamp asked somebody something, and they went on to something else or
said that they'd rather not. Told of it as they came back, it asked again.

- **When:** right behind a round of the lists, whatever came of that, so between talks and at most once in 5 minutes. Before each question
  it looks whether a talk has opened, and leaves the rest for the next round.
- **What is asked:** each of a person's six newest exchanges, with what they said next in the same talk (at most 5 min on), once.
  They are read anew each round (`said_by` with `back: 6`, then `said_after`), since what they say after a round can be what
  leaves the last line there. After a restart they are asked once more, and nothing changes.
- **The question** is `crates/learn/src/left-there.md`, with four answers: `answered`, `later`, `left`, `none`. It goes to the thinking's
  model by the door, which thinks before it answers (`route::thinking_first`), and not to the lists' model. Only `left` is told to
  memory (`{op: "left_there"}`), which marks the exchange in the person's `last`.
- **No answer** holds up no other exchange. It is asked again in the next round, and told as before until then.
- **The journal** has how many were marked, never whose, and never a word.

## The engine off the lamp

The list's engine runs once, off the bus:

```sh
pai-learn list --second-config second.json [--model NAME] < new.json > list.json
```

**In (stdin, JSON, at most 4 MiB):**

```json
{"now": "23:40 on Wednesday 23 December 2026",
 "who": "Sam",
 "list": ["The person is called Sam."],
 "talk": [{"at": "21:10 on Wednesday 23 December 2026", "heard": "My dog is called Biscuit", "said": "What a lovely name!", "feeling": "happy"}],
 "notes": [{"at": "21:30 on Wednesday 23 December 2026", "text": "Sam leaned back and sighed", "feeling": "caring"}]}
```

Every field may be left out. Each request covers one speaker. `who` is their name from
the learned page reply, or `null` when memory has no name or omits the field. Every
`heard` line belongs to that speaker, even when it names somebody else. The speaker's
internal id stays on the lamp. Even without a display name, all the lines belong to
one speaker. A name in their story can refer to someone else. The list keeps relationships
and the speaker's own news. `list` holds strings. `talk` lines carry `heard` and `said`, and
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
