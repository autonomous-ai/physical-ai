# `pai-hear`: sound into words

In Software V3, `pai-sound` supplies microphone 2 and `pai-hear` publishes
the words. `pai-mind` decides whether the person was speaking to the lamp.
See [Hearing and speaking](hear-and-speak.md) for the interfaces and the
[voice path](voice-path.md) for the other programs.

## Its one job

It says that somebody began to speak, what they have said so far, and when they ended, with the words.

A line can end with no words. `pai-hear` reports that outcome too. It does
not decide who should answer or whether to stop the speaker.

## What it reads

| Topic | From | For |
|---|---|---|
| `mic2/audio` | `pai-sound` | Sound after echo cancellation. The `own` field tells whether the remaining sound is the lamp's own, somebody else's or unknown ([0.266](contract/0.266.md)). |
| `speaker/played` | `pai-sound` | until when the lamp itself sounded: that a voice beside the lamp's words can't be heard to pause in them (below), and whose voice isn't asked of such a line |
| `gate/senses` | `pai-gate` | shut, or not said for 1.5 s: it takes nothing in, ends its open line without words, and forgets the sound it holds |
| `call/verdict` | `pai-mind` | a line called, or a talk going on: which speech to text hears it (below); and that it has a second reading's words |
| `call/pause` | `pai-mind` | whether the person has finished (contract 0.249), and which words are theirs where others talk on (contract 0.331) |
| `world/state` | `pai-world` | whether a talk with the lamp is open: who hears the next line |
| `ears/level` | `pai-ears` | how loud a line was over the room's own quiet |
| `name/heard` | `pai-name` | something like the lamp's name in the open line: it is read again from its pause on, or at once if it pauses. In a line that was open already, somebody calls beside a voice that goes on (below) |
| `stop/heard` | `pai-stop` | a "stop" or "wait" over something of the lamp's: its sound is read by itself ([contract 0.356](contract/0.356.md)) |
| `mic2/over_voice` | `pai-sound` | what is said over the lamp's voice (below), and the sound such a word was heard in |
| `relay/near` | `pai-cloud` | where the relay has a nearer server for speech to text (contract 0.309, below) |
| `setup/language` | `pai-setup` | until the world has said it (below), the language the owner chose: every line from the next on is heard in it, with no new start, and in any but English by Nova alone ("How a line goes", 2). None chosen, or English: what the settings file names (`stt_language`), or English. A second one spoken in the home stands in the settings file for now (`stt_also`): a line that is read whole is then read in both side by side, and the surer reading, by the mean over its own words, is the line; at a tie the first. The other goes along as `other_reading` for whoever judges it, and words of self-harm count in either. A line nobody calls is read once, as ever |

**The world decides the language** (its part `me`, [0.593](contract/0.593.md)), also that none is chosen. The setting's own topic counts only for as long as the world knows no language: a program that begins has the topic's word at once, and the world's some tenths of a second later, at first perhaps without a language in it. While the world is silent the last language it said goes on, and what neither knows changes nothing: read as "none chosen", a home that speaks Vietnamese would get the English reader.

## What it says

| Topic | When |
|---|---|
| `hearing/turn` | each 100 ms while a line is open, and once as it ends. Speech that is the lamp's own opens none (below), so whoever a turn is of, it isn't the lamp |
| `hearing/line` | as it opens, each time its words so far grow, at a pause (`until_us`), once final, and once more when it was read again (below) |
| `hearing/heard` | each 100 ms, and at once when the line is another: up to which moment of the sound it is decided whose it was, and the line whose last message is still to come. With no line that is 0.3 s behind the sound, as a line takes along what was said just before it is noticed. On a mute, or when no more sound comes, it goes to the end of all there was. `pai-mind` settles by it a "stop" that nobody said |
| `world/missed` | as `pai-world` has begun anew: each line that was over and that it can't have heard, for it alone ([0.606](contract/0.606.md)). They are held until it has said two more `world/state`; while it is gone, 32 messages at most. A mute, the slide or a silent gate lets go of them, also when the lamp was asleep before; being put to sleep doesn't, as "good night" is one of them |
| `diagnostics` | that it runs, and what is wrong |

`--beside` is a comparison option. It redirects the turn and line to
`hear2/turn` and `hear2/line`. Use the ordinary topics above to follow an answer.

## Each field of a line

| Field | Source and meaning |
|---|---|
| `line`, `final`, `start_us`, `words`, `words_unknown`, `until_us` | `pai-hear` identifies the line, timestamps the sound and reports what it understood. |
| `person_sure` | `pai-hear` asks `pai-ears` how likely the sound is to be a person speaking. |
| `sound.for_ms`, `sound.heard_by`, `sound.early` | Duration and reader. `sound.early` means the whole-line reading returned no words, so the lamp used words heard while the person was still speaking. Some may be wrong or missing. |
| `sound.voice`, `sound.sure` | `pai-hear` asks `pai-same-voice` on `voices/whose` for a local voice number and the confidence of the match ([0.548](contract/0.548.md)). |
| `sound.finished` | At a pause, Smart Turn estimates from the voice alone how likely the speaker is to have finished ([0.546](contract/0.546.md)). |
| `sound.named` | `pai-hear` reads the part up to a possible name separately and reports whether it calls the lamp ([0.547](contract/0.547.md)). |
| `sound.over_room_db` | `pai-hear` uses `ears/level` to compare the loudest 100 ms with the room. The field is absent where the lamp itself spoke. |
| `called` | Read `pai-mind`'s `call/verdict` for the decision. The hearing line carries `called.open: false`. |
| `who`, `face`, `faced` | `pai-world` joins the line with the faces in view at that time. |
| `care`, `harm` | `pai-hear` checks with `pai-care`. `pai-mind` checks again when answering. |
| `cut_answer` | `pai-hear` sets this to false. Playback reports from `pai-speak` tell the mind what was interrupted. |
| `opened` | `computer` when a computer opened the turn through `hearing/open`, otherwise `person`. Typed lines and touch take their own paths. |

## How a line goes

1. **It begins** when the echo canceller's own speech detector hears somebody, and takes the 300 ms before along. It **goes on** only
   while Silero VAD hears speech as well (`crates/silero`, `models/speech/SOURCE.md`, which `pai-eyes` reads too): the first alone takes
   music, knocks and much of a crowd for a voice, and a line among many voices did not end. The price: of a soft voice from across a room
   more is cut in the middle (8211307798). Without Silero's file the first one decides alone.
   **While the lamp may be heard** (until 300 ms after its last sound) or the voice has an answer in hand (`voice/now`), a line begun by softer
   speech alone is told `faint` on `hearing/turn`, until six blocks in a row in it are surely speech ([0.616](contract/0.616.md), #13224):
   `pai-speak` no longer reads it: it plays on through any line begun over its voice until a word is heard, faint or not.
   The line itself is as any.
2. **Speech to text** gets the sound as it comes. The room's lines go to Parakeet, a talk's lines to Nova, from their
   first sound, on a connection kept open while the talk is (the product owner's split; `world/state`'s
   `conversation_open` as the line begins). A room's line that is called is read again whole by Nova (contract 0.265).
   **In a language that Parakeet can't read Nova hears the room's lines too,** as with a person's own key: told that it hears
   Vietnamese, Parakeet writes English nonsense. By its card it has French, Danish and Spanish, but nobody has counted
   them in a room: until then all but English go to Nova (`PARAKEET_READS` in `ear.rs`). A sleeping lamp still gives Nova nothing: there Parakeet looks for the lamp's name alone.
3. **At a pause** it asks speech to text for what it has, and says it with `until_us` once speech to text
   has listened as far as they spoke. An answer that stops short of that is asked for again: Nova is 0.5 to 1 s
   behind at times. If the next one goes no further, some of the sound never got there, and the line is read whole (6).
   The sound goes there in blocks of 10 ms, as it was heard. In the trial of 26 Dec the start of each line went as one
   message, of which Parakeet kept 0.12 s: "Hey Lamp" was lost, and no answer ever reached the end.
   If nobody speaks after that, these are the line's words, and nothing is asked for a second time.
4. **It ends** when the mind says the person has finished. When it says they haven't, no quiet ends the line, however
   long (but for words that the line won't have, below). While it says that it is asking (`asked`, [contract 0.377](contract/0.377.md)), the line waits for the
   answer: a model that takes a moment cuts nobody off. While it has said nothing at all, the line stays open for as long
   as it does at most by its sound (1.5 s). With no words, no mind, or a mind that can't say, how it sounded decides: Smart Turn, or the quiet alone.
   Whether there is a mind to ask, `pai-hear` sees by who reads its lines.
5. **Its words** are said on the final line as soon as they are there. **Each line stands for itself:** a
   later line never waits for an earlier one's words.
6. **The live reading failed:** the line's own sound, which `pai-hear` still has, is read whole in one request.
   For each such request the journal says how long the sound was and what it took, part by part: `connected` (a new connection each
   time, never one kept from before the break: with the internet gone a kept one takes the line and says nothing for 10 s, where a
   new one fails at once; E25 on Kai, 29 Dec), `sent`, `answered`, `read`, and all of it. One that nobody waited for any longer is `given up`; a part
   that was never over has no time.
   If that fails too, it is told with the words that were there before it broke off, marked `sound.early`, and with
   `words_unknown` if there were none. The next line opens a new connection.
   A line that waited for a connection being opened for it, which then failed to open in time, doesn't open another: it is
   read whole at once. On a link of 1.5 s each way a called line waited behind the opening made ahead of it and then
   tried its own: 10 s before it was read whole (sl1 on #13165, 30 Dec). A line that begins after such a failure opens anew.
   The request is made on a new connection: one kept from before the break can take the line and say nothing until it has
   stalled. If it fails there too, a reading of a called line that was begun at a pause and is still out is let go, so nobody
   waits for it; one that has answered is kept.

**The journal has one line for every line heard,** written when it is over for good: its id, how it ended (`read live`,
`read whole`, `broke off`, `not read`, `cut short` where somebody else went on in it, or `shut before it was read`), and then
numbers, never a word of it: which reader had it, how many words, and how sure that reader was of them on average and of the
word it was least sure of, each from 0 to 1, or `not said` where no such number came. An empty one has 0 words. Of a line whose
words a sleeping lamp keeps to itself it says how it ended and no number, save for the line at which the sound of its name
had opened the ears: of that one, and of the piece up to the name, it says how long the sound was and how far before the
name it begins, how many words, whether a greeting opens them, and whether they were read in time or the piece never came.
Never a word; it stays in the lamp's journal. A second reading of a line adds none. How it ended is the reader's own, also
where a sleeping lamp withholds what it read: a line that was read, of which nobody can say whether the name was in it, ends
`read live, its name not known`. Only entries that say one of the six ways of ending count lines: others begin with `line …:`
too and say something else.

**Beside it, of a line read live by a lamp that's awake: `nothing read so far`.** What came with no word in it before the
line's first word, by itself and not asked for at a pause, of the reading at the pauses and of the one in one piece: how
many, or `not there` of one the line didn't have as it began, and of the first eleven and the last how much of the line's
sound there was as it came and how far it had listened, in seconds (`1.00/0.90`, with a `p` behind it if they paused just
then), then how much sound there was at the first word and where in it that word begins (`first word 2.60 from 2.10`, `from
-` where the reader doesn't say), and where the line's last speech ended. *It's for a count: whether the voice can be told
"listened up to here, and no word" while a sound still goes on (#13196, 30 Dec 2026). Nothing goes by it.*

**The relay's nearer server** (`relay/near`, contract [0.309](contract/0.309.md)): while `pai-cloud` names one, the
connection for the next line is opened there, ahead of the line, and a line read whole goes there too. It has 5 s to
open, and as long for the words of a whole line; else the relay's own address is asked. One that breaks in a line, or
doesn't tell its last words, is a live reading that failed, as in 6. Each time it is left alone until the relay has
been asked again. What a sleeping lamp keeps from the better reader is no failure: nobody was asked. Only the relay's own address gives way to it, never one the settings pin elsewhere. How a program
reads `relay/near` and leaves a server that failed is one piece for all three that use it (`pai_ipc::near`).

## Asleep

Its name, heard at `NameHeard::OPENS_EARS` or more, opens a sleeping lamp's ears (`gate/senses`, `like_its_name`, [0.543](contract/0.543.md)). What was said until then
comes from `pai-name` (`hearing/its_name`, [asleep.rs](../crates/hear/src/asleep.rs)) and is heard first; the microphone's sound waits for
it, for 1 s at most. So "Hey Lamp" alone is a line, too. **Until a line was for the lamp, only the room's own reader hears it,** which is a
server of ours and not on the lamp; so no sound less like its name opens the ears. The lock against the better reader is
in the one place where a line goes out to be read whole (`Whole::stays_here`), and no connection to the better reader is chosen. After a
settled "for the lamp" that is no stop, the line is read again as any. So is one that has only the words of the piece up to the name: what they said behind it is in the better reading. And so is one that the quick reader couldn't read, or not in time (`words_unknown`, `sound.heard_by: parakeet`): asleep the better one never had it, so nobody has given it up, and `pai-mind` answers only once that one has told. **And no word of a line is told to anybody unless its name was in
it,** written by that reader in the line, or in the piece up to the name read by itself (`Slept::up_to_the_name`, `Asleep::may_tell`): neither the judge, who asks a model, nor the memory gets what people say near
a sleeping lamp. Such a line is over without its words, and its turn says that it had some, unlike a "Lamp?" that no reader could write. What wasn't read in time, of the line or of the piece, is told as not known (`words_unknown`), and a line with no words of its own has those of the piece. If it ends while one before it, that had the name, is still being judged ("Hey
Lamp.", a breath, "what time is it?"), its end waits for that verdict: for the lamp, and it is told whole; for others, and no word of it is.

**Awake** the same piece is read at each sound of its name, however sure, and a call in it goes with the line (`sound.named`,
[0.547](contract/0.547.md)).

## Called beside a radio, or while others talk

Then the line is open since before the call and grows quiet for nobody, so no pause ends what the caller says (contract
[0.331](contract/0.331.md)).

1. **`name/heard` while somebody is already speaking.** The room reader had words before the call,
   even if still tentative, or there was speech before the name's first sign that no reader could write,
   or the voice beside a previous caller is still going. The age of the line
   says nothing about who called. Nova hears the whole line with the time of each word
   ([since_name.rs](../crates/hear/src/since_name.rs)).
   *What was said until then is read as one recording, and what comes from then on live.* Asked as the name is said, the two meet
   just before its "Hey" and run at the same time, so that the call is heard in one piece and only somebody else's word can be cut. Asked
   later, they meet at the end of that recording, with its last word if the end may have cut it in two. A live reader works through sound given to it at once hardly faster than it was spoken, so in a line that is
   half a minute old it would begin half a minute behind. **If that reading is not heard,** it is begun once more at once,
   and no oftener: a radio gives no pause to wait for. If that one isn't heard either, it begins again at the next pause of
   which the mind says that it isn't the end, or that others follow. Until 29 December only the second did, and a call into
   talk that was under way already isn't told so: nobody was asked any more, until all of them were silent.
2. **The mind is asked whose words they are** (`hearing/line` with `since_name`), one question at
   a time. Words that come while it is asked are asked about with its answer, though nothing comes after them. It sees the words before and after the name, the name's approximate position and
   whatever is known of the first and latest voice compared to the caller's ([0.412](contract/0.412.md)).
   **Where nobody can read the others,** no words follow the caller's. Then they are cut out once the mind says that they have finished
   and somebody has spoken behind them for longer than the longest word of the line, with Nova listening and no word heard.
3. **The mind gives both ends** (`call/pause` with `theirs`). Hearing cuts the same timed words
   there ([called_beside.rs](../crates/hear/src/ear/called_beside.rs)), even without a voice match.
   A whole ordinary reading, including at a pause, carries `words_before_name` when the reader
   placed words before the call. The call's own greeting is none of them, however slowly it is said, and the name counts from its first sign (`hearing`), not from where the ear was sure. A later transcript can establish that fact too.
   The mark speaks of the words it stands beside: when the last reading has its own word times and nothing in front of
   the name any more, it isn't there.
4. **What goes on** is told as `goes_on` until it ends. An answer doesn't wait for it. Quiet of that voice
   counts only from the lamp's own last sound on: the canceller takes a softer one out with the lamp's.

**A "middle" about words that the line won't have.** The lines of a talk are heard twice at the same time: in pieces, asked at each
pause, for whoever needs words there, and in one piece, asked once at the end, whose words are the line's if they went on after a
pause. Where nobody speaks again after a pause, the words are those of that pause: what a reader that says no times has behind it, it made of a
noise. A noise can have a word in the pieces and none in one piece. Then the judge may say "in the middle" again and again of
words that will be gone (13 times in 7 s on the lamp, 27 Dec, and an answer stood still for it). So after its "no" the line is
held no longer once the reading in one piece has listened up to their last speech and never had a word, not even one that went
again: how it sounded decides, as where there are no words. A reader that isn't there yet says nothing of it, and the line is held
as before. So is a line that is called, also if the call is known only after that: its words are the whole reading's. A room's lines are heard once, so there it is as it was.
`hearing/turn` says `words: false` of such a line in that very pause, so that nobody else waits for it either: an answer that was
ready had stood still for one for up to 7.6 s (28 Dec). When it goes on, that isn't known again, and a call takes it back.

**Whose voice it is takes a moment to say,** and they speak on meanwhile. So a comparison goes to the mind with the words it was
made in (`name_in_line.after_words`, [contract 0.495](contract/0.495.md)), and the mind tells its model that nobody knows yet whose voice the words after those
are in. Said of "the latest voice", it made a radio's or a guest's first word behind the caller's the caller's own. An answer about
a call before this one counts for nothing.

**Somebody else begins a line while an answer is owed.** Until it is known who that is, the answer waits: it may be whoever asked,
who only paused. Its voice is known after 1.8 s of it. Where it has another number than the line that is answered (`voice/now`), and neither
may have the other's voice in it, too (`beside`, [contract 0.532](contract/0.532.md)), it is told as `goes_on` ([0.531](contract/0.531.md)): the answer needn't wait until a radio or the other lamp in the room is through. It is judged when it is over, as ever.
Nothing is told where one of the two has no number, or where nobody has said who else is in it: a caller who goes on beside a television has
its number. The number is of who spoke first in a line, so the answered one counts as the caller's only if
their call opened it or no more was said in it. The other is asked about once too: one that somebody else begins and the caller goes on in
is another's to its end. `began_after` tells it from a radio that was there before: a yes waits for it, as a no may be in it. Once they call the lamp in it, once nobody is owed an answer, or once the voices are
known better (`voices`), it is a line like any, and the answer waits for it again.

**A voice that begins only after the call** is not there to be known as the name is heard. The words show it: at each pause
the mind says whether they have finished, and also when somebody else has spoken on after them (`others_follow`, contract
[0.450](contract/0.450.md)). From then on it goes as above, also when the voice has spoken on before that answer came. Where
one person speaks alone, nothing more is heard or asked.

The mind says that only of a line which is the lamp's, so it holds without a name that was heard, too: a line stood open for 47 s for
want of one (29 Dec). The name's place is then where it stands in the words, as a reader wrote it; one that is heard later in the line takes
its place. Where it is in neither, nothing says where the caller began, and nothing is cut out: asked without a name, the model had 5 of 40
requests right (#13122). Known to be for somebody else after all (`to_others`), such a line is left whole.

Whose words are whose needn't be asked where the caller had paused before the others began: the mind then says `yes` for that earlier pause, and
the line is over there, with what was heard up to it (0.450). That holds only of a line that opens with the call. What the caller says behind that
pause, before the others, goes with the others' words.

**"They're done" that comes late counts all the same.** The mind takes about a second over it, and among others somebody has often begun to speak by
then. The line is over at the pause it was asked about, with the words told there, and what was said since is a line of its own: just as if the word
had come in the pause. Until 1 January such a word was let go, and 7 of 20 requests stood open for as long as the others talked (#13392). Who asked and goes
on themselves has a second line by it, as they do behind a word in time. It holds of the newest pause alone; and not of a line in which the lamp was called
out of others' talk, as there it isn't known where the caller's words begin.

**Called more than once in one line,** each call is cut out in its turn, the first one first. If by words that reach past the
next call the first one asked for nothing whole, the next one is asked about.

What somebody asks after that without the name, while the other voice talks on, stands in that voice's line.

## The lamp's own voice

The canceller leaves scraps of it in the sound, and the detector hears them as speech. A block that `pai-sound` says is
the lamp's own counts as none: it begins no line and keeps none open, and nothing else changes. While the lamp speaks and
the canceller hasn't lined up the speaker with the microphone yet, nobody knows whose the sound is. Then nobody knows that
a person spoke: such sound begins no line, and only keeps one open that a person began.

A lamp that speaks so quietly that its own microphone doesn't hear it is never lined up. That is known as well: once it
has spoken for one to two seconds, every delay has been tried and its voice explains the microphone's sound at none
(`EchoObserver::unheard`). Then what is heard isn't the lamp's, and a person who speaks begins a line as ever.

Counted on the test lamp's own recordings (25 December, `mic2`, the lamp telling a story for 204 s):

| | Without it | With it |
|---|---:|---:|
| Nobody else in the room: lines | 30 | 3 |
| Somebody speaks over it, 90 sentences: lines at no sentence | 22 | 1 |
| Sentences with a line at them | 73 | 63 |
| Of those, about how many by chance (the first recording has a line at that time too) | 35 | 4 |

And what "not known begins no line" does, on the same three recordings (`lines_of`, 26 December):

| | Before | Now |
|---|---:|---:|
| 32 answers of about 8 s, each as the first after a start, nobody else in the room: how many open a line | 8 | 6 |
| Of those lines, 150 ms and longer | 5 | 2 |
| Somebody speaks over it, 90 sentences: how many have a line at them | 63 | 59 |
| "Yes", "no", "stop" and "okay" by six voices, begun with its last word: how many of 24 have a line. From 0.1 s after it all have one | 24 | 24 |
| It speaks unheard, 19 minutes of people beside it: of their 71 lines of 0.6 s and longer, how many are found | 71 | 70 |

**Who speaks up over it keeps their first words.** At first they count as the lamp's own, so their line opens late: of 320 words over its voice 137 had
lost their beginning, and "For potato." was read for "How long for a potato?", which the mind rightly took for half a sentence and waited 3 to 5 s (1 January).
When a line begins stays as above. But one that begins where the lamp has just sounded is read from where speech began in `mic2/over_voice`, where
a person over its voice is kept: as far back as nobody paused for 0.2 s, and as that sound is held, 3 s. It is dated as any line, by its first speech in
`mic2/audio`. In a quiet room nothing changes.

**A "stop" over its voice** is taken out of `mic2/audio` with the lamp, so no line has it. `pai-stop` hears it in
`mic2/over_voice`. The sound it was heard in is read whole by Nova, for that word alone, and by the room's own reader at
the same time, which has it some 1.5 s sooner: its words go first (`first`), Nova's follow, both on `hearing/word`:
no line begins by it. Beginning lines by that sound isn't the way: it found 3 more of 40 "stop"s at volume 71, and the
lamp opened 10 lines in five minutes for its own voice, not 5 (26 Dec). It is read so also while a line is open: beside a
radio that one can go on for minutes.

## One microphone

A line's words and its times come from microphone 2 on the voice board, in the head. The one in the base (`mic1/audio`) isn't
read.

- **When somebody speaks** is told from `mic2/audio`, where the lamp's own voice is taken out. Without it no line opens.
- **What they say is read from `mic2/over_voice`.** The lamp's voice is taken out of `mic2/audio` so thoroughly that a person over
  it goes too, in holes of up to 0.6 s: of 824 words that people read over its story 200 were understood from there, and 380 from
  `mic2/over_voice` (Whisper, 26 Dec, real voices laid over the lamp's own recording). Both are cut from the same block and say
  the same time. Where one is lost, `mic2/audio`'s stands in.
- **Why not the base's:** it has much noise of its own. On 26 December 44 played lines rose 8 to 18 dB over it, and 60 to 67 in
  the head. For half a day a line out of the quiet was read from the base if that one heard anybody at all, on a count of loud
  calls. So a softer voice was read out of the noise: 6 dB softer a fifth of the words were wrong there and one in a hundred in the
  head, 14 dB softer more than half and still one in a hundred (Whisper, 18 lines, each microphone's own quiet under them).

## The second reading, and how the mind gets it

`pai-hear` sends both readings on `hearing/line` with the same line ID.
Read `again` to see which words count.

| The final line says | It means |
|---|---|
| no `again` | these are the words. Nothing follows |
| `again: coming` | the line was called and is being read again. These are the first reading's words, if it had any; with `words_unknown` it couldn't read it |
| `again: better` | the same line once more, with the second reading's words, which count |
| `again: none` | the same line once more, with no words: it was read whole and that reader found none. What the first one had written stands in `first_words` ([0.577](contract/0.577.md)): with a click it is a word made of nothing, and it can be fifty words of somebody who spoke for 20 s. Nobody knows which of the two is right, so they aren't the line's words, and whoever reads the line judges |
| `again: not_read` | the same line once more, with the first words: the second reading failed, so they are all there is. With `words_unknown` there were none, and nobody knows what was said |

- **Every `coming` has one of the last three.** So the mind waits for a message, not for a time.
- **It can't be lost for good:** an event may be ([bus.md](bus.md)), so `pai-hear` says how it went again every
  100 ms, by itself, long after the line and its turn have ended and whether or not anybody speaks again, until the
  mind's `call/verdict` on that line says `again: had`, as `pai-speak` does with `drop`.
  If `pai-hear` itself goes, the bus says that its writer is gone, and the mind answers the words it has.
- **A line called after it was final** is said again with `coming`, then with how it went.
- **A line called before it is over** (by its name, say) is read again from its pause on, beside the mind's question
  whether they have finished. If they go on, that reading is let go and the next pause begins another. Once it is there
  and they still pause, the open line comes again with it, for the same `until_us` ([contract 0.361](contract/0.361.md)),
  so that an answer is begun on the words that count.
- **A line heard by the better reader from the start** has two connections. One is asked for its words at every pause, and so
  settles them piece by piece: "Get me. I scream." The other hears the line in one piece, settles by itself in the quiet,
  and its words are the line's. Once it has all they said by a pause, and has other words than the pieces, the open line comes
  again with them in the same way, called or not ([contract 0.516](contract/0.516.md)). So whoever judges whether they have finished goes by the words
  the line will have: of 296 lines with a pause inside, 205 had other words at their end than were judged at the last
  pause, and one whole request stood for 10 s as unfinished (the lamp, 28 Dec). Nothing more is asked of anybody for it.
- **A sure opening name** belongs to the recording, including the whole reread. A line that already says
  Lamp stands. Otherwise the same reader of opening addresses as in the judge replaces just the name.
  When the whole greeting was written as one word, the word needs its own punctuation and agreement
  from the recording. Either the next word starts after the sound of the name, or, for untimed Parakeet,
  Nova hears that same next word first from there. A later match never cuts words off a request.
  No answer waits for that reading. A name beside somebody else's voice still takes the separate path above.
- **A sound like the name** (`name/heard`, however unsure) begins the second reading at the line's pause too. It calls
  nothing and is told to nobody: it is there without waiting if something calls the line.
- **So does a line whose words so far seem to be for the lamp** (`seems_for_it` on `call/verdict`, [0.399](contract/0.399.md)), while they are
  still being said. Without it, whoever spoke to the lamp without its name waited 1.35 s for that reading alone, as it began only once the
  line was over and known for the lamp's (30 lines, 30 Dec, #13331). Said again without it, as they are somebody else's after all, what
  is still being read is let go, and no pause begins another. A sleeping lamp gives it to nobody, as ever.
- **Called in the middle of a pause** (the first words have to say it, as the name wasn't sure by its sound), the line is
  read again from that moment on, not once it is over. Better words that are there already are told at once.
- **The better reader doesn't listen live from the name on.** It would be given a second and more in one burst, and works
  through that hardly faster than it was spoken: its last words came 0.84 s after the person's, or 0.59 s when asked twice
  (hear-m2, 24 Dec). The whole line in one request at the pause is there after about 0.7 s, with no connection to open.
- **Whether to wait is the mind's to say:** it has the first words at once, and can begin to think with them.
- **Acknowledgement.** `pai-mind` returns `again: had` on `call/verdict` once it has
  handed off the settled line for an answer. A mind that started later can use the better words.
- **Said again is not said twice:** the line and its verdict come more than once. `pai-mind` answers the line once.
  `pai-world`, `pai-tasks`, `pai-act` and the thinking pass over a verdict with `again`: it tells of an older call.
  The thinking tells its model nothing of `again` but where the better reader found no word: then it tells the first one's, and that it was so ([0.577](contract/0.577.md)); and `pai-memory` opens no older line by it.
  World counts nobody as speaking, `pai-tasks` dates no "yes" later, and words of harm are answered once. A forget
  since the line lets go of its better words too.
- **`pai-hear` stopped before a reading was over:** it shows itself on `hearing/line` between lines too, so
  `pai-mind` sees that who wrote `coming` is gone. The line is then answered by its first words, as with `not_read`.

**The words speech to text is told to listen for** are "Lamp" and "Hey Lamp" alone. With the 44 names of its acts
beside them it wrote "Hey Lamp" right in 1 of 11 calls as a lamp heard them, without them in 7, and the acts' own words
came out nearly as well (the PM's count, 26 Dec).

**Does a person speak in it?** The detector that begins a line hears the lamp's own motors as speech now and then, and
speech to text makes words of them. `pai-ears` has a sound model that knows a person from a motor, so at each pause
`pai-hear` hands it the line's own sound (`ears/somebody`, contract 0.306). What it answers goes with the line as
`person_sure`, 0 to 100, at the pause and on the final line, and the mind tells it to the model that judges whom the
line was for. `pai-hear` compares it with nothing and drops nothing. No words wait for it: a line whose answer isn't
there yet goes without. Counted by Sounds on one lamp's recordings of a morning (26 Dec), the surest second of a whole
line: 52 lines of a person 95 or more, 15 lines of the motors 37 or less. The lamp's own voice is a voice too, and isn't
told apart by this.

**Whose voice is it?** As soon as 1.8 s of a line are spoken, or at its pause if it is shorter, `pai-hear` hands its start to
`pai-same-voice` (`voices/whose`, [contract 0.332](contract/0.332.md)), once for each line. That program makes a print of the
voice and says which of those heard lately it is, by a passing number, never who somebody is. The number goes with the line's
`sound`, at a pause and at its end, and no words wait for it. With the second line of a voice it is known whose the first one was,
and `voices` on the next line says so ([contract 0.512](contract/0.512.md)). A line with less than 1.2 s of speech, and at
least 0.5 s, has the number only of a voice that is known already; where that comes
after its pause has been told, it goes with the next line and changes nothing of this one. A shorter one has none, and neither has one the lamp itself sounded in. So the judge is told "voice A" and "voice B" where nobody was seen speaking.

**A paired computer opens a line** (`hearing/open`, [contract 0.316](contract/0.316.md)): whoever speaks next speaks to
the lamp, without its name. `pai-hear` hears as always and says that line with `opened: computer`; `pai-control`, which
asked, is told the line's id, or that nobody spoke in the time it gave.

**A person's own key for Deepgram** ([own-keys.md](own-keys.md)): all their speech goes to Deepgram with it, the room's
lines too, and none to the relay or its nearer server. Deepgram has no Parakeet, so its Nova hears the room as well.

**The sound after a mute.** The live connection is cut, and what still waited to go out is thrown away, in the program and
in the system's own buffer. A line that was over before the mute and is being read whole at that moment is given up too, but
what the system had already taken of that one request may still go out.

## Where to look in the code

| Part | Source |
|---|---|
| Speech detection | [`speech.rs`](../crates/hear/src/speech.rs) uses `sonora-agc2` and, when its model is available, Silero VAD. |
| End of turn | [Turn handling](../crates/hear/src/turn.rs), `pai-turn-end-wire` and the `pai-turn-end` worker |
| Streaming and whole-line recognition | [Stream](../crates/hear/src/stream.rs) and [whole line](../crates/hear/src/whole.rs) |
| Speaker comparison | [Requests](../crates/hear/src/somebody.rs) and [service](../crates/same-voice/src/whose.rs) |

## Open

1. **Words of self-harm with the mind down:** done. `pai-hear` marks them (`harm`), and with no mind there `pai-act` has
   the line with a place to turn said, from the sound `pai-speak` keeps ([act.md](act.md#with-no-mind)).
2. **The lamp's own words heard back,** where the canceller's word on them was wrong or not known. Software V2 compared a
   line with its own speech and could discard it. `pai-hear` reports the line. The mind knows what the lamp was saying and when; is that enough for it to know its own words?

3. **The motors in the head** sound like speech in `mic2/audio` at times: 48 moves in 16 minutes with nobody there opened 15
   lines. They are the lamp's own sound, as its voice is, so whoever cleans `mic2/audio` would have to say `own` of them too. Until then
   `person_sure` (above) tells the mind that hardly a person spoke; the line is there all the same.

## The comparison

For a comparison with Software V2, use the same recordings for both versions.
Measure the lines opened, words recognised, time to the first word and time
to the final line. For long answers in an empty room, count any lines that
the lamp's own speech opens.
