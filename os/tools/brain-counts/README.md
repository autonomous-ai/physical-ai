# The brain's counts

What the lamp's two models do with the words they are given, counted off the lamp. Kept here so that anybody can go on
with them; not part of the product, and not to be joined. The results are on #12831.

Every line in them is invented. No key, no address and no picture is in here.

## To run one

- `LAMP_SENSOR_RELAY_BASE` is the full address the script posts to, `/chat/completions` included, and
  `LAMP_SENSOR_RELAY_KEY` its key. Both are read when it runs and never printed.
- `stream/` needs the stream's route, `talk/` the talker's. **The routes differ:** a count made on the other one says
  nothing about the lamp.
- At most 10 asks at once on the stream's route and 8 on the talker's: they are the test lamp's own, and it gets slower.
- `stream/` needs a still picture of somebody at a desk and one of an empty desk (`P` and `E` in `lost.py`).
- Paths were changed when these were copied (`../opening/...`), so look at the ones a script opens first.

## What each counts

| Script | Counts |
|---|---|
| `stream/forme_18.py` | "was this said to me?": 18 follow-ups, and 12 lines to somebody else, told six ways |
| `stream/taken3.py` | does a step see how somebody took what the lamp did? `ARMS`, `SCN`, `RUNS`, `OPDIR` (which opening) |
| `stream/note_words3.py` | which words make it write notes; `Q3` adds an opening |
| `stream/attention3.py` | what the thinking does while the voice answers, with and without being told. **Its "not told" side is wrong:** it gives the person's line again in every moment, step 1 only once. Use `again7.py` |
| `stream/again5.py`, `again6.py`, `again7.py` | does the thinking ask the talk's own question again? Told as step 1 tells it (`moment()` in `thought/src/stream.rs`), and with the shared facts (0.162) |
| `stream/ninth.py` | the lamp's own minute round 03:07:28 on 25 Dec, step by step, with invented words: does the thinking ask the talk's question again? `SIDES`, `RUNS`. `EMPTY` is shown here: a still of an empty desk |
| `stream/lean2.py` | does it say "sit back" again, once it has said it? |
| `stream/pick3.py` | hello and music, chosen by the mind itself |
| `stream/night.py`, `night2.py` | does the night find a routine, and only where there is one? (the talker's route) |
| `pick/pick16.py` | does each mind pick the right way, a fact, a tool or a skill, and how soon does the talk speak and act? `MIND=talk` (the talker's route) or `think` (the stream's, needs `PERSON`, a picture). `thirty.json`: the thirty requests with their right way. `SET=fresh`: lines written after the tools' fuller words, which nobody tuned on; `SET=memo`: things to keep, and lines that only tell something. `SET=tea`: a timer that runs. `LIST`: a `catalog.json`, for the side `list`. `rescore.py FILE.json` scores saved answers again. Run it in its own folder `kinds` (the tools in the record's short form), `acts` (one act for all it does by name, `pick/acts_lines.py`, `LIBRARY`), `bare`, `moves`, `shipped` (`SHIPPED`): the thinking only. |
| `pick/acts_test.py` | one `act` tool for everything the lamp does by name: does the talk pick the right act, by names alone, with each act's line, from a library of 144, or with the recordings' own lines (`SIDES=library`, `LIBRARY`)? `ASKED`: requests from `pick/acts_asks.py`, which the model writes from the names alone |
| `pick/settings_test.py` | `set_setting`: the 13 cases of `os/evals/mind/settings.toml` and a second wording of each; is it left alone, and is a failed one ever told as done? |
| `pick/status_test.py` | is `status` called for the nine lines that ask what is set up and left alone for six others, and is its answer told truly? `MENDED=1`: with the agents named, and a part that is away told as not known. `SOURCE`: a `status.rs`, whose own line is then used; `ASKED=fresh`: lines nobody tuned on |
| `pick/zone_test.py` | does the time zone in the world view end "where are you?", and does the lamp name the city unasked? |
| `stream/own_rows_run.py` | nobody asks: does it do one small thing that fits, or rightly nothing? 100 moments of six steps (`own_rows.py`): right after a talk, somebody comes or goes, a sound, at night. `KIND`, `OPDIR`, `RUNS`, `ATONCE`; `JUDGE=FILE.json` judges a saved run again. **A lamp that never does anything is right in 63 of them,** so read it beside the 37 in which it has to do something. `real_events.py REC` prints which events, in which order, a recording has round such moments |
| `stream/feels.py` | how long does the thinking name a feeling, and does it end? `OLD` and `NEW`: two folders with the opening's four files |
| `talk/asked_test.py` | `from_now_on` and `not_any_more` |
| `talk/calm.py` | does "You feel calm." change the answers? |
| `feel/moments.json` | "It feels, and shows it": 60 moments (praised, scolded, startled, left alone, good and bad news, proud, bored), each with what a warm friend would show (`right`, any of them) and the likely mistake (`trap`), written before any answer was seen. `said` is the line, `face` what the thinking wrote of them (`How the people there looked to you`, 0.350); with nothing said it is the thinking's |
| `feel/play_replies.py`, `film_replies.py`, `beats.py` | not a count of a model: they play replies (`[{id, said, reply}]`) through one virtual lamp's own programs and make a film of head, ring and words for a reader who isn't told. `lift_count.py` is Light's, for its `Lamp` |

**Run the two versions side by side, and again half an hour later, before anybody acts on a gap.** One gap of 45 against 61
of 64, side by side at 02:20, was gone at 03:05: 53 and 51.

## `again5` to `again7`: the 72 runs with misheard lines

| Script | Run with | What is told with 0.162 | Misheard runs a side |
|---|---|---|---:|
| `again5.py` | `RUNS=10` | the fact from the second step on | 40 |
| `again6.py` | `RUNS=2` | the same; a third side leaves their line out of the fact; `late`: the line comes with the second step | 16 |
| `again7.py` | `RUNS=1`, twice | the fact from the first step on, which is how 0.162 does it | 16 |

- `OUT` names the file for the answers, `EMPTY` any still picture (it is opened, not shown). `DRY=1` prints the moments and asks nobody.
- The lines are `L` in `again5.py` (four misheard) and `Q` in `again6.py` (four questions).
- **The opening was `opening/with-note-words`, not step 1's own.** `OPDIR=step1` takes step 1's; not counted yet.
- **The picture:** `picss/person.jpg` beside the scripts, 640 by 480: a rendered office desk with a lamp and a screen, and one drawn face in the middle that looks at the camera.
- "Heard again" is an ask to speak in the third step or later, when the voice is free. The talk itself isn't asked, so its words aren't checked.
