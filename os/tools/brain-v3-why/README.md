# The why tool

Part of [Brain v3](../../docs/brain-v3.md)'s test rig. From a bus recording (`pai-bus record-all`), it prints one act's chain by id, in order, with the time between each step. The chain runs from the impulse or the line that began it, through the choice's verdicts and reasons and the mind's decision, to the ask, the outcome and what `pai-learn` noted after it.

    python3 -I os/tools/brain-v3-why/why.py REC.jsonl ID
    python3 -I os/tools/brain-v3-why/why.py REC.jsonl --list

`ID` is any id on the chain: an impulse's, a line's, a mind decision's or an outcome's ask. Each gives the same chain. `--list` names the impulses and lines in the recording. A reminder said at an opening, from [the test's recorded scene](fixtures/reminder-at-an-opening.jsonl):

    the chain of impulse i-skills-7f3a-1, 7 steps
          10.000 s             impulse  i-skills-7f3a-1 from reminders: owed, for words, its skill can say it plain  (n 1)
          10.250 s    +250 ms  choice   wait, why: speaking, opening: to_me  (n 3)
          13.400 s   +3150 ms  choice   go, why: opening, to the mind, opening: settled, within 1500 ms  (n 10)
          13.460 s     +60 ms  mind     d-mind-91b0-2 on the moment i-skills-7f3a-1: said  (n 11)
          13.600 s    +140 ms  ask      d-mind-91b0-2-s1 to voice: say (begun; read from its outcome)  (n 13)
          15.900 s   +2300 ms  outcome  voice say: did, took 2300 ms  (n 13)
          25.900 s  +10000 ms  learned  went_on, 10000 ms after  (n 14)

`n` is the recording's line number, so each step can be found in the file.

## The links it follows

They are [the contract](../../docs/brain-v3-contract.md)'s:

- A choice (`policy/decisions`) names its `impulse`.
- A mind decision (`mind/decision`) names its `cause_id`: the line's id, the impulse it took at a moment, or the outcome it repairs. A repair is followed one step on.
- The mind's asks are its decision's id and a place (`<id>-a1` for an act on a line, `<id>-s1` for a moment's words). Every other ask carries its `cause`, such as a skill run plain for its impulse.
- An ask travels to its actor's socket, not on a topic, so the recording does not hold it. Its step is read from its outcome: begun at the outcome's `at_us` minus `took_ms`.

Times are the bus header's `at_us`: the scene's clock when the scene is recorded on it. Lines that can't be read are counted and left out. Exit 0 when the id is found, 1 when it isn't, 2 on wrong use.

## Tests

    python3 -I os/tools/brain-v3-why/why-test.py

They cover:

- the recorded scene, from each of its ids;
- the line answered meanwhile, as a chain of its own;
- a skill run plain for its impulse;
- a repair of a failed act;
- an outcome with no known cause;
- wrong use.
