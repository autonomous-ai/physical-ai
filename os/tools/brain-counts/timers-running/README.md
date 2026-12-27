# Twenty requests about running timers and reminders

From `os`, check the reference actions offline.

```sh
cargo build --locked -p pai-schedule --example running_timers
python3 -B tools/brain-counts/timers-running/count.py target/debug/examples/running_timers > /tmp/running-check.jsonl
```

The example runs Schedule on a temporary socket and database. Each request starts fresh.
The owner sets items at 08:00 UTC on Wednesday 14 October 2026 and asks at 08:01.
The clock then stays fixed. Each reference runs in a separate database.

For the scheduled Bench run, add `--run` to the Python command and use a new output file.
This needs the relay key in the environment. The count sends one request at a time.
Each model call has a 512-token reply limit and a 20-second deadline. The count
stops on the first failed call, empty reply or truncated answer. It never retries.
It exercises the model with the Schedule catalog and current list in a short prompt.
It skips audio and the rest of the lamp's conversation.

Compare the final list with the reference, including other items, dates, repeats and existing ids.
New weekday ids can arrive in any order. A failed call, missing call or missing answer fails the case.
For rows 1–4, also compare the answer with `check_answer` by meaning. Subtract wrong answers
from the provisional score. Report the final count out of 20, any misses and the usage totals
from stderr. The target is 19. An offline run only checks the count itself.

## Ten reminders without a time or an occasion

`no-time.txt` is a separate input for Bench. The twenty requests above stay the same.
Use one line per fresh conversation with an empty store. Keep the clock, tool order
and lines identical across builds. Record the answer, any calls and the final store.
The lamp should ask when and leave the store empty. Count an invented clock time,
duration or occasion even if the lamp used a different function to set it.
