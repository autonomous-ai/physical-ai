# bus-lamp.tsv: how the messages came, on one lamp, for eight hours

Counted by `lamp.sh` on a test lamp in an office, 26 December 2026, 01:03 to 09:20, ten minutes at a time, by listening alone. Times are Unix seconds. Names of messages, numbers and program names only: no words, no names of people.

| first column | then |
|---|---|
| `HZ` | from, to, the message, how many came, how many were missed, their mean age when heard in ms, the longest gap between two in ms (`-`: too few came) |
| `DROPS` | when, the message, the reader (program, process, number), how many it has missed since it began |
| `LOOKED` | when, the exit code of that look (0: well) |
| `NO ANSWER` | from, to, the message, why: it never listened. Not the same as "nothing came" |

Of the memory it has `memory/people/`, `memory/week` and `memory/today`. A recall, `memory/recall/done`, wasn't counted in this run. The gap says how seldom a message comes, not that anything was late.
