# skill-ends

What became of each skill in a recording of the bus: begun, played, ended, told.

    python3.12 os/tools/skill-ends/count.py RECORDING.jsonl

One row for each run, of `pai-tasks` (a skill it reads and plays) and of `pai-skills`:

- **Seconds to its start and to its first act** count from the end of the line that asked for it, as heard.
- **Moves**: done out of asked, and how many different ones. The body doesn't name the work a move is for, so it goes by
  the turn `pai-act` gave the agent (`act/turns`) while one work was under way. With two at once it says how many it can't
  tell.
- **End** is what `tasks/progress` or `skills/events` says. `no end` is a run still open when the recording stops.
- **Acts begun after its end or a stop** should be 0.

It prints no words. `--words` adds what was heard; that output stays on the machine, as the recording does.

`count-test.py` checks the counting on made-up recordings.

**What it leaves out:** whether the moves looked like what was asked, whether an answer was right, and which line a run of
`pai-skills` was for: its topic doesn't say. Those are watched and heard.
