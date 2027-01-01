# Hearing and speaking

Software V3 splits the work of Software V2's `pai-voice` across three
services. Follow a question through the [voice path](voice-path.md), or
use the topics below to find where speech stopped.

```
 microphone 2 ─▶ pai-sound ── mic2/audio ─▶ pai-hear ── hearing/turn, hearing/line ─▶ pai-mind, pai-world, …
                  ▲     │                          │
     speaker ◀────┘     └── speaker/played ──┐     │ hearing/turn
                  ▲                          ▼     ▼
                  └───── speaker/play ───── pai-speak ◀── speak/say ── pai-act, pai-mind
                                  └─ voice/phrase, voice/line, voice/state, act/progress
```

Three things hold for all of them:

- **One job each.** `pai-hear` turns sound into words. `pai-speak` turns words into sound. `pai-sound` owns the hardware.
  None of them says whether a line was for the lamp, whether it is answered, or what is said.
- **One writer for each topic,** so any of them can be started, stopped and tested alone.
- **Separate hearing from the decision to answer.** `pai-mind` gives its decision on
  `call/verdict`. A detected voice alone does not establish that someone addressed the lamp.

## `pai-speak`: words into sound

It says what it is given, at once, stops when told, and tells what was heard.

| It reads | For |
|---|---|
| `speak/say` (it serves it; `pai-act` asks, and `pai-mind` with the words of a talk `pai-act` gave its turn; nobody else may) | The words: a line, a talk in pieces as they are written, with marks, or a recording by its file. What a skill, a paired computer, set-up, the eyes or the app has to say comes through `pai-act` |
| `gate/hold`, scope `speak` or `all` | The gate says no: it ends its words and takes none |
| `gate/may_say` | What it may say (0.367). `nothing`: a mute or a closed slide. `set`: put to sleep, only what a person set to sound at its time, an alarm, a timer, a reminder, and a warning. What was asked before `ends_before_us` ends (`shut`), whoever's words they are. For as long as it stands, all that is kept silent is so by `person`; without it, in a fault, by `pai-gate`; words the mind takes back for a "stop" or a "wait" are that person's too, when that is here before the gate's stop, and end there and then: nothing more of them sounds before the gate's stop is read (Nova 31 Dec, E2 k3#1); in a fault there is none, and what sounds goes to its end. It stands until the gate says otherwise, also for what is asked after it: a recording or a sound of its own never begins either |
| `act/request`, a stop, from `pai-gate` | Somebody said or pressed stop, or laid a hand on its head while it speaks: it ends its words |
| `hearing/turn` | Somebody begins a line: the connection to its voice is opened, and from then on it is silent, until it is known what the line was. A line without words was nothing, and it goes on |
| `call/verdict` | Whom that line was for. For the lamp: its words are over, and the mind answers; until that is heard it thinks. For somebody else: it goes on, and begins the sentence that was broken off once more ([0.476](contract/0.476.md)) A call that isn't settled holds what it was saying, in each part of a parted line. If the bus says that a verdict was lost before this one (`gap`), or that another mind sends it than before, it waits for none of those before: that may have been the last word on it. A mind that wasn't there before never heard a line that was over by then, so what stood still for one goes on as soon as the bus lists it, though nobody speaks any more. A word lost on the way is taken from `world/state`, where `pai-world` keeps it with the line (`happened`), once a second |
| `call/pause` | What the mind makes of a line at a pause in it. Is it for somebody else (`to_others`), a ready answer waits for that line no more, unless it turns out to be for the lamp after all |
| `mind/decision` | A line that gets no words: it thinks no longer |
| `speaker/played` | How much was really heard, and when, and how loud the next moments are (0.291) |
| `relay/near`, from `pai-cloud` alone | Where the relay has a nearer server for the voice (contract 0.309, below) |
| The kept voice and language (setup) | Whose voice it is. A change is taken at the next talk |

| It says | What |
|---|---|
| `speaker/play` | The sound, and "drop the rest" |
| `speak/say`'s feedback and result, `act/progress` with `kind: speech` | Each ask ends once: whole, or cut, by whom, and how much was heard |
| `voice/line` | A line said as written as it begins, a talk once it is over |
| `voice/phrase` | Where each marked phrase sounds, and that the words it is in are over. `of` is the line a talk answers. For a remark, and for a line said as written, it is the ask. `pai-act` holds each marked move and light by that name. An answer nobody heard tells neither |
| `voice/saying` | Each piece of its words before it sounds, and where it lies in the ask's sound, in the samples `speaker/played` counts (0.292). By it `pai-stop` and `pai-name` know the lamp's own "stop" and "Hey Lamp" |
| `voice/now` | Which line it is answering, from when that is settled as said to the lamp until its answer is over; whether that answer is still owed, stands still, and how far it was heard. On a change and once a second |
| `voice/state` | `listening`, `thinking`, `speaking` or `resting`. Listening: somebody says a line that is known to be for the lamp. Thinking: that line is over, and nobody has heard its answer yet. Whether anybody at all is heard is on `hearing/turn` |

**What a person set rings before its words** ([0.468](contract/0.468.md); `own_sound.rs`, `ring` of `speak/say`: `timer` or `wake_up`, asked by
`pai-mind` beside `rings`). The ring is the first part of the talk and has no words: what ends words ends it, it has no end
of its own on `act/progress`, and none of it counts as heard. The words are made into sound meanwhile. A timer, an alarm
and a reminder ring once, 0.8 s. A wake-up call begins at -42 dBFS and grows to the lamp's own sounds, -20, in half a
minute. Once somebody says a word in a line they began over it (`hearing/turn`) its words follow as the telling that sounds is over, and
if nobody does they follow at its end. Of what they heard some of already, only the rest is said, with no ring.
Another sound is another `telling` there.

**A ring alone:** `ring: timer` with `rings` and no words at all, from `pai-mind` alone, where words would go to somebody
else, as on the phone. It takes its turn and ends like a timer with words. Heard whole it is `did` with `heard: 0`, and
nothing was said, so there is no `voice/line`. A wake-up call never rings alone.

**A timer during a story** ([0.401](contract/0.401.md)). When a scheduled call has sound ready,
`pai-speak` lets the current sentence finish. The call's first block names the answer in
`speaker/play.before`. The player keeps the answer's sample position while the call sounds,
then continues the answer. Each ask reports its own words and ends once.
It is the same over the news of a job and a skill's line: what somebody set to sound at its time comes after the sentence,
and the rest follows. A remark of the lamp's own ends with that sentence (`outranked`): nobody waits for the rest of it.
Words that have that place keep it: people who talk into a story make its sentence long, and the time by which they were to begin
(`start_before_us`) counts from the break, not from the ask. On the lamp a timer was given up four times over so, 38 s long (27 Dec, #13006). A
timer lets in no other, and news only what was set, never other news.

**What ends its words:** a withdrawal by `pai-act`, the gate, or somebody who says something to the lamp over them, a "wait" too. Each
end names which. **What only silences them:** a noise, or a word to somebody else. After a noise it goes on from the sample where it stopped. After somebody's words (`hearing/turn`'s `words: true`) it begins the sentence that was broken off once more, as nobody has its first half in their ear any more ([0.476](contract/0.476.md)); between two sentences nothing is said twice. A remark of the lamp's own that words came into is over; a warning (`warns: true`) goes on. So it does through a line to the lamp, before it begins or into it, and through a "stop" they began to say, or a press they gave, before they had heard any of it: that was for the story. A "stop" in a line begun since, or a press then, ends it. One that is typed doesn't, as no turn tells when it was begun: they hear it to its end. While somebody has called in a line and it isn't settled whom it was for, it stays silent, also when that line was parted and a newer one has begun. It knows a noise at the first pause up to which no word was read (`hearing/turn`'s `words: false`), and stays with it while the noise goes on, until it has a word. **A sound
that may be a stop does neither** (`gate/hold`, `maybe_stop`; [0.403](contract/0.403.md)): most are its own words, and it goes on until the gate says that it was one. **What already stands still for a line stays still for it**, where that line is read with no word while the gate holds for such a sound: offline, a "stop" is a line with no word read. It waits for the mind's verdict on that line; a stop or a wait ends those words there, so none of them is heard after it, and any other verdict, or the hold lifting without one, lets them go on as before (E25, Kai 29 Dec). An answer that hadn't begun waits in the same
way, so nobody who only paused is talked over. For the lines of a voice that isn't the caller's (`hearing/turn`'s `goes_on`, [0.331](contract/0.331.md)) it doesn't wait, also
where that is known only in the middle of a line, and for none of them, however many it says before the first is judged. With no hearing or no mind there to say what a line was, it goes on.
**On the ReSpeaker Lite a line begun over its voice silences it only from its first word** (#13224, as #12941 does on the
second route). The Lite takes the lamp's own voice out on its chip, so what is left of that voice opens lines that hear no word: on lamp-9e5f
(Jerry, 31 Dec 14:34) one answer stood still 10.2 s in such lines, each settled with no word after 0.9 to 3.6 s. There such a line, open, over
and not yet judged, or one that may have called the lamp, lets the answer play on until `hearing/turn` says `words: true`; from that word
it stands still, is spoken over and is ended or goes on as above. A sound that may be a stop (`maybe_stop`) stands it still as ever, and a
stop ends it at once. `pai-speak` knows the Lite as `pai-sound` does, by its USB ids (2886:0019) at its start.
**On every other lamp the same holds of a line that is `faint`** (`hearing/turn`, [0.616](contract/0.616.md)): begun over the lamp's voice, and so far no
surer to be a person than what is left of that voice. Whoever speaks up in it, or says a word, is given way to at once.
**What it can't write down doesn't silence it:** where `/run` is full, no list, state or report of its own can be kept. It takes each line and says it all the same, also when
it begins anew then, tells its end to whoever listens, and writes its list as soon as there is room. A part that asks the list meanwhile finds an old one.
**What never does:** the line they answer. Words belong to their ask, not to a turn, so nothing around a line can hold
them or let them run out.

**What that waiting is for** (`quiet` in `desk.rs`). A ready answer waits for the newest line, also once that is over or only pauses, until it is known whom it was for. It looks like time lost: beside people who talk
on it held 30 of 67 answers for over half a second, and none of those lines was for the lamp. It was to go on 30 December, and was counted first (#13196):

| what waits | why |
|---|---|
| an answer nobody has heard yet | **whoever asked goes on.** Over a day of real people (29 December, 70 answers) it would have begun 21 sooner without the wait: 12 of these into the wrong words (the asker's own next ones, a line for the lamp, or a voice nobody could place), and 13 would have stood still again within two seconds. With "only beside what is known by then to be another's voice" it would have been none sooner, and for lines that are over alone 3 of 70 |
| words that somebody spoke into | they may have said "stop" or "no, wait", and that word comes only after the line |
| what rings at its time | whoever spoke may be in need, and is answered first |
| a remark of the lamp's own | it doesn't go into the talk of two people |

No played list shows the first row: in these nobody who asked goes on. So whoever takes the wait away counts a day of real people first. **What sets an answer free sooner** is a fact about that line, and no time: "to others", "goes on beside", "no word", or
that it leaves this answer alone.

**How a friend does it: not how long decides, but whose voice it is.** What is there today beside it (30 December, #13270):

| who talks while the answer is ready | a friend | the lamp |
|---|---|---|
| whoever asked goes on | waits, however long | the same |
| two others, to each other | answers at once, turned to the one who asked | waits until it is known that the line isn't for it. In the middle a line of others is told as that 2.2 s after its first message and lasts 2.4 s in our played lists, 3.0 and 4.3 s among people (29 December, 11 lines), so that it helps little |
| it can't tell | looks at the one who asked, so that they know, and takes the next breath | waits; its light shows that it thinks (`voice/state`). Whether it had turned to them first isn't counted |

So what is missing in the second row is knowing whose voice it is, sooner; a time after which it began anyway would run into the first.

**Talking over it** is speech that isn't the lamp's own. What the canceller leaves of the lamp's voice looks like a
person to a speech detector ([echo-evidence.md](echo-evidence.md)), so without that fact the lamp would cut itself off.
`pai-sound` compares the microphone with speaker playback. `pai-hear` uses the
`own` field on the audio blocks when deciding whether a line has begun.
When a person starts speaking, `pai-speak` pauses. The verdict on the line
determines whether to end the answer or resume it.

**One talk sounds at a time.** Which one is `pai-act`'s to say: it gives the voice's turn. A second ask while one
sounds is refused as `busy`, unless its asker said how long it may wait, as people's programs do today
(`expires_in_ms`). An answer says it too, by when it must begin (`start_before_us`), and goes before the lines that wait
with it: somebody who asked isn't left without one because a timer's line sounds just then. What waits begins when the
voice is free and nobody talks, and the asker is told `begun` and one end,
or that its own time ran out.

**What the lamp had to say of its own, and hadn't begun,** ends as somebody's line turns out to be for it, like an answer
it hadn't begun. The mind's ask says that it answers nobody (`answers: false`). Before 26 Dec it was said between the
line and its answer, which then waited for it: 15 of 180 answers on the test lamp, 1 to 11 s each. Its asker reads that
it wasn't heard. A line somebody is owed, a program's or what was looked up, is said once nobody talks, or after the answer.

**What a person set to sound at its time** (`rings`: a timer, a reminder) waits for whoever speaks and for the end of the
sentence that sounds, **and for no answer that hasn't begun:** neither is it refused while one is owed, nor thrown out as a
line turns out to be for the lamp. It goes before an answer that waits already, too, as somebody speaks. The answer is said
behind it, whole, and its time to begin counts from the end of what rings: two timers at once don't cost it. Until 30 December it waited for each answer that was on
its way, and with somebody talking all the while a timer came 21 s late.

**But whoever is in need is answered before anything rings** (contract 0.566): a settled verdict with `care`, whoever the line was
said to, ends what rings, also as it sounds, and until that answer is over nothing that rings is taken. That goes with what is
owed and with the answer itself, and has no memory of its own: a newer line said to the lamp takes its place, a stop ends it, and
behind an answer that was over before the verdict came nothing is owed. The mind offers what rings again behind it. What ends says `user_interrupted`, as by any line, and nothing here tells more. Where
that verdict is lost, `world/state` tells the line once a second, and `in_need_us` with it: what rings then ends as well.

**How an answer is cut** (`cut.rs`). Each piece is made into sound by itself, two at a time, and ends with its sentence, the first
too (#13228). Until 30 December the first ended behind its fourth word, to be heard sooner, and what came late behind it broke the
sentence. What isn't a whole sentence yet is held until it ends, or until its writer says that the words are whole for now
(`whole_so_far`, [0.554](contract/0.554.md)): it stops to look something up, and "Let me check the weather" is said to its end meanwhile.
Until 30 December "weather" waited for the find: 19 of 21 silences in the middle of a sentence, in 460 answers of one night on a real
lamp (#13196).

**A voice that breaks off within a sentence** ends the answer as failed. What had come of that sentence is still said, and what they
heard of it is told (`heard`, `voice/line`), so `pai-mind` says that the rest is lost, and not that it has no answer. A sentence that
broke off before its turn isn't said at all.
**A piece that comes late** leaves a pause, as the sentence before it has ended. A later sentence begins only once all its sound is here, or 2 s of it (`NEXT_LEAD`): its service sends it in bursts, and one begun on its first burst broke off inside a word while the rest came (#13224). The first words after a timer's or reminder's ring are such a later sentence too, so they may follow the ring after a breath. If the talk's writer is gone, its end
is told as failed.

**The relay's nearer server:** while `pai-cloud` names one, the lamp's own voice is asked there, in the same voice and
model. When a sentence can't begin there, the same voice makes it at the relay's own address, and nobody is told that
a voice was given up. One that breaks off in a sentence ends the answer there, as at any address (below), and what is asked next is made
at the relay's own. A server that failed is left alone until the relay has been asked again; a refusal of the ask
itself, such as a 429, is no failure of the server. A voice of the person's own never goes there
(`setting::with_nearer`).

**Asked too much at once** (429), a voice's service isn't given up. The sentence waits as long as the service says
(`retry-after`), or, where it doesn't say, until the other sentence that is being made there is done, and is then asked of
the same voice again. If it hasn't sounded in the time a first sound may take, counted from when it was first asked, the
next voice says this one sentence, and the one after it is asked of the first voice again. A sentence that comes meanwhile
waits behind nobody. At the relay's nearer server nobody waits: its own address is asked.

**What each sentence took** stands in the journal (`took.rs`), one line for each request as it is over, however it ends:
`pai-speak: 23 letters from elevenlabs: connected 0 ms, answered 180 ms, first sound 12 ms, whole 201 ms; 393 ms in all`.
Each part is counted from the end of the one before. `connected` is next to nothing on a connection that was kept, and the
opening of a new one otherwise. `nearer` and `again` say which address and which try, `never` that a part wasn't reached, and
why it ended stands before the parts (`Refused(503)`, `Busy(Some(2))`, `given up` where nobody waited for it any longer). No words, address
or key are in it.

### When there is no answer

A person never sits before a silent lamp. The words are the lamp's own few lines (`pai_msgs::trouble`, in its owner's
language), said once, as an answer to the line:

| What fails | Who says it | What |
|---|---|---|
| The model refuses, gives no answer in time, or fails before a word | `pai-mind` | "My thoughts are slow just now", or that it can't reach the internet, by `robot/online` |
| The same, and the lamp's account is signed out (`self.signed_out_since_us`, 0.343) | `pai-mind` | that it is, and that it has to be set up again in the app |
| The service's limit | `pai-mind` | that it is reached, and when it ends if the service says so |
| The model breaks off in its answer | `pai-mind` | the half sentence ends, then that it couldn't answer |
| The words can't be made into sound | `pai-mind`, once `act/progress` says `failed` | one of those same lines, whose sound `pai-speak` keeps |
| No mind is there | `pai-act` ([act.md](act.md#with-no-mind)) | one of those lines, to who called it |
| Words of self-harm, with any of these | the same two | the line with a place to turn, in place of all others |

**`pai-speak` keeps the sound of these lines** (`keep.rs`, `--kept DIR`), of the line with a place to turn, and of what set-up says
with no Wi-Fi or as the lamp goes off (`pai_msgs::setup_lines`). It makes them itself, in the lamp's voice and language, while nothing is said: as it starts, and whenever a voice has just said
something whole, if one is missing. An ask that comes ends the making. A part whose sound is kept in the voice that
speaks now sounds at once, with nobody asked. One kept in an older voice is used only when no voice can make it. An answer that
says it is words (JSON or text) is no sound, whatever its status and whichever the service: it is never heard or kept, and the next
voice speaks. A lamp
that has never reached its voice's service has none of them, and stays silent. A factory reset removes
them, as the voice may be a person's own.

**What is said word for word is said in the lamp's language** (`msgs/src/word_for_word.rs`). A skill, the body and the mind have such lines in English: turning off ("Please do not unplug yet."), the air that reads like smoke, a hand on its head, standing up for the first time, and what a timer or a reminder begins with when no model answers, the person's own words after it. **Each asks for it in the language that is set by then,** by the one table; whoever asks knows that it is such a line. `pai-speak` says what it is given: a model may write "Aw, thank you." too, to somebody who speaks English with a Vietnamese lamp. The whole lines and the two beginnings are kept as sound, as those above: with no internet a timer is still told by "Your timer is done.", if not by what it was for. The rest is told once the internet is back, and not before: `pai-mind` knows how much was heard.

### Voice and playback settings

`pai-speak` reads the [voice settings](../crates/speak/src/setting.rs) for
each request. The lamp's voice is available as a fallback when a personal
voice is configured. See [the chosen voice](chosen-voice.md) for the
difference between a voice and the lamp's character.

To check playback, compare the samples submitted on `speaker/play` with
the matching `speaker/played` reports. Generating sound does not prove it
reached the loudspeaker.

## `pai-hear`: sound into words

See [`pai-hear`](pai-hear.md) for the complete field list and for second readings.

| Source | Use |
|---|---|
| `mic2/audio` | Detect speech after echo cancellation. |
| `mic2/over_voice` | Recover a person's words while the lamp is speaking. |
| `gate/senses` | Check whether ordinary hearing is allowed. |
| `world/state` and `call/verdict` | Select the reader and decide when to ask for a second reading. |

| Report | Meaning |
|---|---|
| `hearing/turn` | Someone began speaking, paused or finished. |
| `hearing/line` | The words so far, the final line and any second reading. |
| `hearing/heard` | How far the listener has processed the sound. |

`--beside` redirects the turn and line to `hear2/turn` and `hear2/line` for comparisons.

## `pai-sound`: the hardware

`pai-sound` owns microphone 2, the speaker and the canceller between them, because the canceller needs both on
one clock. The crate `pai-audio` holds that already. Microphone 1 stays with `pai-ears`.

| It reads | It says |
|---|---|
| `speaker/play` | `mic2/audio`, with the header field `own`: whether the sound was the lamp's own (`EchoProcessor::whose`). "Not its own" is said only once the newest 60 ms have been looked for in what the speaker was given, at every delay: where the echo has just jumped, its own voice fits neither the old place nor the new one |
| `gate/senses` controls capture. A name-only grant is separate from ordinary listening. | `mic2/over_voice` keeps more of a person's words during playback for `pai-stop` and `pai-hear`. |
| | `speaker/played` |
| `volume/call` (it serves it: the volume is the hardware's) | |

It plays what it is given. It knows nothing of words, lines or talks, asks nobody's leave, and never decides whether
something may be said.

## The way to the speaker: two new topics

Both topics are private. Readers check the writer of each message.
`pai-speak.service` supplies `pai_msgs::SpeakerPlay` and `pai-sound.service`
returns `pai_msgs::SpeakerPlayed` ([contract 0.252](contract/0.252.md)).

**`speaker/play`**: event; `pai-speak` writes, `pai-sound` reads. Sound as the microphones' is sent (a header, a
line end, the samples), always 24 kHz, one channel, 16 bits, 20 ms a block. The header says:

| Field | |
|---|---|
| `of` | The ask whose sound it is |
| `from` | How many samples of that ask came before this block. For a block lost on the way silence of its length is played, so that all after it sounds at its time |
| `last` | Nothing more comes of it. With `from` it says how long the ask was, so a lost end is known too |
| `drop` | No sound with it: what is still in hand of `of` is not played, nor any block of it that arrives later. Without an `of`: everything. A `pai-speak` that starts says that first, until it is answered: one that died in a sentence left it without an end, and all that came after would wait behind it |

**`speaker/played`**: event, about every 20 ms while it sounds; `pai-sound` writes, `pai-speak` and `pai-hear` read, and whoever goes by
what is heard (the [list](programs/pai-sound.md)).

| Field | |
|---|---|
| `of` | The ask. Without one only as the answer to a drop of everything |
| `from`, `to` | Which of its samples these were |
| `start_us`, `end_us` | When they sounded, on the lamp's clock, from how much the card still had to play. When the sound leaves the loudspeaker has never been measured |
| `level` | How loud, 0 to 1, for the ring and the body |
| `coming` | How loud it goes on right after `end_us`, one level for each 20 ms, up to ten, as far as `pai-sound` has the sound in hand: a head needs a moment to get to a word. A `dropped` takes them back |
| `ended` | Once an ask is over: `whole` when every sample sounded, `dropped`, or `failed`, a gap included |

- **The amplifier is off while only silence is written** (#13268), on a board that can switch it, which is Hardware V2: it hisses
  while it is on, and the card's clock never stops. After half a second of silence with no sound in hand (two seconds the first time after a start) it is off, so also while the lamp sleeps or the
  slide is closed. The first sound switches it on and waits 80 ms, the amplifier's turn-on time as measured on a lamp; nothing of it is lost, and
  `speaker/played` tells the time it really sounds. It begins switched on: after a power-on its first switch-on takes the USB sound
  board away for a second, and so not at the first word. `lamp-amp-auto.service` holds the line until `pai-sound` starts and again
  once it stops, and names it in `/run/pai-amp-mute-line` (`PAI_AMP_MUTE_LINE`). Without that file no line is touched
- **Silence inside an ask is told in the journal too** (#13224), once it ends, in one line:
  `pai-sound: <ask> ended with silence in it: N ms never came, in K stretch(es), the first M ms in; N ms paused with
  nothing in hand, ...`. *Never came* is a stretch in the middle whose sound never arrived, a later one being there (the
  ask ends `failed`). *Paused* is silence while nothing more was in hand and the ask wasn't over: its sound came too late,
  or the voice stood still on purpose (somebody talked); `pai-speak`'s journal beside it says which. That one ends
  `whole`. Silence before an ask's first sample isn't counted, an ask without either leaves no line, and an ask that is
  dropped (somebody talked over it) leaves none either. The line is printed on the microphone's thread, never on the
  card's, where a slow journal would make a gap of its own. Until
  30 December only the running total of the first kind was kept (`speaker_lost_samples`), and the second nowhere.

- **A lost message can't keep the lamp talking.** Each piece goes once, as the bus says whether it arrived. What
  `speaker/played` told last holds for 200 ms, and it tells more all the while something sounds. Only once it holds no
  longer and the ask has no end, `pai-speak` says its newest (a piece, `last` or `drop`) again, and `pai-sound` answers each of them with `ended` again. An ask it
  knows nothing of, as after a start of its own, it ends as `failed`. When `pai-speak` starts, it says `drop` for
  everything first.

- **It is what was heard.** `voice/line`, `voice/phrase` and the words a cut answer got to all follow from it, and none is an
  estimate from when the words were written. Within a sentence the word it got to is reckoned from how long each takes.
- **`pai-speak` keeps the sound that is ahead,** and hands over only a little at a time, so that a stop has little to
  drop: 160 ms, of which at least 120 are really in hand, so that a busy moment makes no gap in a word. A drop takes that back too, and the card itself
  holds at most 40 ms.
- **Software V2 recordings** may use `voice/playout`. In Software V3, follow
  `speaker/played` by the ask ID in `of`.
- **Its own sounds with no words**, "hm?", "mmm?" out of a sleep and the breath it falls asleep with, are acts of the library (0.304):
  `pai-expression` asks for one as a hand taps the head, is about to put the lamp to sleep or wakes it, and `pai-act` has `pai-speak`
  make its sound (`sound`). They are no speech, and any words end them.
- **Other sounds** go the same way, through `pai-speak`: a recording, a paired computer's sound, the self-test's tone. A clip that a person asked for or set for a time, or a warning's, is as loud as its file; one a skill or a computer plays by itself is turned down to a sound of the lamp's own (`OwnSound::DBFS`), if it is louder. The lamp's recorded words (`--notices`) stay as they are.
  A skill's, a computer's and set-up's are asked of `pai-act` as a talk with `args.file`, and take the voice's turn as words do.

## What else the old voice does

> **Migration record, December 2026.** The tables and rollout order below
> preserve the plan for moving off `pai-voice`. “Today”, “not yet” and build
> numbers in this record refer to that work. Use the [Software V3 voice path](voice-path.md)
> for current services. In particular, `pai-gate` now serves `gate/mute`.

### Comparison with Software V2

The original comparison used these Software V2 settings.

| | Reference build |
|---|---|
| The service, the model, the voice and the speed | as in the voice's own settings on the lamp; the second model and the voice on the lamp (`pai-phonon`) when the first can't be reached |
| What is asked | one request a sentence, cut at the same places, with the act's own words in brackets (`[whispers]`), and the feeling that lasts (0.337). **Only English and Korean at ElevenLabs hear those brackets:** the other six languages are spoken by its faster model, which would read them out, so they are left away, as they are for `pai-phonon` |
| The sound | 24 kHz, one channel, 16 bits, twice as loud as it comes, clipped at full scale (`GAIN` in `net/tts.rs`) |
| Where a reply begins | the same amount of sound in hand first (`--playout-start-ms 350`) |

**How it is proved, without ears:** the same words go through the old and the new program, with a stand-in service that
answers with kept sound. The requests must be the same byte for byte, and so must the samples that reach the speaker.
The product owner hears it after that, not before.

### Migration plan by topic

| What | Where |
|---|---|
| Words of self-harm: the check (`care_line.rs`), `care` and `harm` on a line, `voice/care` | `pai-mind`, which has the same words. **There and tested before the old voice goes.** (Brain Loop) |
| `voice/mute`: the button, the head, the app and a paired computer mute the lamp and lift it | `gate/mute`, which is in the contract and not in the code. The askers move to it, and the kept record with them, so that a lamp muted today stays muted. (Quiet 2) |
| `voice/privacy`, `voice/camera_permit` | `gate/senses`, from `pai-gate.service` ([brain-v3-contract.md](brain-v3-contract.md)). `pai-bridge` changes the sender it trusts in the same build; until then it counts silence as closed |
| Lines nobody said aloud (typed, a touch, a paired computer): `attachments/arrived`, `devices/answer`; and `devices/ask` | Straight to `pai-mind`, with no voice between. (Builder 2b) Not yet what somebody writes in the app (`chat/in`, `chat/out`): below |
| `apps/triggers`, `apps/trigger`, `apps/took`, `apps/help`: a program's phrase, and how it is used | `pai-mind`: there, with the voice's part out (`start_app`, `app_help`, contract [0.303](contract/0.303.md), `third/program-phrases`) |
| `apps/context`, `apps/said`: a program's live line, what it said aloud | `pai-mind`, beside the programs' tools it has already |
| `speaker/audio`: a paired computer's sound | `pai-speak`, with its ask on the socket |
| `selftest/speaker/request`, `selftest/speaker` | `pai-speak` |
| `voice/now` | `pai-speak`, as the old voice did: which line of a person's is answered or owed an answer, from when it is settled that it was said to the lamp until that answer is over; and, while it stands still as somebody speaks, how much of it was heard ([0.405](contract/0.405.md)). `pai-mind` takes an answer for lost when nobody says so. By another `boot` on it `pai-act` knows that the voice began again |
| `voice/progress`, `voice/timing`, `voice/activity`, `voice/sound`, `voice/level`, `light/reached` | `pai-light` and `pai-expression`, from `hearing/turn`, `voice/state` and `speaker/played` |
| `voice/said`, `voice/sentence`, `voice/playout` | `voice/saying` and `speaker/played`: what is said, where, and how much of it was heard |
| `voice/heard` | Its readers read `hearing/line` (contract 0.290), and `pai-skills` tells it to the skills. For released programs `pai-bridge` makes the old message from it (the laptop team) |
| `voice/state`, `voice/line` | Stay, with today's fields, and all four words of `voice/state`: `pai-speak` knows both the line and its answer |
| `voice/turn` | Goes: `call/verdict` says whether a line was the lamp's, and its readers read that (contract 0.290) |
| `voice/exchange`, `voice/decision` | Go: they tell of the old brain. `mind/decision` tells of the new one |
| `voice/turn_record` | Goes: it is off on every lamp |
| `voice/turn_time` | Gone (26 Dec): no customer's lamp ever sent it, and none is to without a new yes |
| `voice/link` | Goes: each program says on `diagnostics` whether its own service answers. `pai-mind` goes by `robot/online` |
| `consent/state`, `voice/set` | `pai-setup settings`, which runs as root and keeps the files they are read from (moved, 26 Dec) |
| `room/state` | Goes: `pai-world` judges `world/state`'s `room` itself, from `hearing/line` and `call/verdict` (contract 0.290) |
| `memory/rules` | `pai-memory` |
| `reports/request` | `pai-act`, which writes it already |
| `account/state`, `update/status` | Read by `pai-mind`, which words what they tell |
| `skills/tools` | `pai-hear`, for the names that speech to text listens for |
| `ears/level` | `pai-hear`, which says how loud a line was over the room (`sound.over_room_db`), as long as the mind's question uses it |
| `name/step` | Goes: only the old voice's own judging needs it |

This table is from the pages of the programs ([programs](programs/README.md)); each reader is checked in the code before
its topic goes.

## When the old voice may go

This checklist records the state on 26 December at 19:30. Build 7 meant
`first/build-7-o`. Each row identified the first build with the change.

| What | Head | In | Who |
|---|---|---|---|
| Skills that fit the moment: water, stretching, the morning's agenda | `third/fits-7` `7c14e6f69e` | 7 | Builder 3 |
| What was set for a time: "every weekday at half past eight" | `playground-rooms/schedule-7g` `79d421d770` | 7 | Rooms 16 |
| "Make me a skill that …"; skills typed or uploaded in the app | `customize/skill-pages` `62caede552` | 7 | Customize |
| A skill's own words, like "movie time"; a program's phrase, its live line | `third/program-phrases` `f5a7ff37db` | 6-b | Builder 3 |
| Any skill on or off, by voice | `third/turn-skills` `ea3608221e` | 6-b | Builder 3 |
| The yes to what an installed skill may do | `welcome/skill-yes-7p` (0.385) | no | Welcome |
| Mail and calendar: reading them; "send it", "put it in my calendar" | `welcome/joined-7n-2` `22108b3a0e` | no | Builder 2b |
| "Go to sleep"; mute from the button, the head, the app or a computer; the slide puts it to sleep and wakes it | `quiet-2/slide-is-sleep` `6e68778049` over `quiet-2/gate-owns-it` | 7 | Quiet 2 |
| The night's work on its memory | `fd83542c4f` | 7 | Builder #2 |
| "Forget everything about me" | `stage/forget-me` `080ec3e4be` | 7 | Stage |
| The town set in the app | `13d56335e1` | 6-a | Look-up |
| Who the owner of a new lamp is | `welcome/set-up-by-7n-2` `e1ccc09eea` | no | Welcome |
| The yeses to camera and memory, and the settings | `bus/joined-5` `e5530bbb83` | 6-b | Bus |
| A hand on its head stops its talk | `hearing-dec-22/three-on-4m` `69c7133eb5` | 7 | Hearing |
| Its own words are no name and no "stop" | `hearing-dec-22/speak-starts` `525b5125bc` | 7 | Hearing |
| Drawing the ring, the eye that opens at a start, its two warnings, offline | `light/in-the-product` `62fa52780e` | 7 | Light |
| Its head and lights know that it listens or thinks | `light/on-trial-2` `dad6aa227b` | 7 | Light |
| What it says when something fails; `robot/online` | `brain-loop/never-silent-trial` `a89e9f07a2` | 7 | Brain Loop |
| What it needs when its body is stuck | `mirror/arena-help-seven` `854e343f6d` | no | Arena |
| What other programs have it say: setup, a computer, a skill | `mirror/one-door-6` `1d92c8a3f7` | 7 | Mirror PM |
| The same for the camera's promise, the app's page and its trial of a voice; the body asks for no line | `hearing-dec-22/their-lines-through-act` | 7 | Hearing, Bus |
| "Speak Spanish", "use another voice": hearing in that language | `90d900d20e` | 7 | Radio |
| "Hm?" to a tap, the sounds of falling asleep and waking | `touch/sound-acts-7-h` `d0875e6e6e` | 7 | Touch |
| "Shall I remember you?" | `welcome/joined-7n-2` `22108b3a0e` | no | Welcome |
| "I'm updating" | `tests-9674/for-build-7m` `91abd11276` | no | tests-9674 |
| An update waits for the end of a talk | `world/update-waits-for-the-talk` `3984ec33a4` | 7 | World, and Hearing in the swap |
| A paired computer's turn (`turn.start`) | `mirror/turn-on-build-7` `cb738be3dc` | 7 | Hear 2, Mirror PM |
| A person's own key for speech to text | `hear-2/own-key-over-6` `408401f7ae` | 7 | Hear 2 |
| The nearest server, in all three programs | `bench-m2/near-with-own-key` `ec38eb5b6e`, joined as `ef46be02d7` | 7 | Bench M2 |
| The self-test of the loudspeaker (`pai-selftest` → `pai-sound`) | `echo/speaker-check-in-sound` `d03ff5da1c` | 7 | Echo |
| The end-of-turn model's own place; the three programs and `pai-stop` in the product; the move from the old system | `hearing-dec-22/three-in-the-product` | 7 | Hearing |
| A `pai-speak` that dies in mid-sentence | `hearing-dec-22/speak-starts` `525b5125bc` | 7 | Hearing |
| "Stop" with no mind there; "wait" | `fourth/stop-over-6b` `e54cf02755` | 7 | Builder 4 |
| No program is given up on, and a missing one is told | `bus/joined-5` `e5530bbb83` | 6-b | Bus |
| Its own voice begins no line; the volume's folder | `hearing-dec-22/not-known-is-nobody` `468522361e` | 7 | Hearing |
| Every word whole; is there a person in the sound | `hear-2/three-on-6` `ed9c3631f6` | 7 | Hear 2, Sounds |
| A line is one voice's words: the radio beside somebody, a second person | `hear-2/hearing-on-7` `a352ee5cf9`; the radio: `radio/whose-words` | 7 | Hear 2, Radio |
| Who said a line (`who`, `face`, `faced`), so that nothing personal is kept while nobody is known | `world/for-build-7-b` `86f1cc37a8` | 7 | World |
| What people's own programs read: `voice/heard`, `voice/said`, `voice/mute`, `room/state`, the camera's picture | `blue/bridge-joined-2` | 7 | the laptop team |
| What people's own programs have it say | `blue/voice-say-7e` `46713df917` | 7 | the laptop team |
| The half hour after somebody said that they are in need: no greeting, no news, no words of a skill or a program that nobody asked for | `brain-loop/in-need-7g` `e5cb02ad84` | 7 | Brain Loop |
| "Forget everything about me" also takes the logs the lamp kept past a restart (`/var/lib/pai-journal`: setup's, the last two boots', a fault's last lines) | `stage/kept-logs` `83c5433420` | 7 | Stage |
| Those logs end an hour after the first talk, by setup's own record; the last lines of a hearing, a mind or a voice that failed are kept | `hearing-dec-22/logs-without-the-old-voice` | 7 | Hearing |
| A mute ends what sounds, whoever's words they are, and nothing begins; a microphone that can't hear is no writer | `hearing-dec-22/muted-before-it-sounds` `d940665537` | 7 | Hearing |
| The connection to its voice is open before the first words | `hearing-dec-22/voice-ready-early` `0036615509` | 7 | Hearing |
| The character somebody wrote for it in the app (`/etc/pai/setup/character`) | `mood-2/character-from-the-app` `c373e1a900` | 7 | Mood 2 |
| Which model and which agent it runs on, when asked | `stage/what-it-runs-on` `d246847af0` | 7 | Stage |
| How the air is, dust and all; that it has no air sensor, or can't feel the air now | `results/air` `3a7d03a551` (0.362) | 7 | the Playground's results |
| Which part of it is unwell, all of them, in words for people; that it can't get up by itself and what it needs: with the one door the body asks for no line, so nobody else says it | `bus/what-is-not-well-7` `c2c55eb492` | 7 | Bus |
| What it lately read or wrote in somebody's mail and calendar: it is the agent's work now, told with all other work (`tasks/progress`), until the lamp starts again | `welcome/joined-7n-2` `22108b3a0e` | no | Builder 2b |
| An answer doesn't wait 4 s for a line that was judged long ago: `pai-mind` looks for that verdict on `voice/turn`, which only the old voice says (`bus_door.rs`, `newer_line_pending`) | `brain-loop/knows-its-own-verdict` `958c531a08` | 7 | Brain Loop |
| Sixteen released names that only the old voice said (`voice/decision`, `exchange`, `turn`, `turn_record`, `turn_time`, `timing`, `sound`, `progress`, `activity`, `playout`, `privacy` and five more): each tells a program that nobody says it any more | `eighth/voice-names` `1e6af9881a`, with the deletion, not before and not after | no | the laptop team |
| The code itself: `pai-skills` built on 106 places of `os/crates/voice` | `customize/skills-no-voice` `3f455c5c2f` | 7 | Customize |
| The code itself: `pai-speak` and `pai-sound` compared themselves with it | `hearing-dec-22/asked-on-7` `bc357c4167` | 7 | Hearing |
| The code itself: `pai-memory` | `b2/memory-what-is-asked` `8e8badfe32` | 7 | Builder #2 |
| The code itself: `pai-control` and `pai-cloud` | `sounds/without-the-old-voice` `802b336d72` | 7 | Sounds |
| The code itself: `pai-sim`, and the sentences that still name it as something that runs | `mood-2/sim-without-the-old-voice` `6317a64b62` | 7 | Mood 2 |
| The code itself: `pai-voice-eval` | `echo/voice-eval-alone` `2f2920d103` | 7 | Echo |
| Retire [`pai-records`](records.md), its service and its hourly timer with `pai-voice`. Keep the file helpers `pai-settings` uses. Leave existing sessions in `/var/lib/pai/voice/sessions` untouched. | [Final removal](https://github.com/autonomous-ai/physical-ai/issues/12992#issuecomment-8099447935) | last of all | dev.sh |
| The code itself: `pai-update`, and the bundle for developers | `quiet-update-without-voice` `47f059b4cb`, `quiet-bundle-with-the-new-voice` `163b772bf7` | no | Quiet |
| Asking for the yes to what a skill from the store, an older one or a changed one may do, and having it written down | `welcome/skill-yes-7n-2` `c5f783f470` (0.385) | no | Welcome |
| How many skills were made, by voice and in the app, in the daily reports: `pai-cloud` asks for `counts`, and `pai-tasks` has no such answer (`reports/skills.rs`) | being written | no | Customize |
| Its fixed lines in the lamp's language, two of them about safety ("please do not unplug yet", "the air reads like smoke"): 11 of 43 have a new home, the others are in `voice/src/language.rs` alone | `mood-2/a-timer-with-no-internet` `cc3d574613` | no | Mood 2 |
| How a feeling sounds, in its sentence | `699c196a6f`, over 7-h | 7 | Mood 2, Hearing |
| Its account was signed out (`account/state`): a fact of the world, and one more reason in "never silent" | `world/signed-out-7` `d79f1e3c59` (0.343) | 7 | World, Brain Loop |
| "Keep the light on", as a rule of the room that `light-out` reads (`memory/rules`) | `f4cbac26a9` (0.263) | 7 | Builder #2 |
| The body keeps still beside somebody after words of self-harm: the talk asks `pai-act` for stillness, and nobody else gets the body meanwhile | `brain-loop/in-need-7g` `e5cb02ad84` | 7 | Brain Loop, Bus |
| How long its answers take, in the reports: `pai-cloud` works it out from `hearing/line` and `speaker/played` | none yet | last of all | Bus |
| A program's note doesn't cut the lamp's answer, and after "good night" it sleeps | `361e049f0c` | 7 | Quiet 2 |

**Before customers get the lamp**, decide how to ask the owner whether to delete old voice diagnostics. Keep them unless the owner explicitly agrees to delete them.

**How the last rows were found:** `os/tools/no-orphans/orphans.py`, run on this branch without the old voice's crate. 32 names then
have no reader or no writer. Most are in the rows above, or go with the old voice because their readers have another
source; the last rows but one are facts that nobody would have carried on.

**Looked at, and no loss** (Mood 2 and Touch, 26 December): who may claim the body as a person's ask (`MOST_BY_UNIT`) is a list nobody
reads, and a mood of the body comes from apps alone, through the bridge.

Not there yet: what somebody writes to it in the app (`chat/in`). Its switch is closed in the product ([messages.md](messages.md)), and it comes as a talk of its own in `pai-mind`, answered in the app and not aloud. Not coming back on purpose: an app's live line while it runs
("set 2 of 3", `apps/context`: the product refuses it, so no program can say one; a new feature on a later day), the daily count of what it cost, the fixed first walk through what it can do, the desk's height and
the water bottle, talks saved to the account, and the old checks of finished words.

## The order

1. This page is read.
2. The two topics, with their messages. Then `pai-speak` and `pai-sound` can be written at the same time, each against
   a stand-in of the other.
3. `pai-speak` against the stand-in, compared with the old voice as above. For that it serves the ask under a name of
   its own, `speak/say`.
4. `pai-sound` on the test lamp, alone, with the old voice stopped.
5. Long answers with nobody in the room, counted: the lamp never cuts itself off.
6. One program of a person's that does all it can do today (speaks, starts by its phrase, has a live line, is known
   by what it said, hears and sees) runs on the new parts. The laptop team writes it.
7. All three in the old one's place, on recordings of this week's nights, then on the lamp.
