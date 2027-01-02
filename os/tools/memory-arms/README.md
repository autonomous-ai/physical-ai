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
| `{"op":"look","words":…}` | `{"places":…,"files":…,"talks":…,"empty":…}`: how many memories of its whole store still hold the words, how many of its files on the disk do (a database keeps what it deleted for a while), how many talks it was given, how many left nothing. Asked after each forget, and at the end with no words |
| `{"op":"about"}` | `{"name":…,"version":…,"settings":{…}}` |

- `found` is the text handed to the answer model, exactly as the product
  gives it for a prompt, with its dates. The product's own recommended size is
  kept, and its tokens are told beside the score. `at_ms` is "now" for the
  question: an arm that needs a date takes this one, never the computer's.
- `ids` are the lines it came from, if the product can say; else an empty
  list. They are used for the count that needs no model.
- An arm that can't do an op answers `{"cannot":"why"}`. That is a result.
- Model calls go to `BENCH_MODEL_URL`, in the OpenAI chat form and with any
  word for a key. It is `broker.py`: it alone holds the relay's key, puts in
  the one model all arms use, and counts calls and tokens. With `--stand-in`
  it answers with made-up facts, to try an arm with no model. Embeddings and
  rerankers run on this machine, and the arm names them in `about`.

## The record and the questions

- `made-up`: the fictional month of `os/fixtures/memory-bench/development`
  (1,500 spoken lines and the lamp's replies, 206 questions with a key).
  Write and try an arm on this one alone.
- EgoLife, by `egolife.py`: a week six people really lived in one house, as
  one of them saw and heard it, and its makers' 500 questions on things, events,
  who with whom, habits and plans. Each has four answers to choose from, so
  nobody judges. Its text may be passed on (MIT).
- `lamp`: the test lamp's own lines (`lamp.py` takes them from a copy of its
  day memory), on one machine only, with the 148 questions. It has no forgets,
  so "words found after a forget" is counted on the made-up month alone.

**Before the lamp's record goes near an arm,** its programs reach the broker
and nothing else, and its reports to its maker are off. The arm checks the
first itself and refuses to start if the outside answers. The wall is the
system's own, never one inside the program: a container's network
(`arms/hindsight.py`) or `sandbox-exec` (`arms/everos.py`).

**What decides.** Every arm runs three times, each from an empty folder. It is
better than arm 0 only if its worst run beats arm 0's best. Arm 0 also runs
once with as much to read as the largest product hands over (`SEARCH_TOLD`),
which tells more text from better memory. A question that comes in the middle
of a talk cuts it in two; those are counted (`asked_inside_a_talk`) and, if
few, told apart.

A question comes after one line of the record: the arm is loaded up to there,
settled, and asked. It is never asked about what had not been said yet.

## What is counted, apart

Right; an old value given; something never said; the wrong person credited;
words found after a forget, by a question and by a look through the whole
store; the time a forget takes; talks that left no memory (a reply the product
couldn't read looks like nothing to remember); the time of one `ask`; model
tokens for 1,000 lines; tokens handed to the answer model; hours to get it
running. Before any model answers: in how many questions a line that holds the answer was found.

- Three runs of each arm, each whole and from an empty folder. Plain search
  finds the same each time, so its runs show only the noise of the answers and
  the judge; a product's show how it takes the lines in too.
- The answer model and the judge never learn which arm it is. The order of the
  answers is mixed before they are judged. 20 verdicts are read by hand.
- How many questions have their answer in the record at all is counted first.

## Run

    python3 broker.py 18777 OUT/calls.jsonl &
    python3 bench.py made-up OUT/search-1 -- python3 arms/search.py
    BENCH_MODEL_URL=http://127.0.0.1:18777/answers/v1 python3 answers.py answer OUT/search-1
    BENCH_MODEL_URL=http://127.0.0.1:18777/judge/v1 python3 answers.py judge OUT/*-?
    python3 answers.py show OUT/*-? 20

An arm's own calls go to a path with its name (`/hindsight/v1`), so
`calls.jsonl` tells its tokens apart. `OUT` of the lamp's record is a folder
on a disk that is encrypted and keeps other users out, never one shared or
backed up, and it goes when the bench is over.

## Before a big run

- **Say how many tokens it takes, first.** On 25 December 2026 the bench used up the relay's money, on an account that lamps
  use too: 76 million tokens in from the arms and 111 million from the answers and the judge. A product takes about 17 million
  to take in one harder month (Hindsight); the whole record in the prompt takes about 165,000 a question.
- **`BENCH_AT_ONCE` holds the calls at a time**, over all arms of one broker. A model that lamps think with gets one at a time.
- **An arm can't be stopped and thawed for long:** past 15 minutes its own waits run out and the load ends. Let it end first.
- **The machine's clock:** a product may write dates by it. Give the record's zone (`BENCH_ZONE`, and `TZ` for a product that
  has no setting), and look at one date in what it wrote.
- **A judge has to be tried on verdicts already read.** Qwen calls a right answer "never said" when a further true detail stands
  beside it, so it takes more from an arm that is told more: 38 of 47 such verdicts were wrong, most of them for one arm. Every
  "never said" is read by hand without the arm's name, some "right" ones among them, and both counts are given.
- Scores of two answer models, or of two judges, never stand in one table.

## The harder month

`harder.py OUT` writes a second made-up record: about 8,000 lines, 54 questions. On the first month plain search did as well as
the whole record in the prompt, so no arm had anything to win. Here a fact is said once, in passing, and asked for in other
words, from two talks together, after a change nobody announced, or by whose it is. Its questions and keys were committed
before any arm or model had seen them; a key found wrong later is named with the results, and the score is given both ways.

`harder.py OUT 8000 88000` puts eleven months of talk about other people before that month, 96,014 lines in all, and leaves the
month, the questions and the keys as they are: does a number of lines that was enough for a month hold for a year?

`harder.py OUT 8000 all-different` keeps the facts, the questions and the keys and makes the small talk all different. The
frozen month has 646 different texts in 8,008 lines, so N lines told there are far fewer different ones: a number of lines
found good on it says nothing about real talk. `HARDER_FACTS=FILE` takes other people, facts and questions from a file. A
question somebody has read while mending an arm can't judge the mend; the next month is written by one who saw no result.

## Our own search, beyond arm 0

- `EMBED_URL` and `EMBED_MODEL` let `arms/search.py` search by meaning beside the words. `SEARCH_TOLD` is how many lines it
  tells. `SEARCH_ASKER` (the asker's name before the question) lost more than it won and stays off.
- `arms/ask_again.py ARM …` lets the model search again in its own words: it sees the lines found and how many it wasn't
  shown, and names up to three more searches, `ASK_AGAIN` times (2). `found` is then all it found.
- `ASK_AS_ONE=1` makes the look and the answer one call. It is quicker and looks again only a third to a half as often: on one
  month it lost nothing, on the other 4 to 8 of 54.
- `ASK_BESIDE=1` sends the look and the answer out together, each in its own words, and tells the answer only if the look on
  the same lines asked for nothing new.
- An arm that answers by itself gives `answer` with `found`; `answers.py answer` keeps it. `first_ms` is when the answer's
  first word came; for that the broker runs with `BENCH_STREAM=1` and the arm with `ASK_STREAM=1` (`ASK_BESIDE` always).
