# radio-count

While the lamp answers beside a radio, all that is said in the room is judged: whom was it said to? This counts how
often the judge's real model takes the radio for somebody who speaks to the lamp, and how often it misses a person.

`cases.json` has 40 invented lines as a radio says them (news, weather, advertisements, a host, sport, a play, songs), 10
of a person who wants the lamp to stop, in other words than "stop" alone, which the mind takes without asking, and 10 of
a person who asks something. Each is told in four rooms: after another question, with other words of the radio before it.
Nothing a person said is in it.

    python3 -I os/tools/radio-count/count.py --base URL --key-file FILE --model NAME

It sends 240 short asks, two at a time (`--rooms 1`: 60). `asks.jsonl` holds what `pai-mind` tells its judge of each
line; after a change of its words, make it again:

    cd os
    RADIO_ASKS=/some/new/file.jsonl cargo test -p pai-mind --lib the_asks_of_the_radio_count -- --ignored

**What it leaves out:** the lines are written, not heard, and no voice print says whose they are, as none is told for a
line said over an answer.

## `about-a-lamp.jsonl`

Two people talk about a lamp that isn't this one: 28 lines in four talks, in the order they are said, two voices in turn.
None is for the lamp. `lamp_would_say` is an invented answer, for the case that it has joined in. The lines with `to: lamp`
are the price: said to this lamp without its name. All of it is invented; the first ten lines are the PM's.
