# The B arm's switch script

Part of [Brain v3](../../docs/brain-v3.md)'s test rig. The A/B bench ([`brain-v3-bench`](../brain-v3-bench/README.md)) switches a test lamp from A, the lamp as it runs, to B: today's programs run from a Brain v3 build's binaries, and Brain v3's own parts are added. `arm.py` makes the script that does it, `barm-steps.sh`, from one downloaded ARM64 artifact:

    gh run download RUN -n lampos-arm64-SHA -D ART
    python3 -I os/tools/brain-v3-arm/arm.py ART --out barm-steps.sh

Run it from a checkout at the artifact's commit, since the added parts' units are read from it. It prints the script's SHA-256, the one to post with the build.

**The set** (`--swap`, `--new`, `--stop` and `--tools` change it):
- **swapped:** `pai-world`, `pai-mood`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-actions`, `pai-body`, `pai-memory`, `pai-eyes`, so the build's own look pace reaches the lamp (#12388), `pai-control`, so B's gate for a computer's camera, microphone and speaker (the privacy slide open and the lamp not muted, in place of the ring's red dot) reaches it, and `pai-bridge` and `pai-seen`, so the dot's last askers (the SDK bridge and the camera snapshot) go with its drawing. `pai-name` is swapped so the build's own hearing of "Hey Lamp" is the one tested; it keeps the lamp's start line and its models in `/opt/pai/name/models`. `pai-schedule` is swapped so it takes the mind's `schedule/call` (0.177). Every program that takes `pai-talk.service` or `pai-think.service` as a caller is swapped or added, since today's build of it refuses the mind's asks: `pai-tasks` today would refuse the mind's `tasks/status`, `tasks/prepare` and `tasks/run` (#11875). The tests check it against the code;
- **added:** `pai-posture`, `pai-gate`, `pai-choice`, `pai-attention`, `pai-talk`, `pai-learn`, `pai-light`, `pai-think`, the Dec 22 design's stream, `pai-stop`, which hears "stop", "wait" and "hold on" in the sound for `pai-talk` (its unit is in `crates/stop`, and it reads the front-end models the lamp has for `pai-name`), `pai-search`, the mind's web look-ups, and `pai-talk`, the one writer of `call/verdict`, without which every talk the stream asks that answers a line is held as not for the lamp. `pai-think` asks its model through the relay credential `pai-talk` uses, and hears by the swapped voice's `hearing/line`, so a set with it and without `pai-voice` swapped is refused, as for the mind;
- **stopped:** `pai-policy`, which Brain v3 has removed (#11999), so only `pai-choice` says `policy/decisions`. `--stop` names today's programs that must not run beside B;
- **carried:** `pai-bus`, the bench's recorder.
- **beside a swapped program:** B runs it from `/opt/pai-brain-trial/bin`, and it reads or starts from its own folder what lies beside its binary. So `on` first copies everything in its A folder (`/opt/pai/<part>/current/`, read from A's start line) but its own binary: models (the same-voice and turn-end ones), libraries (`libonnxruntime`) and helpers (`pai-body-measure`). Then it installs B's binaries on top, and `HELPERS` carries B's own builds of the helpers a swapped part starts (for `pai-voice`: `pai-same-voice` and `pai-turn-end`). A part with no A folder is said, and the switch goes on. `back` removes the folder with the rest.

**How the mind's answers reach the voice:** as talks on `voice/say`, a piece at a time (contract 0.153), the only way; the mind hears each line on `hearing/line` and `call/verdict`. The script gives the voice `PAI_SECOND_AGENT_URL=bus:voice/say`, so `pai-talk` needs `pai-voice` swapped, and a set without it is refused. The mind's loopback chat door, and `--hear` with it, went once the bus way had met the voice team's bars (set 21 Dec 2026: door against bus in ABBA order, first sound, every line handed over once under its own id, "stop", and a call said in two parts).

If one misses, post it as a CHECK with its numbers. The door then stays until the PM rules.

**What it checks before it writes:** each binary is in the artifact and matches the artifact's own `SHA256SUMS`, and each added part has a unit here (`os/deploy/product`, else its crate's) that starts it from `/opt/pai/<part>/current/`. Anything else and it refuses. The script is never copied out of a comment by hand.

**On the lamp** (as root, with the binaries and the script in `/opt/pai-brain-trial`):
- `barm-steps.sh on /opt/pai-brain-trial`:
  - refuses, changing nothing, while an earlier build's B is on for a program this script doesn't name. Run `back` first;
  - notes the person's mute as it finds it, by the voice's record and the gate's, in `/run/pai-b-arm`. A second `on` keeps the first note;
  - checks the sums, and copies the binaries to `/opt/pai-brain-trial/bin` (a lamp's `/run` is `noexec`);
  - gives each swapped program a drop-in, `zz-b-arm.conf`, that runs the lamp's own start line from B's binary. Its name sorts after the lamp's own drop-ins, so B's is the one systemd applies;
  - keeps each stopped program down with a drop-in whose condition is never met. Their units are in `/etc`, which wins over a mask in `/run`;
  - writes the added units, and the voice's lines that hand a turn to the mind;
  - restarts every swapped and added program.
- `barm-steps.sh check` exits 1 unless every program runs from B's binary and the voice has the mind's lines, by the way the script was made for. It also fails if a stopped program runs, if an earlier build's B is still on for a program this script doesn't name, if the mind is down, or its model can't be reached. Each failing line says why, on its own `B is not fully on: …` line. A lamp's journal keeps under an hour, so on a mind that has run longer the start's word on its model is gone. When that word is missing, `check` prints when the mind's unit came up and the mind's newest answer, and the missing word alone fails nothing. It reads `pai-think` the same way: its model's word, and its newest `pai-think: step <id>: …` line. A stream that hasn't stepped yet (it never steps asleep or offline) fails nothing; one that can't reach its model fails. Last, it prints the mute beside the one `on` found: `mute: open, as B found it`, or `mute: muted; B found it open`. A person may mute while B is on, so a change is said and never fails. A running voice's record says muted for its restart guard, with a marker beside it that names the record; that isn't counted as a mute.
- `barm-steps.sh back` returns A, clears the mute note, and keeps `/opt/pai-brain-trial`. It takes off whatever B is on the lamp, an earlier build's too. It exits 1 and names any of A's programs that didn't start.

- `barm-steps.sh previous [SCRIPT DIR]` puts the B before this one back in one step, never A: this B's `back`, then that B's own `on` with its DIR, so its own sums, units and drop-ins are the ones put on. Each `on` keeps its script and DIR in `/opt/pai-brain-trial/runs/current`, and the one before moves to `runs/previous`, which is what `previous` takes by default. A script from before this record (the 06:30 build's on 23 Dec) is named with its DIR: `barm-steps.sh previous /opt/pai-brain-trial/<0630>/barm-steps.sh /opt/pai-brain-trial/<0630>`. With no B before, it changes nothing. If A doesn't fully start again in between, it's said, and the previous B goes on anyway.
Units and drop-ins are written under `/run/systemd/system`, so a reboot also returns A.

**Its tests:** `python3 -B -I os/tools/brain-v3-arm/arm-test.py`, run by the brain v3 tools workflow on each pull request that changes the tool.

A lamp may have a program of its own by an added one's name: `main`'s `pai-mood` is another program than B's.
Its unit in `/etc` would win over B's in `/run/systemd/system`, so B's goes in `/run/systemd/system.control`,
which systemd reads first. `back` takes it away and starts the lamp's own again.
