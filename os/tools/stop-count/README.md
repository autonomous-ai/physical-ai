# stop-count

How often the talker's real model says `stop` when somebody asks the lamp to stop, and how often when nobody does
(contract 0.122).

`cases.json` has 34 invented lines: 12 that ask the lamp to stop its story or its dance, and 22 that don't, most with
"stop", "quiet" or "enough" in them ("Don't stop, I like this one."), four of them a television's. Nothing a person said
is in it.

1. **Make the requests,** from the tree to be counted, so they hold its own prompts and functions. No model and no key:

       cd os
       export STOP_ASKS=/some/new/file.jsonl
       cargo test -p pai-mind --test program the_requests -- --ignored

   On a Mac: the talker takes a line from the voice alone on Linux.

   For `watching.json` below, also `export STOP_CASES="$PWD/tools/stop-count/watching.json"`.

2. **Send them,** with the model and base the lamp's door names:

       python3 -I os/tools/stop-count/count.py "$STOP_ASKS" --base URL --key-file FILE --model NAME

It sends 170 asks, six at a time. A stop nobody asked for costs more than a broken sentence: `pai-gate` then holds
the lamp still until someone speaks to it or touches it.
`count-test.py` checks the counting on loopback.

**What it leaves out:** each request is the first after a start, so the model isn't told what the story was, and the line
is written, not heard. The lamp decides those.

## `watching` and `reports` (contracts 0.167 and 0.168)

`watching.json` has 27 invented lines, and each says what it `wants`: that the lamp looks no more or looks again, that
its reports are told of or stopped, a plain `stop`, or none of these, as "look away", "can you see me?" and "I have to
send the report to my boss". The same two steps count them. An answer is as wanted only when it calls that and no other
of the two; a case that wants neither may still move. The table names what was called instead.
