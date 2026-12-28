# Counts on the talk's functions

What stands in the talk's request as functions, asked of our Qwen in today's words and in shorter ones. Each script prints
one line for an answer that is wrong and one for the total; the first argument is the file its answers go to.

    SLOT=HHMM-HHMM URL=… KEY=… python3 -B pair.py OUT.jsonl 2

`SLOT`, if given, is a count's place in UTC: outside it nothing is asked. `MODEL` and `EXTRA` ask another model than our Qwen. `run_lib.py` keeps the rules of #13006.
`req0.json` is one request of the virtual lamp, `today8.json` and `short8.json` are the two sets of functions.

| script | what it asks |
|---|---|
| `count.py` | the 100 lines, what is right for each, and `judge` |
| `pair.py` | both sets beside each other, in turn, as many rounds as you say |
| `six.py` | the 100 lines, and "stop that" with and without what the answer means |
| `both.py`, `deeds.py` | what is said beside a deed, short sentence and today's; `both.py OUT moves`: moves and being something |
| `ringing.py` | "what's that ringing?" with a timer still running |
| `morning*.py`, `nobody*.py`, `viet.py`, `tell3.py` | "what did we talk about?", then "yes, please" by the same person, somebody else, nobody known |
| `slot.py`, `after.py`, `which.py` | words a function answers with; "softer"; the CV on the computer |

`read_out.py OUT`: eight answers of functions, in their text of today and as `bench-m2/told-not-read-out` has them; how often one is read out in its own words, and whether what matters is said. 48 calls.

`light_lines.py OUT`: the shorter ones with `light` in today's text, on the lines about light and "softer". 78 calls.

`limits.py OUT`: when a function is *not* to be called, the limits that went from the shorter texts, one by one: today's, the shorter ones, and those with two limits put back. 114 calls.

`said_with.py OUT`: do words come with the call of a timer, a setting, a skill or work handed over: the functions as they are, and with the words in the call. At most 156 calls.

`tell_them.py OUT`: words first and the timer set: is what it has left to tell told, in today's sentence and as the fact? 60 calls.
