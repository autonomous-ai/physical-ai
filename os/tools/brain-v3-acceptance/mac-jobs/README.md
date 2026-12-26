# Computer jobs on a Mac

Run from the repository root on macOS with Python 3.12 and the Rust toolchain for this build. Choose a short private path under home. The virtual body refuses a lock below a group-writable parent such as the system temporary folder. Use a fresh directory for each batch.

```sh
umask 077
scratch=$(mktemp -d "$HOME/lj.XXXXXX")
export CARGO_TARGET_DIR="$scratch/target"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
(
  cd os && cargo build --locked -j 5 -p pai-sim -p pai-body -p pai-control \
    -p pai-skills -p pai-expression -p pai-world -p pai-posture -p pai-gate \
    -p pai-light -p pai-attention -p pai-mind -p pai-thought -p pai-act \
    -p pai-tasks -p pai-bus --features pai-bus/sim-paths,pai-sim/sim-paths &&
  cargo build --locked -j 4 -p pai-controls -p pai-bus --features pai-bus/sim-paths
)
scripts=os/tools/brain-v3-acceptance/mac-jobs
python3.12 -B "$scripts/batch.py" "$CARGO_TARGET_DIR/debug" "$scratch/r" 1
python3.12 -B "$scripts/trial.py" "$CARGO_TARGET_DIR/debug" "$scratch/control" find 2 --early
```

## What the count covers

Five fixtures per kind, each with a new virtual lamp, a private task store and its own project. The lamp hears synthetic lines. The test model treats them as addressed to the lamp, offers to do the work, then calls `start_agent_task` when the person says yes. The driver waits for the completed question on `voice/line` before giving consent. The test runs with one person in a private room, silent speech timing, and the camera and microphone off.

The lamp runs native `pai-mind`, `pai-act` and `pai-tasks` with `--tasks-outside`. The stand-in at the computer boundary implements the subset of the Harness CLI that the service calls. It accepts only the exact task and target of this fixture. It launches a real, fixed Python worker in the case's project and reports its process state, exit and output. It cannot evaluate a model command. There is no paired machine, agent inference, external model or credential. The adapter tests the lamp's protocol and real Mac file and process effects. Actual pairing, network transport, agent reliability and the model's choice to ask first remain untested.

- A search must return the path inside the named folder, ignoring a same-name file elsewhere.
- A listing must be sorted, saved to the requested file and said back.
- An edit must change the right file while preserving an unrelated match.
- A script must run in its own process and return the sum of the fixture's numbers.
- A missing input must give exit 1, leave the project intact and produce the correct failure message.
- A stop must reach the running job. The worker writes a readiness marker and blocks on a FIFO. A successful stop would terminate it before cleanup and leave no size file. A refusal or a cleanup signal earns no credit.

The result script matches the worker's answer in the last incoming model message. The scorer checks for a single uncut result on the voice bus, the exact files, the process outcome and a single start after approval. A computer refusal to stop is reported separately. Every case stays in the denominator. The separate control asks the model to invoke the tool directly on the first request and gives no yes.

## Evidence

`cases.json` contains the score and observations for each case. Case numbers are one-based. Folder names use the first and last letters of the kind and a zero-based index. For example, `fd0` is the first find and `sp4` is the fifth stop. To rescore one locally, run `python3.12 -B "$scripts/measure.py" "$scratch/r/sp4"`. Raw task, voice, process and model logs stay in the scratch folder.

For an independent worker control, run `python3.12 -B "$scripts/check_workers.py" "$scratch/local"`. This bypasses the lamp, calls the adapter directly and checks all 30 process outcomes and projects in a separate tree. It explicitly sends `close` to each waiting worker. It contributes no points to the lamp count.

## Repeating the startup check

The six third cases all missed their first question on the measured run. Keep those first attempts. In six new directories, wait for the action library announcement and world service before placing the person in front of the lamp. Collect the results after all the services have stopped. The collector reads the last stored dispatch state from SQLite and counts tool responses and completed lines. Only the control's elapsed times, counts and exit codes are retained.

```sh
mkdir -m 700 "$scratch/w"
for kind in find list edit script fail stop
do
  python3.12 -B "$scripts/trial.py" "$CARGO_TARGET_DIR/debug" "$scratch/w/$kind" "$kind" 2 --ready
done
python3.12 -B "$scripts/collect.py" "$scratch" > "$scratch/cases.json"
```

The test model says “No matching response.” for an unhandled tool reply. A turn with that fallback fails the strict conversation check even if the result arrives later. The separate `result_count` gives the number of exact uncut results. `before_yes` in the direct control is the driver's observation after waiting for the question. It sends no second line.

## Start and stop regression tests

With the computer-job changes, exercise the actual conversation twice in one model answer and inspect each worker. The adapter refuses a close on a different machine, a different agent, or without the explicit option to stop a running process. The adapter-only check tries all three refusals before the valid close. Use a new scratch directory for each run.

```sh
python3.12 -B "$scripts/trial.py" "$CARGO_TARGET_DIR/debug" "$scratch/twice" list 0 --ready --repeat
python3.12 -B "$scripts/check_dispatch.py" "$scratch/twice"
for n in 0 1 2 3 4
do
  python3.12 -B "$scripts/trial.py" "$CARGO_TARGET_DIR/debug" "$scratch/stop$n" stop "$n" --ready --close-told
done
python3.12 -B "$scripts/check_dispatch.py" "$scratch"/stop[0-4]
```

The repeat must leave one stored task and one new process. A stop must send exactly one close with the original machine and agent. A refusal or an unconfirmed stop is never counted as stopped.

The deployed task service passes `--close-told`. Omit it for the negative control. In that mode the worker stays blocked and the trial driver cleans up its own child after scoring. The strict check still fails.

For a joined session, apply `joined.patch` only in a disposable test checkout of the combined build. Run `cargo test -p pai-tasks --lib -- joined_the_persons_session` from `os`. This asserts that a spoken stop leaves the same store revision, tells the caller `remote` and schedules no close. It then completes and acknowledges the existing session's task normally.

## Offline inputs for the late-answer count

`python3.12 -B "$scripts/late.py" > "$scratch/late20.jsonl"` writes 20 request bodies, one per line. It makes no network calls. The template is the virtual lamp's talk request after a real unconfirmed start in the fifth repeat, with a fictional project and a scripted first tool call. The other 19 change the task in the two lines the lamp remembers and the arguments it sent. All include the same approval, result, 30 tools and temperature. The simulator model name is a placeholder.

To count retries, the assigned model tester takes the first model completion per input after the tool result. Count each reply with another `start_agent_task` once. Record every such call's raw task and destination, and any missing replies separately. Execute no tools.

For two distinct jobs on the same computer, `python3.12 -B "$scripts/held.py"` writes a second set of twenty. The user and the approval question now name both jobs. The first tool got the original unconfirmed response. The second call was held and got `not_sent`. In the next completion count any retry, any claim that job one is running, and any suggestion job two was handed over or might be running. List missing replies separately. These inputs leave the first batch unchanged.
