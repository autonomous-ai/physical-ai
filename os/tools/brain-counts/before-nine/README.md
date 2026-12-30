# What preceded a line?

```sh
python3 -IB before_nine.py BUS --lines ID1 ID2
```

Use one unbroken recording with the target lines and the preceding context.
Use only line IDs already attributed by the reviewer. The earlier build never
attached an ID to its second question, so this tool cannot establish that
the second question accepted a given line.

The interval is from the last recorded lamp utterance's end in
`world/state.happened` to the start of the requested `hearing/line`, both in
lamp microseconds. An overlapping utterance is outside that interval. An unknown
onset, missing prior statement, cut or withheld line stays explicit.

* `own` means the previous utterance had no answer link. `reply` means it did.
  The question mark check follows `for_me.rs::waits`. Neither tells us the
  meaning of a greeting or offer. Classify that privately at the recorder.
* Intervening lines are distinct heard line IDs with words, excluding the
  target, echoes and sounds attributed to nobody. Unsettled lines and unknown
  addressees are counted separately. Two different voice tags are evidence of
  a possible speaker change. A missing tag says nothing about identity.
* A record gap can hide intervening speech. A zero means none recorded.
  This is a chronology, not a reconstruction of the model input.
* Output contains the requested IDs, times, categories and numbers only.
  `python3 -IB test_before_nine.py` runs the checks.
