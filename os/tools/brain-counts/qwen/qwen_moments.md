# Two D4 checks on one real lamp

Use one build per run. The target is a fresh, true, whole thought within two
seconds. Keep the two kinds separate. Each needs at least ten actual occasions
before it can count. A schedule, an automatic presence signal or a synthetic
test cannot stand in for a witnessed event.

## For Pipeline and the readers

Use the two quiet desk hours already planned for each build. Do not stage
events in those hours. Start with the readers' independent list, before anyone
looks at latency or the model's answer. Keep every eligible occasion in order.
If either kind is short of ten, report the shortfall. The following lists
are for a separate slot only if Pipeline arranges one. People take part by
agreement. Keep the slide and the person's choices as they are.

| Turn | Somebody comes in | Right after a talk |
|---|---|---|
| 1 | Enter an empty room from the left and sit. | Ask the time, hear the reply and finish. |
| 2 | Enter from the right and remain standing. | Ask for a short definition and finish. |
| 3 | Join a person already sitting at the desk. | Ask a two-part question with a follow-up and finish. |
| 4 | Come in with a book and put it down. | Ask about a visible object, then end the exchange. |
| 5 | Come in and pause at the doorway. | Correct a detail in the previous question, then finish. |
| 6 | Walk into view behind the seated person. | Ask for a brief explanation, thank the lamp and finish. |
| 7 | Enter quietly and remain at the edge of the desk. | Ask a question and let the exchange close normally. |
| 8 | Enter while another person is talking to someone else. | End the exchange explicitly. |
| 9 | Return after a witnessed departure. | Finish while somebody else remains in the room. |
| 10 | Enter and go straight to the unoccupied chair. | Finish a longer exchange and remain quietly at the desk. |

Each entrance needs a genuine departure or empty starting position. A head
turn, reacquired face or new visit number alone is insufficient. For a talk
mark its actual close, not a pause or the end of a sentence in an open talk.
Use one agreed lamp clock. Leave room for a distinct first step between
staged events. Never repeat a miss for a better score.

## Private marks

Make a separate projection of the readers' sheet for these two kinds only.
Use UTF-8 CSV with columns `event_id,at_ms,kind,truth`. The event ID is an
opaque unique key. Use Unix milliseconds and `arrival` or `after-talk`.
Seal the times first. The candidate is the first round-one Qwen thought
asked at or after the event, even if it failed. The two readers judge that
candidate against what happened without seeing its duration. Use `yes` only
when both can verify the new thought fits the event and is true, `no` for
a wrong or unrelated thought and `?` for disagreement or missing evidence.
A picture taken before the arrival cannot establish that somebody entered.
An absent candidate stays in the sheet. Never put the sheet, people, words,
pictures or identifiers into a branch or a comment.

After talk, require the adjacent recorded open to closed transition too.
A missing transition stays in the denominator as unconfirmed. The reader
reports a conflict if two events would share a single first ask. Keep those
occasions in the source list and report the ambiguity rather than counting
one thought twice or dropping an event. Use an end long enough to capture
the next ask and its answer. A request at the end boundary belongs to the
following window.

## Run offline

```sh
python3 -B qwen_moments.py --test
python3 -B qwen_moments.py RECORD 2026-12-31 08:30 09:30 --history-from 08:20 --sheet MARKS.csv
```

Use ICT. Set history to ten minutes before the window or the build start,
whichever comes later. With less history, an otherwise eligible thought
cannot earn verified freshness. Include earlier eligible thoughts from
the same build even if late. A missing end or an unreadable whole thought
leaves freshness unknown through exactly ten minutes from its ask. A known
cut does not. An otherwise qualifying candidate with unknown history stays
in the denominator and earns no verified credit. A readable repeat remains
a repeat. The script cannot detect a missing ask that left no record at all,
so confirm continuous capture independently. Freshness uses D4's thought words and 60%
overlap rule. Keep a whole answer at exactly 2,000 ms. Publish the count
within 2 s of asking and the stricter count within 2 s of the witnessed
event beside it. Never infer truth, a missed call or an arrival from speed.

Without a sheet the output is the first observed closed state after each
open talk and its timing and freshness breakdown. This can set an upper
bound only. Send just the aggregate by build, window and kind to #13196.
