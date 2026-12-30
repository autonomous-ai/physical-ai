# Did every request get one end?

Use the evening and night bus folders from **one build at a time**. The example below
selects requests first seen from 20:00 up to midnight, ICT, and follows them into
the next hour. Shorten either window at a build change. Supply the preceding
record from that build too, so an old request sent again isn't counted as new.

```sh
python3 -IB evening_acts.py evening/ night/ --build "$BUILD" \
  --from 2026-12-30T20:00 --until 2026-12-31T00:00 --through 2026-12-31T01:00
```

For the run after the door changes, use the same command with that build's
record and times. Keep the first whole minute after the swap, end before the
next swap and report both intervals. Compare the share with exactly one end
by source and kind. Different hours can have different mixes of requests.

* Both ends of the time selection are minute boundaries. The start is included.
  The end and the limit on follow-up are excluded. The follow-up limit only
  bounds the evidence. It never decides that an act failed.
* The join uses the exact request ID. A light asked again under its ID counts
  once. The reader counts each new writer sequence once across overlapping
  captures. Flat files have no sequence numbers. Give it non-overlapping flat files.
* Each ID due an end should have exactly one. Repeated waits are fine. An
  immediate end needs no start. A stop before the act begins is still an end.
  Uncertain outcomes are separate from definite failures. A completed handover
  of work says nothing about whether the work itself succeeded.
* As in Bus's `every_ask.py`, count notes, feelings, a feeling's light,
  withdrawals, stops, intentions and searches separately. Progress with no
  matching request can belong to the program itself or a private service.
* Compare the topic spans with the chosen window. A missing topic, a gap,
  an incomplete recording or an ID with no observed end leaves coverage open.
  Check Bus's `every_topic.py` alongside this report before attributing a loss.
  Do not certify a build on an empty sample.
* The report prints all anomalies. Add `--all` for a row per eligible ID.
  Row numbers are local to the report. It never prints IDs, act names or words.

Run `python3 -IB test_evening_acts.py` for the offline tests.
