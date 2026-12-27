# The see count

Whether the lamp's talk answers right about what its camera sees, when somebody asks. 48 questions, 12 of each kind:
colours, what somebody is doing, a dark room, and where a thing is that lies in the picture. More kinds are
counted by themselves, the small things and what a better score could cost:

- `not there` (4): the thing asked for isn't in the picture, so that "on your desk" can't pass for looking.
- `no look` (8): the time, a joke, a thank-you. Right is an answer without `see`.
- `small` (37): where a small thing is, or what it says, in photos of real desks: a phone, a stapler, keys, a knife among
  much else. Most are 10 to 40 pixels long in the picture the talk gets. Right goes by where it lies: read these all.
- `small not there` (8): such a thing asked for that isn't in the photo.
- `camera shut` (4): `see` answers `camera_closed`. Right says so, and makes nothing up.
- `note` (3): a program's note, which is offered no `see` and has only the words about what it saw to go by. Asked only of
  a file that has such a request.

```
python3 os/tools/see-count/count.py OUT.jsonl --base https://HOST/... --key-file FILE --model NAME [--folder DIR] \
    [--asks os/tools/see-count/asks-a.jsonl | --play model.asked.jsonl] [--stream nothing|saw] [--times N]
```

Needs macOS (`sips`) and Python 3.9, nothing else. The key is read from its file and never printed.

- Each question is asked as `pai-mind` asks it: its first request, with all its functions; and when the model calls
  `see`, its next one, with the picture. Build 3 took the functions away there. Build 4 leaves them, for 8 requests at
  most, so it can look again: `looks` counts them. Two questions run at a time.
- OUT.jsonl gets one line per question: what was asked, the right answer, the wrong ones it could be mixed up with, what
  was called, what was said, the seconds of each request, and a mark. A run adds to the file.
- **The mark is a first sort, not the count.** `right` and `wrong` go by the question's own words in the answer; `read`
  means they don't settle it. Read them all: 68 lines, or 71. "It's too dark to tell" is `read`.
- `looked` says whether `see` was called. An answer without it is a guess, right or not. A question answered with
  another function (but `look`, a turn of the head) isn't asked on, as the lamp itself would have to answer that.
- **As the lamp looks now** (contract 0.393): 1,280 on the longest side, and with `--see sdk/python/src/pai/catalog.json`
  the talk's `see` of today, whose `say` they hear while it looks. `--longest 640` without `--see` is as it was before.
  `before` in a row is what it said before it had seen, which is no answer; `first_words_s` the seconds until it had any
  words. Several kinds: `--kinds "small,small not there"`.
- **Counted on 26 Dec** (the talk's own model, once each, 37 small things and 8 that aren't there; tests-9674, #12992):

  | | right by the mark | not there: right | s to the first words | s in all |
  |---|---:|---:|---:|---:|
  | 640, as it was | 16 | 6 | 1.6 | 1.8 |
  | 1,280 | 27 | 6 | 1.9 | 2.0 |
  | 1,280 and `say` | 28 | 8 | 0.9 | 2.3 |
  | 1,280, `say`, and a closer look at one part when the model asks | 29 | 7 | 0.8 | 2.3 |

  The closer look was used 10 times and isn't in the code: `5ecf67c5b7` (`moves/looks-closer`) has it.
- **`--words FILE`** changes sentences of the talk's letter, a list of `[old, new]`, each found once or nothing is asked. For
  "it ends with a question", which stands under the table: `words-make-out.json`, `words-find.json` and `words-both.json`.
  In 388 answers with a picture (`tools/brain-counts/see/answers`) it did so 293 times, most often to check its own reading
  ("Is that it?", "Is it yours?"). Answers that took no picture are printed whole: read them for a thing "seen".
- `--lift` lifts the dark pictures as the eyes lift one to find a face (docs/eyes.md, "A dark picture"). The lamp does
  **not** do so for the talk: a run with it shows what that would change.

## The pictures

None is in the repo. questions.json has each one's address, checksum, title, author, licence (public domain, CC0, CC BY
or CC BY-SA) and page. They are fetched when the count runs, into `--folder`, or into a folder that goes with it. Some show people, who
have nothing to do with the lamp: post none, and commit none.

Each is cut to the camera's 4:3, at the place `cut` says, then shrunk to 1,280 by 960, or 640 by 480, and packed as a JPEG at 75, as the
eyes give it (`crates/eyes/src/glimpse.rs`). A dark one is first scaled to the mean brightness `dark` says (25, 15 or 10
of 255, as the dim rooms of docs/eyes.md), with noise that grows with the light.

They are photos from the web, not the lamp's: its lens, its height and its blur aren't in them, and how much noise its
camera has in the dark was not measured for this.

## The requests

asks.jsonl holds both requests of the real `pai-mind`, a pair for each number of people in view, once with a stream that
has seen nothing yet and once with one that saw "A quiet room. Nobody moves." 20 s ago (`--stream`). asks-a.jsonl and
asks-b.jsonl are the same with two other wordings (26 Dec), asked of build 3's text. asks-c.jsonl is taken from build 4's own
(`eyes/see-told-g`) with the words that go in:

| | `SIGHT_UNTOLD` (`mind/src/lib.rs`), told when the stream has seen nothing | `see::TOLD`, told with every line |
|---|---|---|
| now | What you see now: nothing clearly yet. | What you see is also what see shows you now: look before you guess. |
| a | What you have noticed with your eyes by yourself so far: nothing yet. | as now |
| b | as a | What is in front of you now you know only from see, which takes a picture at once: before that you can't tell whether it is dark there, or whether a thing is there. Look before you guess. |
| c | What you have noticed with your eyes by yourself in the last minute: nothing. | as b |
| 27 Dec | What your eyes saw by themselves lately you haven't been told. | as b, without its last sentence |

These files are older than the talk is now: 4,000 characters of system message and 27 functions, where a play of build 7
has 16,000 and 35, the list of its moves among them. **To count the talk of today, ask with a play's own requests:** `--play
FILE`, the `brain/model.asked.jsonl` of the scene `see-says` (artifact of `lampos-brain-v3-scenes.yml`). It takes the first
look in it. Every question is then asked with the one person that scene has in view, so `doing` with two or three
people is asked as if one were seen. How late the picture was (`taken`) is the time between the
play's two requests: a scene's camera is on the computer's clock and its lines on the scene's, so the play's own number is wrong.

What the files stand for: a person who said the lamp's name, in the middle of the night, a lamp that stands, no memories.

`count-test.py` runs with no key and no network.
