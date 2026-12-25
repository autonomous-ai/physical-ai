# Five skills, told as a plain page

A skill as a folder with a `SKILL.md` in plain words, and a normal script where exact time or code needs one. The model
always sees each skill's name and when it is for, opens the page when it fits, and does it with the robot's own acts.
Off the lamp, the bodies pretended; nothing here is the product's. The pages are in `pages/`.

| Script | Counts |
|---|---|
| `five.py` | look-for-things, desk-tutor, guard-mode and dance on the talk's route, three ways: `today` (one function a skill, its program does it), `self` (the talk opens the page and does it), `hand` (the talk has one function, `do_this`, with the request in the person's words and no skill's name; Hermes picks the skill; the talk words the news). The same 40 lines for all, 20 that ask for a skill and 20 of plain chat; is the page done; a change of mind halfway; a stop; time to the first word, to the first act and between acts |
| `hermes_side.py` | Hermes itself as the hands. By itself: from a run's start to its first act, warm, 20 runs in one kept session and 20 in fresh ones |
| `sip.py` | sip-of-water on the thinking's route: 20 invented sittings, half of them to be left alone |
| `task_start.py` | from a bus recording: how long `pai-tasks` takes from a start to its engine's first step |
| `test_five.py` | their own tests: no route, no Hermes |

## To run them

`LAMP_SENSOR_RELAY_BASE` and `LAMP_SENSOR_RELAY_KEY` as in `../README.md`. `DRY=1` tries any of them with no route.

```
git clone https://github.com/NousResearch/hermes-agent.git H/hermes-agent && cd H/hermes-agent
git checkout d923a5eb487a17c0a68801bba9ef0f56c81040a8      # the product's pinned Hermes, 0.22.2
UV_PROJECT_ENVIRONMENT=../venv uv sync --frozen --no-dev --python 3.14 --extra mcp
uv pip install --python ../venv/bin/python aiohttp==3.14.3
export HERMES=H/venv/bin/hermes SDK=REPO/sdk/python/src HERMES_READS=H:$HOME/.local/share/uv     # whole paths

H/venv/bin/python hermes_side.py            # the talk's route. The number that decides
EAGER=1 H/venv/bin/python hermes_side.py    # the same, with the robot's tools told whole
H/venv/bin/python five.py                   # the talk's route, at most 8 asks at once
python3.12 sip.py                           # the thinking's route, at most 10 at once
```

- **Hermes never gets the key.** It asks a door of `hermes_side.py`'s on this computer, which adds the key, turns thinking
  off as the talk's route does, and takes the times. Hermes runs in macOS's sandbox: it writes in one temporary folder,
  reaches this computer only, and reads nothing of the home folder but what `HERMES_READS`, `HERMES` and `SDK` name.
- **The robot's acts** come to Hermes through the SDK's `mcp_server.py` with actions allowed, over the SDK's own test bridge.
- **Hermes's index** holds the product's 50 skills and one of Hermes's own that stays; its other bundled ones are switched
  off (`.no-bundled-skills`). `INDEX` is how much of a description it tells: 1024 here, so all are whole. The pinned 0.22.2 has
  60 fixed in its code and no `skills.index_desc_limit` yet, so the launcher sets that constant. `INDEX=60` is as the pin is.
- `K` picks scenes by a pattern (`K="find|which"`), `SIDES` the ways, `SHOW` the scenes printed whole.
- `told.json` is the product's own words, made by `told_make.py` from the commit it names.

## What to know when reading a result

- **`do_this` stands beside the talk's own quick functions** (moves, light, volume, timer, web search, stop) and replaces the
  skills' functions and `start_agent_task`. What the person says while it is being done goes through it too.
- **In the table of lines,** (1) is the talk's first ask alone and (2) is Hermes alone, given the line as it was said and stopped
  at the first skill it opens. Neither hides the other's mistakes; the scenes play both together.
- **Today's look brings the talk nothing back.** `pai-skills` answers "when the picture comes", and no picture and no words
  for one come to `pai-mind`. So `today` can't find a thing, whatever the model does.
- **An act here says what the eyes then see** (`you_see`), to `self` and to `hand`. No act's outcome says that in the product.
- **The SDK's server also offers `voice_say` and `skills_call`.** The test bridge answers neither, so Hermes is told they failed.
- **A text** is sent by the page's own script, pretended. The talk has no act for one.
- **Somebody coming to the desk** is told to the talk (`self`) or to Hermes (`hand`). In the product only the thinking hears it.
- **The thinking has no colour act**, so sip-of-water's blue breath became "lift your light a little".
- An act takes `ACT_S` (0.6 s) on every side but today's programs'. What is said takes no time here.
- What a scene counts as right is a rule in `SCENES`, by words and acts. Read some of them whole before trusting a small gap.
