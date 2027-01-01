# Try Brain v3 on your lamp

From the repository root, replace `lamp-7071` with your lamp's name or IP address.

```sh
os/tools/brain-v3-arm/on-my-lamp.sh on lamp-7071
os/tools/brain-v3-arm/on-my-lamp.sh check lamp-7071
os/tools/brain-v3-arm/on-my-lamp.sh back lamp-7071
```

Use a checkout with `origin` pointing at autonomous-ai/physical-ai, Python 3.9 or newer, Git, tar
and GitHub CLI signed in with access to Actions. Set up [SSH by key](../../docs/joining.md#setting-up-a-lamp)
to `orangepi` first. The lamp needs passwordless sudo, Python 3 and free space for the build and backup.
Use only your own lamp. **The arm moves by itself. Don't put a hand on its head or in its way while it moves.**
Stay at least a metre beyond its full reach, even when it is still. During a switch
the arm can fold and stand again. The trial runs `pai-body` and `pai-act` from the same build
with the lamp's own calibration. If the arm service is stopped, masked or failed, `on` stops
before switching. A trial only restarts a running motor. If the motor stops before any units
change, the updater resumes. If it stops after the switch begins, use `back` and check the lamp.

- `on` shows the lamp and build and asks before connecting. Press Enter to cancel. It takes the exact
  `first/brain-v3-lamp` tip the team has tried on a lamp. If that build is unavailable it stops.
  Developers can use `on --newest lamp-7071` for the most recent successful ARM64 build in
  `first/brain-v3` history, including merged branches. Use a full history for that search.
  Before contacting the lamp, both paths require the build and your checkout to carry the same
  [list of withheld dances](../../acts/later.json). All regular moves remain available.
- The computer checks the build's source tree, binary hashes and any missing models it downloads from
  the build's `models.json`. It keeps the artifact and source of the build being armed in
  `~/.cache/lampos-brain-v3-arm/<sha>/` (or `$ON_MY_LAMP_CACHE`), so the next lamp on the same build
  downloads nothing, and removes any other build there. Models are kept once, by SHA-256, in `models/`,
  for every build that lists them; models the build doesn't list are removed. A cached file that fails
  its check is downloaded again. It removes only what it made, and refuses a non-empty folder without its
  `.lampos-brain-v3-arm-cache` marker. A second arm started meanwhile names the first one's pid and waits for it.
  The first switch saves the lamp's settings and data on the lamp in
  `/var/backups/pai-brain-v3/before.tar`. This is private, may contain credentials and is never uploaded.
  Later trials keep this first copy. The archive includes user-created skills, sign-ins and agent state.
  It skips reinstallable runtimes and program trees. The agent (Hermes or
  OpenClaw) rests while it is copied and is started again right after, also if the copy fails. Everything else
  goes on writing: `on` names each folder that was written to meanwhile, and a database in it and its log
  may be from different moments. Before writing, the lamp budgets the backup, twice the transfer and
  2 GiB spare on each affected filesystem.
- Let the lamp settle, then run `check` to see the branch, commit date, mute and arm service status.
  If a switch is interrupted, use `check` and then `back`. If the version a switch starts would be
  open where the other is muted or asleep, the switch stops; one that starts muted goes on. Check privacy on the lamp. The tool never writes either mute record.
- `back` returns to the installed software. The arm stays on. If the motor service stopped during the trial,
  returning to the installed software leaves it down for inspection. If the motor is starting or
  stopping, stay clear. The switch waits up to 225 seconds for it to settle. If it times out
  before taking the trial off, use `check`, then retry `back` once it settles. Restarting also ends the trial.
  The trial pauses automatic updates, including the rollback timer. `back` removes only the updater
  masks the trial created and starts only what was running before. Once the build has been sent, the lamp
  makes its backup and switches by itself: **a lost SSH connection no longer ends an `on`. Stay clear of
  the arm** until you have reconnected and `check` has answered.
  Both return paths leave changes to the lamp's data in place. Older software may set newer files aside.
  The backup is for recovery and is never automatically restored.
  Before each `on` or `back` switch the lamp lays the `lamp_side.py` this computer sends now in its trial folder, logging both SHA-256s and keeping the older copy beside it under a dated name, so a fix merged after the arm still applies at `back`.

Run `python3 -IB os/tools/brain-v3-arm/on-my-lamp-test.py` for offline checks.

## The B arm's switch script

Part of [Brain v3](../../docs/brain-v3.md)'s test rig. The A/B bench ([`brain-v3-bench`](../brain-v3-bench/README.md)) switches a test lamp from A, the lamp as it runs, to B, a lampOS build, and back. `arm.py` makes the script that does it, `barm-steps.sh`, from one downloaded ARM64 artifact:

    gh run download RUN -n lampos-arm64-SHA -D ART
    python3 -I os/tools/brain-v3-arm/arm.py ART --out barm-steps.sh

Run it from a checkout at the artifact's commit, or name one with `--root`: the build is read from there. It prints the script's SHA-256, the one to post with the build.

**The build itself is the one source of what goes on.** No list of programs is kept here:

| What | Read from |
|---|---|
| the units, whole: start line, settings, sockets, timers | `os/deploy/product` |
| the programs | those the units start, and what the updater puts beside them (`BESIDE`, `BESIDE_IF_CARRIED` in `install.rs`) |
| the models | `models.json`, by their sums. The files are the lamp's own, wherever its build keeps them. One the lamp hasn't goes in `DIR/files`; without it `on` changes nothing and names it |
| the skills and the Python SDK | the updater's lists (`install.rs`, `sdk_tree_files.rs`) |
| what is stopped | the units the build no longer has, `RETIRED` in `install.rs` |

**What stays the lamp's own.** Each exception has its reason, and the script says both at its top:
- the updater and what it runs ([its folder kept its old name](../../docs/renamed-build.md); `/usr/local`): it looks after A;
- `pai-body`, unless `--take pai-body` asks for it (`ASKED`). One that didn't run when `on` began, also after a fault, is held off, by a mask in the same folder, before systemd reads the units again: the lamp's target would start it otherwise. `back` leaves it held off, a reboot ends it;
- whatever `--leave UNIT=REASON` names. What starts the same program stays with it;
- a unit the lamp's owner masked. One they turned off isn't started, and is the build's if something starts it;
- everything that is the person's or this lamp's: `/etc/pai`, `/var/lib`, and the lamp's own drop-ins, which apply to the build's units too. Only a start line in one of them doesn't win.
- a unit in neither build (the agent's gateway, the speaker's level). The gateway (`GATEWAYS`) is shown the build's programs, skills and SDK, as it runs the build's tools.

**How it goes on.** Nothing of A is written. The units go in `/run/systemd/system.control`, which systemd reads before `/etc` and which a reboot empties, so a reboot returns A. The programs, models, skills and SDK go in `/opt/pai-brain-trial/shown`, laid out as the updater lays them, and each program of B is shown that folder at `/opt/pai` by its drop-in (`zz-b-arm.conf`), so a path in a program's own code leads to the build's too. What the build says nothing of is there as the lamp has it, and the Store apps are the lamp's live ones. A unit's own condition on such a file (`ConditionPathExists=`) is asked of the build's, as systemd looks for it before the program has that view: the one change to a unit. Skills and SDK are shown to the units that read them (`READERS`, and every unit that names them).

**On the lamp** (as root, with the binaries, `carried.tar` and the script in `/opt/pai-brain-trial`):
- `barm-steps.sh on /opt/pai-brain-trial`:
  - checks the sums and lays B out while A still runs. Whatever is missing ends it there, with nothing changed. It also refuses while a B of a script from before 26 Dec 2026 is on: that one's own `back` takes it off;
  - notes how each unit of A was, and the person's mute as it finds it, in `/run/pai-b-arm`. A second `on` keeps the first notes;
  - stops what the build no longer has, puts the units in place, and starts everything the lamp's target, sockets and timers have, and what else runs now. What only a boot starts isn't started;
  - names what didn't come up and exits 1. The rest is on.
- `barm-steps.sh check` exits 1 unless each of these programs runs, or is held off by its own condition, or ended well by itself; everything of the build that runs is the build's own file; nothing it no longer has runs; the skills are the build's; and the mind and the stream reach their model, by the newest word of each on it: one that couldn't at start, before the network was up, says so as soon as it gets an answer. Each failing line says why, on its own `B is not fully on: …` line. What was down as A too is said and doesn't fail it. A lamp's journal keeps under an hour, so on a mind that has run longer the start's word on its model is gone. When that word is missing, `check` prints when the mind's unit came up and the mind's newest answer, and the missing word alone fails nothing. It says the mute now beside the one B found: a change is said, never a failure, since a person may mute while B is on.
- `barm-steps.sh back` returns A as it was, clears the notes, and keeps `/opt/pai-brain-trial`. It exits 1 and names any of A's programs that ran before and didn't start.
  - What the programs keep in `/var/lib` isn't put back: it is what B left. A program of A's that can't read it sets it aside whole and begins empty, as after an update that is undone. `back` names each such file and exits 1. A reboot while B is on brings A the same way, and nobody names it then.
  - A skill a person made, changed or removed while B was on is so on the lamp after it. What can't take its name on the lamp back is put in `/opt/pai-brain-trial/kept`, and said.
- `barm-steps.sh previous [SCRIPT DIR]` puts the B before this one back in one step, never A: this B's `back`, then that B's own `on` with its DIR, so its own sums, units and drop-ins are the ones put on. Each `on` keeps its script and DIR in `/opt/pai-brain-trial/runs/current`, and the one before moves to `runs/previous`, which is what `previous` takes by default. A script from before this record (the 06:30 build's on 23 Dec) is named with its DIR: `barm-steps.sh previous /opt/pai-brain-trial/<0630>/barm-steps.sh /opt/pai-brain-trial/<0630>`. With no B before, it changes nothing. If A doesn't fully start again in between, it's said, and the previous B goes on anyway.

**Its tests:** `python3 -B -I os/tools/brain-v3-arm/arm-test.py`, run by the brain v3 tools workflow on each pull request that changes the tool. They run the script whole against a stand-in for systemd. The rehearsal, which runs it against the real one with two real builds, isn't in this branch: it was kept beside it ([`9ee2dc8635`](https://github.com/autonomous-ai/physical-ai/blob/9ee2dc8635/os/tools/rehearsal/README.md), 26 December 2026).
