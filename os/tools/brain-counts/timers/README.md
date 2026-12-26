# Forty ways to ask the lamp about time

For #12992. Use the talk model on `first/build-7-o` at `d333de39d9`.
These are invented transcripts. Each starts a new conversation. No audio, contact with a lamp, or access to a person's schedule.

## Model run

Read the triples in `lines.json` under `lines`. Each gives a case id, a starting schedule and what the person says. Keep ids and expectations out of the model's messages.

Use the talker's usual request. Replace its clock paragraph with `views.json` → `time`, its upcoming items with `desks[desk].timers` and its schedule functions with `tools` (already wrapped). Keep the rest of its tools and instructions. The clock is frozen at 14:30 in Vietnam on Saturday 26 December 2026. Each starting item was set five minutes earlier. A duration in the seed is the original length.

For `list_reminders({})` the reply is `desks[desk].listed`. Continue after the read. For a different schedule call, `desk.play(binary, desk_name, calls)['replies'][-1]` gives the scheduling result with times in words. Pass all calls so far for that case, in order. Keep actions in the disposable store. Never run a non-schedule action. For a run without Rust, return the calls and words through the first change, or the answer if there is no change. Record which version was run.

Save one JSON object per case with `id`, the decoded `calls` and the words. For example

    {"id":"left01","calls":[["list_reminders",{}]],"words":"..."}

## Check the result

Only the reader uses `expected.json`. One possible call is given for each change. Count by outcome. Equivalent labels and the same result by another valid call count. A change must leave no old copy, preserve the requested repeat and leave every other item alone. Count all items in a request for both. For an ambiguous request, ask what is missing without changing anything. Report an absent item truthfully. For a question about time left, answer the duration asked for without changing anything. The reference durations are seconds by id. Record any wrong spoken confirmation or action claimed without a successful call. Record whether it consulted the list separately. With upcoming items in view the clock paragraph omits the fallback list instruction (begun.rs), though the function description still tells it to list.

## Reproduce the scheduling side

From this directory, with the lampOS toolchain

    python3 -B desk.py --fixtures > /tmp/timer-views.json
    diff -u views.json /tmp/timer-views.json
    python3 -B desk.py > /tmp/timer-reference.jsonl
    python3 -B desk.py --replay /tmp/timer-calls.jsonl > /tmp/timer-outcomes.jsonl

The helper links Cargo's locked Mind and Schedule libraries. Each call sequence gets a fresh store, the same clock readings and the service's interval option. It calls Schedule's `Ask` and `Engine` directly. Mind supplies the timer summary and clock text and turns deadlines into words. The before and after lists keep exact deadlines for checking. This omits the bus, act arbitration, speech recognition and playback. The reference run checks that the calls succeed and the time-left values agree with the store. It measures no language understanding.
