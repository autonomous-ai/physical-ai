# Five skills, told as a plain page

A skill as a folder with a `SKILL.md` in plain words, and a normal script where exact time or code needs one. The model
always sees each skill's name and when it is for, opens the page when it fits, and does it with the robot's own acts.
Off the lamp, the bodies pretended; nothing here is the product's. The pages are in `pages/`.

| Script | Counts |
|---|---|
| `five.py` | look-for-things, desk-tutor, guard-mode and dance on the talk's route, five ways: `today`, `a`, `b1`, `b2`, `c` (below). The same 40 lines for all, 20 that ask for a skill and 20 of plain chat: right skill, missed, started in plain chat, promised and not done, first word, first act. And 15 scenes: is the page done; something said, a change of mind or a stop while the work goes on |
| `hermes_side.py` | Hermes itself as the hands. By itself: from a run's start to its first act, warm, 20 runs in one kept session and 20 in fresh ones |
| `sip.py` | sip-of-water on the thinking's route: 20 invented sittings, half of them to be left alone |
| `three.py` | one ask of the robot, which way costs the least time: the talk's own tools, an agent with the SDK's tool server (tools searched for, told whole, or Builder #2's short list of twelve, `three/` through `twelve.py`), a page with its own script, a Python program the agent writes. Three asks: one act, six fixed moves, looking twice and telling. Model calls, tokens in, seconds to the first word, first act and the end |
| `find.py` | the first skill moved over as a page, "look for things", with the twelve tools: the page opened by the agent, or sent along with the words. Model calls, tokens in, seconds to the first look and the end |
| `halt.py` | a run stopped halfway through a dance: when it ends, what the body still does, when the next run can act (a made-up model) |
| `way.py` | the whole way of a piece of work through the real programs: `pai-act` starts it, `pai-tasks`, Hermes on the product's settings (`way/`), the tool server, `pai-control`'s door, `pai-act`, the virtual lamp's body. A dance, one stopped in its third move, one after it. `BIN` (`virtual-lamp-programs-*` of the branch `quiet-2/whole-way`), `REPO` (that branch), `PAI_SDK=REPO/sdk/python/src`, `MODE=dance`; `REAL=1` asks the route |
| `way_skill.py` | the same way for a skill started by its name (`act/ask`, `args.skill`, 0.201), three asks: whole, stopped in its third move, whole again; after a refusal the made-up model goes on asking, so a work a stop doesn't end shows. `BIN` needs programs built with `--features pai-bus/sim-paths` and the trial commit `4a68213d43` (`quiet-2/whole-way`), of a head with 0.201; `SKILL` is the skill's folder, else `way/look-for-things`, `WORDS` what the person said; `REAL=1` asks the route `PLAY=1` for a skill that only moves; from `51241ffa2e` on the key is `PAI_TASKS_DESK_HERMES_KEY_FILE` |
| `desk_pictures.py` | draws what the lamp would see of a made-up desk, one picture for each way it can look. With `EYES=FOLDER` `way_skill.py` starts `q2_eyes` (branch `quiet-2/act-it-out-play`), which gives the agent the picture of the place the body really points at. `REAL=1` for a real model, `ASKS=1` for one ask, `LOOKS=desk,left,right` for a made-up one that looks there in turn |
| `whose.py` | two sessions of one Hermes at once: whether a tool call says whose it is, as Hermes is and with a small hook (a made-up model) |
| `picture.py` | whether the model sees the picture a robot tool answers with, by our settings and with the model told as one that sees (a made-up model) |
| `task_start.py` | from a bus recording: how long `pai-tasks` takes from a start to its engine's first step |
| `test_five.py` | their own tests: no route, no Hermes |

| Way | Who hears the line | Who picks the skill | Who does it |
|---|---|---|---|
| `today` | the talk | the talk, one function a skill | the skill's own program |
| `a` | the talk | the talk, from names and descriptions | the talk, from the page |
| `b1` | the talk, which speaks in the same answer | the talk, from names and descriptions | Hermes, started with `/skill-name` and the person's words |
| `b2` | the talk, which passes the words on with `do_this` | Hermes, from its own index | Hermes |
| `c` | Hermes alone, and it speaks | Hermes | Hermes |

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
H/venv/bin/python three.py                  # the talk's route, six ways side by side, one ask each at once
H/venv/bin/python find.py                   # the talk's route, two ways side by side, one ask each at once
python3.12 sip.py                           # the thinking's route, at most 10 at once
```

- **Hermes never gets the key.** It asks a door of `hermes_side.py`'s on this computer, which adds the key, turns thinking
  off as the talk's route does, and takes the times. Hermes runs in macOS's sandbox: it writes in one temporary folder,
  reaches this computer only, and reads nothing of the home folder but what `HERMES_READS`, `HERMES` and `SDK` name.
- **The robot's acts** come to Hermes through the SDK's `mcp_server.py` with actions allowed, over the SDK's own test bridge.
- **Hermes's index** holds the product's 50 skills and one of Hermes's own that stays; its other bundled ones are switched
  off (`.no-bundled-skills`). `INDEX` is how much of a description it tells: 1024 here, so all are whole. The pinned 0.22.2 has
  60 fixed in its code, so the launcher sets that constant; from 0.23.4 on it is Hermes's own `skills.index_desc_limit`. `INDEX=60` is as the pin is.
- `K` picks scenes by a pattern (`K="find"`; `K=lines` is the 40 lines), `SIDES` the ways, `RUNS` and `LINE_RUNS` how often,
  `SHOW` the scenes printed whole.
- `told.json` is the product's own words, made by `told_make.py` from the commit it names.

## What to know when reading a result

- **`start_skill` (b1) and `do_this` (b2) stand beside the talk's own quick functions** (moves, light, volume, timer, web search,
  stop) and replace the skills' functions and `start_agent_task`. What the person says during the work goes through them too.
- **`/skill-name`** is for Hermes's chats; its Runs API takes it as plain words. `by_name` gives what a chat would: the page and
  the words, made by Hermes's own function.
- **In `c`** Hermes has the talk's persona and the moment, as the run's instructions, and its words count as said when they come.
- **A line ends** once the lamp has both spoken and begun to act. So "right skill" is the first one opened, not the whole work done.
- **"Promised, and nothing done"** goes by a pattern of words (`PROMISE`) and no act at all. Every such line is printed: read them.
- **"Stop."** here goes to the model. In the product `pai-stop` hears it first, whichever way is taken.
- **The moves' names** are told to Hermes here as the talk is told them. `pai mcp` itself says only "such as `nod`". A name the
  body doesn't have is refused.
- **The SDK's server runs with private access** here: without it, it refuses `stop` and `set_pose`.
- **Today's look brings the talk nothing back.** `pai-skills` answers "when the picture comes", and no picture and no words
  for one come to `pai-mind`. So `today` can't find a thing, whatever the model does.
- **An act here says what the eyes then see** (`you_see`), on every side but today's. No act's outcome says that in the product.
- **The SDK's server also offers `voice_say`** (counted as said) and `skills_call`, which the test bridge does not answer.
- **A text** is sent by the page's own script, pretended. The talk has no act for one.
- **Somebody coming to the desk** is told to the talk (`a`) or to Hermes (the others). In the product only the thinking hears it.
- **The thinking has no colour act**, so sip-of-water's blue breath became "lift your light a little".
- An act takes `ACT_S` (0.6 s) on every side but today's programs'. What is said takes no time here.
- What a scene counts as right is a rule in `SCENES`, by words and acts. Read some of them whole before trusting a small gap.
- **In `three.py` the ask names the six moves,** so every way has the same dance to make. The acts themselves take 0 (a light), 3.6 and 1.2 s
  of each time to the end. The agent has only what its way needs: no other skills in its index, no terminal beside the tools.
- **Hermes drops a call that is the same as another in one answer** (`_deduplicate_tool_calls`, in 0.22.2, 0.23.4 and 1.1.1). Two `bob`s
  asked side by side are one. So the dance here has no move twice; one tool that takes the whole list doesn't lose any.
- **Hermes makes one call at a time to each tool server, over all its runs** (`_rpc_lock`, in 0.22.2 and 1.1.1), and a stopped run's call goes on
  in the server. So a stop has to reach the body itself, and a second run's act waits until the first one's call is over.
- **Hermes is set up as on the lamp:** it can only read the skills, a command that needs a yes is refused at once, and it doesn't look back at
  its own skills and memory after some turns. That look back asks the model beside the work and rewrote the pages under test
  (found by core-loop-m2).
- **`on_body.py`** is the agent on a body: Hermes with the tool list on a running virtual lamp, the search, the dance and a stop (`BIN` is the
  folder of a build with `--features pai-bus/sim-paths`). `three/on_the_body.py` is the same body with no Hermes between.
