# Try Brain v3 on a virtual lamp

Use **one** of the two paths. Both run a scripted conversation without a key. Only the Docker path below supports a conversation through the microphone. Stop either lamp with Ctrl-C in its first terminal.

## With Docker

Follow [the two terminals on the start page](brain-v3-start.md#1-get-a-lamp-on-your-laptop). The printed localhost link opens the 3D lamp. Use the page's phrase box or send a line with `os/tools/virtual-lamp-docker.sh sim hear "…"`. [For real speech](brain-v3-start.md#2-have-a-conversation), use the local image again after setting the relay key.

## Without Docker

On a Mac, install the Xcode command line tools (`xcode-select --install`) if needed. On Debian or Ubuntu install `build-essential pkg-config clang libclang-dev libasound2-dev`. Install [Rustup](https://rustup.rs/) for Cargo. The first build downloads the pinned Rust toolchain and dependencies. Allow several GB for build files.

Start in a private folder under your home directory. Skip the clone if you already have this checkout. The typed exercise runs without the 3D model. [Git LFS](https://git-lfs.com/) is needed for the full model.

```sh
cd "$HOME"
git clone --single-branch --branch first/brain-v3 https://github.com/autonomous-ai/physical-ai.git
cd physical-ai
os/tools/program-pages/alone.sh pai-act pai-attention pai-expression pai-gate pai-light pai-mind pai-posture \
  pai-thought pai-world pai-controls pai-memory pai-schedule pai-skills -- --page
```

[`alone.sh`](../tools/program-pages/alone.sh) builds the simulator and bus reader with the right features, starts the named programs and prints the bus path. Wait for the page link, which can take longer on the first run while the lamp fetches face models. Open the link privately, then click for sound. The link contains a token. If you redirected output, the link is in `~/.lampsim/act/page.link`. You can decline camera and microphone access for this exercise.

**Leave that window running.** Open another terminal. With `pai-act` first and the default `LAMPSIM`, the lamp folder is `~/.lampsim/act`.

```sh
cd "$HOME/physical-ai"
lamp="${LAMPSIM:-$HOME/.lampsim}/act"
"$lamp/alone/pai-sim" people 1 "$lamp"
"$lamp/alone/pai-sim" hear "Hey Lamp, set a timer for one minute" "$lamp"
```

Expect “One minute, starting now.” The stand-in can also say “It's set.” Verify that the timer actually rings before counting it as set. For another question try “Hey Lamp, what's a good name for a cat?” The [practice script](../crates/model-standin/scripts/desk.json) usually asks you to say it again. That means your words reached the lamp.

To study a single program later, name just that program, for example `os/tools/program-pages/alone.sh pai-world`. The folder then ends in `world`. The full list above is for a spoken reply. A warning about missing `pai-ears` concerns room sounds. Typed lines still work.

## Watch the lamp

A **topic** is a named stream of messages. A tap prints new messages until you stop it with Ctrl-C. Try `world/state` for who is present, `call/verdict` for whether the lamp thought you called it, or `voice/line` for the words it finished saying. Start the tap **before** sending the line in another terminal. An idle tap can end if its publisher stops.

**Rust** (using the same folder as above)

```sh
lamp="${LAMPSIM:-$HOME/.lampsim}/act"
"$lamp/alone/pai-bus" --root "$lamp/bus" tap world/state
```

**Docker** (default container name, after startup)

```sh
docker exec lampos-virtual sh -c 'command -v pai-bus'
docker exec lampos-virtual sh -c 'dir=$(ls -dt /lamp/current/.lampsim-try-* | head -n 1) && exec pai-bus --root "$dir/bus" tap world/state'
```

If the first command cannot find `pai-bus`, stop the lamp and rebuild from `first/brain-v3` with `os/tools/virtual-lamp-docker.sh --build --brain`. [The change that put it in the image](https://github.com/autonomous-ai/physical-ai/pull/13014) is part of that branch.

## Five things to try

1. **A timer.** Ask for one minute. Check the first reply and the notice a minute later separately. If the notice never comes, report that even if the lamp confirmed the timer. With the real voice, try talking when it comes due and listen for the notice during a pause.
2. **Leaving and returning.** Watch `world/events`. Repeat the `people` command above with 0 (Docker uses `os/tools/virtual-lamp-docker.sh sim people 0`). Wait for the departure event, allowing about a minute and a half. Then repeat with 1 and look for the arrival.
3. **Its own body** (real voice). Ask “Hey Lamp, are you standing?” Compare the reply with `body/posture`. Try it again when the lamp is folded.
4. **A conversation** (real voice). Give it an invented fact, talk about something else, then ask about the first thing.
5. **Why did it do that?** Look at `act/progress` for the outcome of a request. For the timer, follow its cause to `mind/decision`. An action the lamp started itself can lead to `thought/step`. A turn or light with cause `attention` or `called` can be a direct reaction with no line or thought step to find.

If something breaks, describe the action, expected result and observed result on [#13080](https://github.com/autonomous-ai/physical-ai/issues/13080). Keep raw messages private. They can contain people's words, names and other personal details.

## What runs

| Program | What it does |
|---|---|
| `pai-hear`, `pai-speak`, `pai-sound` | the ears for words, the voice and the loudspeaker. In the container with the relay key; without it a stand-in takes their place |
| `pai-world` | who is there, what happened and the lamp's current state |
| `pai-thought` | the thinking: a step at a time, all day, each ending in what it wishes to do |
| `pai-mind` | was that line for the lamp? And every word it says |
| `pai-act` | gives each wish its turn, and tells how it ended |
| `pai-gate` | what holds the lamp: a closed slide, a mute, "stop" |
| `pai-attention`, `pai-expression` | where it looks; its idle life and its feelings |
| `pai-posture`, `pai-light`, `pai-body` | standing or folded; the ring; the arm |
| `pai-memory`, `pai-schedule`, `pai-skills`, `pai-controls` | what it knows; what is due; its habits; the touch pads |

Each program starts only if its binary is beside `pai-sim`. If one is missing, the start says so in one line and the lamp runs without it.
