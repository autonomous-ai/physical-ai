# Night counts

Small counters for one night's test lamp (25 December). They read; they publish nothing and keep no sound.

- `parts.py JOURNAL.gz EVENTS.jsonl OFFSET FROM_UNIX [-v]`: the parts of the wait from the person's last word to the speaker.
- `lift.py FOLDER EVENTS.jsonl OFFSET FROM_UNIX`: from the person's first sound to the ring's "listening".
- `listen.sh`, on the lamp: `name/heard`, `stop/heard` and `controls/touch` with their arrival, and the bus's drops for each reader.
- `probe.py ROUTER RELAY END_UNIX` and `ask.py RELAY END_UNIX`: whether router, internet and relay answer, from where they run.
