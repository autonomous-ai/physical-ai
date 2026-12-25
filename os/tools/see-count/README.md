# The see count

Whether the lamp's talk answers right about what its camera sees, when somebody asks. 48 questions, 12 of each kind:
colours, what somebody is doing, a dark room, and where a thing is that lies in the picture. Four more ask for a thing
that isn't there; they are counted by themselves, so that "on your desk" can't pass for looking.

```
python3 os/tools/see-count/count.py OUT.jsonl --base https://HOST/... --key-file FILE --model NAME [--folder DIR]
```

Needs macOS (`sips`) and Python 3.9, nothing else. The key is read from its file and never printed.

- Each question is asked as `pai-mind` asks it: its first request, with all its functions; and when the model calls
  `see`, its second one, with the picture and no functions. Two questions run at a time.
- OUT.jsonl gets one line per question: what was asked, the right answer, the wrong ones it could be mixed up with, what
  was called, what was said, the seconds of each request, and a mark. A run adds to the file.
- **The mark is a first sort, not the count.** `right` and `wrong` go by the question's own words in the answer; `read`
  means they don't settle it. Read them all: 52 lines. "It's too dark to tell" is `read`.
- `looked` says whether `see` was called. An answer without it is a guess, right or not. A question answered with
  another function (but `look`, a turn of the head) isn't asked on, as the lamp itself would have to answer that.
- `--lift` lifts the dark pictures as the eyes lift one to find a face (docs/eyes.md, "A dark picture"). The lamp does
  **not** do so for the talk: a run with it shows what that would change.

## The pictures

None is in the repo. questions.json has each one's address, checksum, title, author, licence (CC0 1.0 or CC BY 2.0) and
page. They are fetched when the count runs, into `--folder`, or into a folder that goes with it. Some show people, who
have nothing to do with the lamp: post none, and commit none.

Each is cut to the camera's 4:3, at the place `cut` says, then shrunk to 640 by 480 and packed as a JPEG at 75, as the
eyes give it (`crates/eyes/src/glimpse.rs`). A dark one is first scaled to the mean brightness `dark` says (25, 15 or 10
of 255, as the dim rooms of docs/eyes.md), with noise that grows with the light.

They are photos from the web, not the lamp's: its lens, its height and its blur aren't in them, and how much noise its
camera has in the dark was not measured for this.

## The requests

asks.jsonl holds both requests of the real `pai-mind`, one pair for each number of people in view. To make them again
after a change to what the talk is told, from `os`:

```
rm tools/see-count/asks.jsonl
SEE_ASKS=$PWD/tools/see-count/asks.jsonl cargo test -p pai-mind --test program requests_for_the_see -- --ignored
```

What they stand for: a person who said the lamp's name, in the middle of the night, a lamp that stands, no memories, and
a stream that says it sees nothing clearly yet. On a lamp the stream may say more.

`count-test.py` runs with no key and no network.
