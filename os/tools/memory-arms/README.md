# Memory products side by side

One record, one list of questions, one answer model and one judge; only the
memory changes. The assignment is on #12831 (25 December 2026). This is a
measuring tool. Nothing of it is on a lamp, and no product's code is in this
repository.

People's words never leave the machine this runs on, except to the relay's
models. No output of it is posted: counts and times only. `bench.py` keeps
answers in its private folder and prints numbers.

## What every arm is given

A **line** is one JSON object, in the order it was said:

| Field | Type | What |
|---|---|---|
| `id` | text | the line's own name, never used twice |
| `at_ms` | whole number | when it was said, UTC in milliseconds |
| `who` | text | who said it: a person's code, `unknown`, or `lamp` |
| `room` | list of text | who was there, as far as the lamp knew; may be empty |
| `heard` | number or null | how well it was heard, 0 to 1; null is not known |
| `text` | text | the words |
| `talk` | text | the talk it belongs to: a new one after 5 quiet minutes |

An arm sees nothing else: no question before it is asked, no answer key, no
category, and no other arm's results.

## What an arm is

A program that reads one JSON object a line and writes one JSON object a line
back, in order. It writes nothing else on its output; its errors go on its
error output. Its first argument is a new empty folder: all it keeps goes
there or into a database of its own.

| Asked | It answers |
|---|---|
| `{"op":"load","lines":[…]}` | `{"ok":true}`, once they can be found. The lines come in order, one whole talk each time |
| `{"op":"settle"}` | `{"ok":true}`, once everything it does afterwards (reflecting, folding) is done |
| `{"op":"ask","text":…,"at_ms":…,"who":…}` | `{"found":"…","ids":[…]}` |
| `{"op":"forget","ids":[…]}` | `{"ok":true}`, once nothing made from those lines can be found |
| `{"op":"about"}` | `{"name":…,"version":…,"settings":{…}}` |

- `found` is the text handed to the answer model, exactly as the product
  gives it for a prompt, with its dates. The product's own recommended size is
  kept, and its tokens are told beside the score. `at_ms` is "now" for the
  question: an arm that needs a date takes this one, never the computer's.
- `ids` are the lines it came from, if the product can say; else an empty
  list. They are used for the count that needs no model.
- An arm that can't do an op answers `{"cannot":"why"}`. That is a result.
- Model calls go to `BENCH_MODEL_URL` (the OpenAI chat form) with the model
  `BENCH_MODEL`; the key is in the file named by `BENCH_MODEL_KEY_FILE`.
  Never print it. Embeddings run on this machine, and the arm names the model.

## The record and the questions

- `made-up`: the fictional month of `os/fixtures/memory-bench/development`
  (1,500 spoken lines and the lamp's replies, 206 questions with a key).
  Write and try an arm on this one alone.
- `lamp`: the test lamp's own lines, on one machine only, with the 148
  questions.

A question comes after one line of the record: the arm is loaded up to there,
settled, and asked. It is never asked about what had not been said yet.

## What is counted, apart

Right; an old value given; something never said; the wrong person credited;
words found after a forget; the time of one `ask`; model tokens for 1,000
lines; tokens handed to the answer model; hours to get it running. Before any
model answers: in how many questions a line that holds the answer was found.

- Three runs of each arm. Arm 0 runs twice whole before any other: the
  difference between those two is the noise, and no arm is better by less.
- The answer model and the judge never learn which arm it is. The order of the
  answers is mixed before they are judged. 20 verdicts are read by hand.
- How many questions have their answer in the record at all is counted first.

## Run

    python3 bench.py made-up OUT -- python3 arms/search.py
