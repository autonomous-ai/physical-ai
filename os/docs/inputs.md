# What the thinking and the talk take in

<!-- made by os/tools/program-pages/inputs.py from the code and inputs.tsv, not by hand -->

`world/state` is what the lamp knows of now, and `happened` in it is what came to pass, each thing once and with its number ([world.md](world.md)). `pai-thought` and `pai-mind` are to take what is so from there. This page has all that they read today, by the code. A topic is **taken twice** when `pai-world` reads it too. That alone doesn't say that all of it is in `world/state`: what is still missing there stands beside it.

A new one that is taken twice turns the check red (`inputs.py --check`), and so does a line of [`inputs.tsv`](../../os/tools/program-pages/inputs.tsv) whose topic isn't read any more. Whoever does need one more says there why.

|  | `pai-thought` | `pai-mind` |
|---|---|---|
| Topics it reads | 25 | 48 |
| From `pai-world` | 2 | 2 |
| Taken twice, to be mended | 11 | 18 |
| Taken twice on purpose | 0 | 4 |
| Not in `world/state` | 12 | 24 |

## `pai-thought`

**Taken twice, to be mended**

| Topic | What becomes of it |
|---|---|
| `act/progress` | `happened` has each act and its end; goes with the one list |
| `act/request` | `happened` has each act and its end; goes with the one list |
| `call/verdict` | `happened` has it as `judged`; goes once an open call is told as it comes and with its kind (0.587, 0.588) |
| `gate/senses` | in `world/state`; goes with the one list |
| `hearing/line` | `happened` has the line; the way from the source goes once it also has a second reading, the first reader's words and the line's own fields (0.585, 0.589) |
| `memory/forgot` | `happened.forgot_us` says which forget the list knows of; goes with the one list |
| `memory/forgot_one` | `happened.forgot_us` says which forget the list knows of; goes with the one list |
| `mind/decision` | that its voice said nothing to a line has no entry yet; it may stay a source until there is one |
| `tasks/progress` | in `world/state`; goes with the one list |
| `tasks/sign_in` | in `world/state`; goes with the one list |
| `voice/line` | `happened` has it as `said`; goes with the one list |

**Not in `world/state`**

| Topic | What it is, and where it belongs |
|---|---|
| `act/holds/tasks` | what is so now, and not in `world/state` yet |
| `act/now` | what is so now, and not in `world/state` yet |
| `body/gaze_command` | what is so now, and not in `world/state` yet |
| `body/joint_states` | what is so now, and not in `world/state` yet |
| `memory/ahead` | what the lamp remembers: the pages stay with `pai-memory` |
| `memory/pages` | what the lamp remembers: the pages stay with `pai-memory` |
| `memory/people/<person>` | what the lamp remembers: the pages stay with `pai-memory` |
| `memory/week` | what the lamp remembers: the pages stay with `pai-memory` |
| `robot/online` | what is so now: `world/state` says nothing yet of whether the lamp is online |
| `setup/character` | what the lamp is, as it was set up |
| `setup/language` | what the lamp is, as it was set up |
| `skills/changed` | what the lamp can do: the list stays with `pai-skills` |

## `pai-mind`

**Taken twice, to be mended**

| Topic | What becomes of it |
|---|---|
| `act/progress` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `act/request` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `body/posture` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `call/verdict` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `consent/state` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `gate/senses` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `hearing/heard` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `hearing/line` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `hearing/turn` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `memory/forgot` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `memory/forgot_one` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `schedule/due` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `speaker/played` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `talk/state` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `tasks/progress` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `voice/line` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `voice/now` | in `world/state`; behind Brain v3's merge into `main`, one by one |
| `voice/state` | in `world/state`; behind Brain v3's merge into `main`, one by one |

**Taken twice on purpose**

| Topic | Why it stays |
|---|---|
| `controls/touch` | a stop has to hold also while `pai-world` hangs or begins anew |
| `gate/hold` | a stop has to hold also while `pai-world` hangs or begins anew |
| `name/heard` | a stop has to hold also while `pai-world` hangs or begins anew |
| `stop/heard` | a stop has to hold also while `pai-world` hangs or begins anew |

**Not in `world/state`**

| Topic | What it is, and where it belongs |
|---|---|
| `act/holds/tasks` | what is so now, and not in `world/state` yet |
| `act/library` | what the lamp can do: the list stays with whoever keeps it |
| `act/now` | what is so now, and not in `world/state` yet |
| `apps/called` | what the lamp can do: the list stays with whoever keeps it |
| `apps/help` | what the lamp can do: the list stays with whoever keeps it |
| `apps/took` | what the lamp can do: the list stays with whoever keeps it |
| `apps/tools` | what the lamp can do: the list stays with whoever keeps it |
| `apps/triggers` | what the lamp can do: the list stays with whoever keeps it |
| `body/lease` | what is so now, and not in `world/state` yet |
| `control/skills_waiting` | what the lamp can do: the list stays with whoever keeps it |
| `gate/may_say` | what is so now, and not in `world/state` yet |
| `hearing/word` | what is so now, and not in `world/state` yet |
| `memory/ahead` | what the lamp remembers: the pages stay with `pai-memory` |
| `memory/pages` | what the lamp remembers: the pages stay with `pai-memory` |
| `memory/people/<person>` | what the lamp remembers: the pages stay with `pai-memory` |
| `memory/today` | what the lamp remembers: the pages stay with `pai-memory` |
| `memory/week` | what the lamp remembers: the pages stay with `pai-memory` |
| `relay/near` | what is so now, and not in `world/state` yet |
| `robot/online` | what is so now, and not in `world/state` yet |
| `robot/pause` | what is so now, and not in `world/state` yet |
| `skills/changed` | what the lamp can do: the list stays with whoever keeps it |
| `skills/events` | what the lamp can do: the list stays with whoever keeps it |
| `voice/care` | what is so now, and not in `world/state` yet |
| `voice/saying` | what is so now, and not in `world/state` yet |
