# The B arm's switch script

Part of [Brain v3](../../docs/brain-v3.md)'s test rig. The A/B bench ([`brain-v3-bench`](../brain-v3-bench/README.md)) switches a test lamp from A, the lamp as it runs, to B: today's programs run from a Brain v3 build's binaries, and Brain v3's own parts are added. `arm.py` makes the script that does it, `barm-steps.sh`, from one downloaded ARM64 artifact:

    gh run download RUN -n lampos-arm64-SHA -D ART
    python3 -I os/tools/brain-v3-arm/arm.py ART --out barm-steps.sh

Run it from a checkout at the artifact's commit, since the added parts' units are read from it. It prints the script's SHA-256, the one to post with the build.

**The set** (`--swap`, `--new`, `--stop` and `--tools` change it):
- **swapped:** `pai-world`, `pai-mood`, `pai-expression`, `pai-skills`, `pai-tasks`, `pai-voice`, `pai-actions`, `pai-body` and `pai-memory`. Every program that takes `pai-mind.service` as a caller is swapped or added, since today's build of it refuses the mind's asks: `pai-tasks` today would refuse the mind's `tasks/status`, `tasks/prepare` and `tasks/run` (#11875). The tests check it against the code;
- **added:** `pai-posture`, `pai-gate`, `pai-choice`, `pai-attention`, `pai-mind`, `pai-learn`, `pai-light` and `pai-search`;
- **stopped:** `pai-policy`, which Brain v3 has removed (#11999), so only `pai-choice` says `policy/decisions`. `--stop` names today's programs that must not run beside B;
- **carried:** `pai-bus`, the bench's recorder.

**How the voice reaches the mind** (`--hear`): `door`, the default, is the mind's chat door on loopback. `bus` is the private asks `mind/hear` and `mind/words` (#12011), and needs a build that has them. To prove the bus way, make two scripts from one artifact, one for each, and play the same lines with both. `on` of the second changes only the voice's line and restarts the programs, with no `back` between. The chat door goes once the bus way has met the voice team's bars (21 Dec 2026), and `--hear` goes with it:
- **order:** ABBA, door against bus, at least 20 lines an arm, the same lines in the same order;
- **first sound:** the bus's p50 at most 50 ms over the door's, and its p95 at most 100 ms over. Post both arms' p50 and p95, with counts;
- **lines:** none failed, none said twice, none answered under another line's id;
- **"stop":** at least 5 an arm. On the bus every one ends the answer within 1 s, and none does worse than on the door;
- **a call said in two parts** ("Hey Lamp, …", a pause, the rest) is answered on the bus as on the door.

If one misses, post it as a CHECK with its numbers. The door then stays until the PM rules.

**What it checks before it writes:** each binary is in the artifact and matches the artifact's own `SHA256SUMS`, and each added part has a unit here (`os/deploy/product`, else its crate's) that starts it from `/opt/pai/<part>/current/`. Anything else and it refuses. The script is never copied out of a comment by hand.

**On the lamp** (as root, with the binaries and the script in `/opt/pai-brain-trial`):
- `barm-steps.sh on /opt/pai-brain-trial`:
  - refuses, changing nothing, while an earlier build's B is on for a program this script doesn't name. Run `back` first;
  - checks the sums, and copies the binaries to `/opt/pai-brain-trial/bin` (a lamp's `/run` is `noexec`);
  - gives each swapped program a drop-in, `zz-b-arm.conf`, that runs the lamp's own start line from B's binary. Its name sorts after the lamp's own drop-ins, so B's is the one systemd applies;
  - keeps each stopped program down with a drop-in whose condition is never met. Their units are in `/etc`, which wins over a mask in `/run`;
  - writes the added units, and the voice's lines that hand a turn to the mind;
  - restarts every swapped and added program.
- `barm-steps.sh check` exits 1 unless every program runs from B's binary and the voice has the mind's lines, by the way the script was made for. It also fails if a stopped program runs, if an earlier build's B is still on for a program this script doesn't name, if the mind is down, or its model can't be reached.
- `barm-steps.sh back` returns A and keeps `/opt/pai-brain-trial`. It takes off whatever B is on the lamp, an earlier build's too. It exits 1 and names any of A's programs that didn't start.

Units and drop-ins are written under `/run/systemd/system`, so a reboot also returns A.

**Its tests:** `python3 -B -I os/tools/brain-v3-arm/arm-test.py`, run by the brain v3 tools workflow on each pull request that changes the tool.
