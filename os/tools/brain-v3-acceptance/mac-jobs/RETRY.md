# A second delivery and a second job

Mac 1, simulated lamp, two real child processes in one scratch folder. The adapter permits repeated launches. Each invocation appends a line even if it has already written that line before. The evidence includes the launch count, both marks, the task numbers and the store's last dispatch state.

## Two calls during one answer

Use a native build of the checkout under test as described in the README. The test scripts may live on a separate branch. Use fresh, short paths under a private directory.

```sh
bin="$CARGO_TARGET_DIR/debug"
python3.12 -B "$scripts/numbered.py" "$bin" "$scratch/both"
python3.12 -B "$scripts/numbered.py" "$bin" "$scratch/restart" --restart
```

The scripted model asks for approval, then requests two different jobs on the same computer. In the second play, after the first worker exits and before returning its ID to the lamp, the test kills only the local trial’s task service. It starts a replacement against the same store. Both tests require two distinct preparation IDs, two accepted tasks, two workers, two replies and exactly one of each mark. A failed assertion is a miss. The model's two replies are recorded separately from the worker count.

[Control runs](retry-control.json) on `809c812aad`, before the single-request change. In both uninterrupted trials two workers finished. Both restart trials recovered the first worker and invalidated the second preparation. There was one mark in each. The second tool answer was `no_status` once and `timed_out` once. The first pair of trials used a strict adapter which also refused ordinary cleanup of an idle session. The repeat allowed a normal close for that finished worker. This left the counts unchanged.

## One published request ID, delivered again

```sh
for case in drop restart interrupt identity
do
  python3.12 -B "$scripts/one.py" "$bin" "$scratch/$case" "$case"
done
```

These tests run a real simulated lamp for its world and gate. A test publisher on its local Mac bus stands in for the talker. The test resends the original typed `tasks/request` event with the same ID. It deliberately ignores the first answer. The adapter is local and accepts repeated launches. An extra launch always writes an extra line. The `restart` case restarts the task service after acceptance. The `interrupt` case kills it after the first mark and before the adapter returns the agent ID.

[2776258b, direct requests](requests-2776258b.json). In all three cases the test published seven events across two request IDs, with two launches, two accepted tasks and two marks. The identity probe waits for the second job to end, then resends job 1 with just one field changed. The outcome for a changed person, line or destination was `did` each time. Different words gave `dropped / request_conflict`. No extra worker ran. This check establishes what the task service says on reuse of a number. It does not test whether somebody can manufacture an ID through the talk model.

[2776258b, two calls during one answer](retry-2776258b.json). The uninterrupted play passed. In both interrupted plays job 2 entered the queue before the service died. It was invalidated on restart with no launch attempt, yet the talker got `started` twice. In the direct restart tests job 2 was first published *after* the restart. That difference explains how those tests can pass while the two-job conversation fails.

Before the first valid direct play I tried the service alone, without the virtual lamp’s live gate, and used the host process clock. These setup attempts reached no worker. The final driver uses the running virtual lamp and the timestamp from its latest task progress frame. The conversation trials use the virtual lamp's own normal clock throughout.

## A new line while a job is running

[Bench M2 (b), 10 disconnected model calls](https://github.com/autonomous-ai/physical-ai/issues/12964#issuecomment-8087796816) produced two different first actions. These two scripted Mac trials exercise the consequences of those actions. They do not estimate how often a model chooses them. Each driver waits until the first worker has appended a line and is blocked on input. Only the trial's own workers can be stopped. The first tool says `started`. The follow-up is “Start it again.”

```sh
python3.12 -B "$scripts/again_live.py" "$bin" "$scratch/new-start" start
python3.12 -B "$scripts/again_live.py" "$bin" "$scratch/new-stop" stop
```

[1dc4bec2](again-1dc4bec2.json), same runtime as 2776258b. A fresh start of the same work generated a different ID. Two workers wrote identical lines, with the first process still running at the second launch. A stop without a number closed the only worker (SIGTERM), with one mark. The play ends after the first tool answer on the second line. No claim about a subsequent action by the model follows from that.

## Verification of db96dd01fe

[All nine trials](retry-db96dd01.json) used the same adapter and fresh scratch directories on Mac 1. All nine recorded exactly two launches, one “one” and one “two”. The uninterrupted conversation and both repetitions of the interrupted conversation had two accepted jobs. None of the workers remained running.

The original identity check expected `request_conflict` even for an address with no agent. Its assertion failed. The unconfigured robot correctly refused the request as `no_agent_there`. To check an actual alternate destination, I registered a second simulated computer in the fixture. The `profile` record covers that repeat. Changed person, original line ID, configured computer and work text each got `request_conflict`. The exact replay got `did`. The unconfigured robot still got `no_agent_there`. None of the probes launched anything.

The direct unread-answer, restart-after-acceptance and interrupted-launch tests passed again. For a separate queued-job test, run the following with a fresh scratch folder.

```sh
python3.12 -B "$scripts/one.py" "$bin" "$scratch/queued" queued
```

The first worker already wrote its mark but the test adapter was withholding its answer. The task store showed 1 as `attempting` and 2 as `queued`. The replacement service recovered 1 and finished 2 before the test sent any replay. The latter probes checked that extra deliveries left the result alone. This tests the task service restarting with the same OS boot ID. A reboot of the entire lamp was outside this trial.

## A new line with one job still running on 4ad228eeda

[Observed calls and positive control](again-4ad228ee.json). Run the two commands under the new-line test above and the control below with three fresh scratch folders.

```sh
python3.12 -B "$scripts/again_live.py" "$bin" "$scratch/explicit" beside
```

The repeated start returned `already_under_way` with the first job still alive. The stop returned `stopped` and terminated it. Each had exactly one job, one worker and one mark. In the control I changed only the second call, adding `beside: true`. It started another worker while the first was still waiting. Both wrote once under different job numbers. These scripted calls check what the tools do. They do not measure how often a model chooses a stop or sets the flag.
