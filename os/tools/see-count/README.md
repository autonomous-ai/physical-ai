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
    [--asks os/tools/see-count/asks-a.jsonl] [--stream nothing|saw] [--times N]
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
- **Three ways of looking** (contract 0.393), over the same requests: as they were made (640 on the longest side); with
  `--longest 1280`, all the camera has at once; and with `--see sdk/python/src/pai/catalog.json`, `see` as the talk has it
  now: `say`, what they hear meanwhile, and `closer`, one part of the picture at the camera's own size. `--no-closer`
  leaves its `say` alone. `closer` in a row names the parts it asked for, `before` what it said before it had seen,
  `first_words_s` the seconds until it had any words. Several kinds: `--kinds "small,small not there"`.
- `--lift` lifts the dark pictures as the eyes lift one to find a face (docs/eyes.md, "A dark picture"). The lamp does
  **not** do so for the talk: a run with it shows what that would change.

## The pictures

None is in the repo. questions.json has each one's address, checksum, title, author, licence (public domain, CC0, CC BY
or CC BY-SA) and page. They are fetched when the count runs, into `--folder`, or into a folder that goes with it. Some show people, who
have nothing to do with the lamp: post none, and commit none.

Each is cut to the camera's 4:3, at the place `cut` says, then shrunk to 640 by 480 and packed as a JPEG at 75, as the
eyes give it (`crates/eyes/src/glimpse.rs`). A dark one is first scaled to the mean brightness `dark` says (25, 15 or 10
of 255, as the dim rooms of docs/eyes.md), with noise that grows with the light.

They are photos from the web, not the lamp's: its lens, its height and its blur aren't in them, and how much noise its
camera has in the dark was not measured for this.

## The requests

asks.jsonl holds both requests of the real `pai-mind`, a pair for each number of people in view, once with a stream that
has seen nothing yet and once with one that saw "A quiet room. Nobody moves." 20 s ago (`--stream`). asks-a.jsonl and
asks-b.jsonl are the same with two other wordings (26 Dec), asked of build 3's text. asks-c.jsonl is taken from build 4's own
(`eyes/see-told-g`) with the words that go in:

| | `SEES_NOTHING` (`mind/src/lib.rs`), told when the stream has seen nothing | `see::TOLD`, told with every line |
|---|---|---|
| now | What you see now: nothing clearly yet. | What you see is also what see shows you now: look before you guess. |
| a | What you have noticed with your eyes by yourself so far: nothing yet. | as now |
| b | as a | What is in front of you now you know only from see, which takes a picture at once: before that you can't tell whether it is dark there, or whether a thing is there. Look before you guess. |
| c | What you have noticed with your eyes by yourself in the last minute: nothing. | as b |

To make asks.jsonl again after a change to what the talk is told, from `os`:

```
rm tools/see-count/asks.jsonl
SEE_ASKS=$PWD/tools/see-count/asks.jsonl cargo test -p pai-mind --test program requests_for_the_see -- --ignored
```

What they stand for: a person who said the lamp's name, in the middle of the night, a lamp that stands, no memories.

`count-test.py` runs with no key and no network.
