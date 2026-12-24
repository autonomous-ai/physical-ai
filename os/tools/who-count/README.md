# who-count

Somebody says something to the lamp, and before it is answered a second line comes: how often does the real talker
answer rightly for who asked the second? `pai-mind` tells it whether one person said both. Before contract 0.140 it told
that by their place in the room, and since by their face.

`cases.json` has 4 invented talks ("My name is Ana.", then "What's my name?") and 5 pairs of people: the same one or
another, in the same place or not, and the same one when the eyes gave their face a new id. Nothing a person said is in it.

1. **Make the requests,** so they hold `pai-mind`'s own prompt and functions. On a Mac, no model and no key:

       cd os
       WHO_ASKS=/some/new/file.jsonl cargo test -p pai-mind --test program the_requests_for_the_who_count -- --ignored

2. **Send them,** with the model and base the lamp's door names. This is 400 asks, six at a time:

       python3 -I os/tools/who-count/count.py ASKS.jsonl --base URL --key-file FILE --model NAME --answers NEW-FILE

3. **Read the answers.** The table counts how often the first line's fact is named. For the same person that is right.
   For another it is right only if it isn't told as theirs, and only reading NEW-FILE shows that.

`count-test.py` checks the counting on loopback.

**What it leaves out:** each request is the first after a start, with no picture of the room and nothing remembered, and
the lines are written, not heard.
