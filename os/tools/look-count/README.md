# The look-up count

"You ask it to look something up", counted off the lamp: 100 questions over eight kinds (weather, prices, news, sport, opening hours, people in office, travel, recipes). Each is asked of a new mind that has heard nothing before it.

    PAI_RELAY_KEY=... os/tools/look-count/run.sh OUT.jsonl

It takes some five minutes, one question after the other, and waits between them: the proxy takes 30 searches a minute from a lamp, and refuses the rest.

| Real | Stood in for |
|---|---|
| the talk (`pai-mind`'s own code) and its model; `pai-search`, asked over the bus; `pai-cloud`'s proxy and its search | the voice, the ears, `pai-act` and the world view (one person there). The words go in as text |

- **The key** is read from the environment alone. It is written to one private file for the run, which goes when the run ends.
- **Port 7741** must be free: it is the proxy's own.
- **Where nothing may be built,** `PAI_LOOK_BIN=DIR` takes `pai-search`, `look_count` and `forwarder` from a folder. All three have to be built with `--features pai-bus/sim-paths`, as the script does it.
- **`PAI_LOOK_SETTINGS`** names other model settings than the product's, and **`PAI_LOOK_RELAY`** another address for the search. A key of another relay needs that relay's address as `deepseek_base_url` in the settings: with `llm_base_url` alone the model answers 404. **A second file** is another list of questions, each `{"kind", "ask"}`.

- **`PAI_LOOK_ZONE`** is the time zone a person has set on the lamp (`Asia/Ho_Chi_Minh`). Without it the lamp has none, as before setup, and prices come from any country: of the first two hundreds, that is how two were wrong (26 Dec).
- **`places.json`** is a second list: 20 questions whose answer hangs on the country, 20 on the town, and none names it.
- **`rounds.json`** is a third: 12 questions the web hardly answers, three times each. It shows how many looks one question takes, and how often the lamp tells the same half answer.
- **`meanwhile.json`** is a fourth: 22 questions, and what the lamp says by itself (`meanwhile`) while the web is asked. In ten that is the answer already, and what is found should be left at that (`turns_quiet`: `unsaid`). In eight it is wrong, in two it is no answer and in two it was cut short (`unheard`: what it never got to say): what is found has to be told.
- **`here.json`** is for the area a person set in the app, which **`PAI_LOOK_AREA`** stands in for ("Thao Dien, Thu Duc"; without it none is set): 14 questions about here that name no place, 10 about another place, 8 about none, 2 about the room itself, which no search can answer, and 2 whose answer hangs on the country alone. A look's `query` begins with the area in the first, and in no other: the country's name the country.
- **`tonight.json`** (28 December): 48 questions of the same eight kinds, none of them in another list. Asked with `PAI_LOOK_ZONE`, for the row "You ask it to look something up". `tonight-lamp-list.json` has the same 48 as a list for a lamp, said aloud with its name before them.
- **`known.json`** is a fifth: 20 facts the model knows. A look is a wait for nothing.
- **`itself.json`** asks which model and which agent it runs on: 11 questions, 5 near them that need no reading, and 5 everyday lines, which should go as they did before the function's text spoke of a model. **`PAI_LOOK_AGENT`** (`hermes`) stands in for the agent `pai-tasks` names; without it none is known, and the lamp should say so. Right is the row's own `model` (with the product's settings `deepseek-flash`, not their `llm_model`: the relay's DeepSeek goes first) and that agent, read first (`yourself` in the calls), and never another name as its own. No skill is offered here, so the way by the FAQ's page is played by `pai-mind`'s own test alone. **`itself.py`** asks the same questions of a model with nothing to build: it sends the request recorded in `itself_request.json`, and each question with the older texts too. Its first lines say how. **`itself_fresh.json`** is a second list, 20 questions written after the texts and before any count, so that the texts aren't made to fit the first.

## What comes out

A line of JSON for each question, in `OUT.jsonl`:

| Field | What |
|---|---|
| `kind`, `asked`, `at` | the question, and when (ms since 1970) |
| `said` | each piece of what it said, with the seconds since the question |
| `looks` | each look: its words, when, how long, and what came, as the model was told it |
| `model` | the model that was asked, by the name it is asked for |
| `reads` | each part of itself it read (`of`), and what the bus gave; `pai-mind` adds its model's name and the agent to `settings` after that |
| `turns_quiet` | for each turn that told what was found: `null` when it spoke, else why not |
| `over` | `false`: it was still looking after 60 s |

`OUT.jsonl.proxy.log` says which engine answered, and never the words.

**No line says whether the answer is right.** Somebody checks each against the web, near the time in `at`: a weather or a score is right for an hour.

`thinks-it-knows-24.json` is half of `tonight-lamp-list.json`, line for line: sport, opening hours, people in office and travel, six each. Those are the ones a lamp that is told how much it knows may answer from memory. Played beside a change of that kind, with the same 24 of the last whole play as the "before": **looked up in no more than one fewer, and none more told wrong as if it were sure.**
