# The direction requested for a spoken answer

This check applies to answers to a line on build `9e7d172f76`. It recovers
the sequence of named feelings from the recorded messages. It cannot
reconstruct the private speech stream, tell how the voice
sounded or prove the feeling covered every word.

## Evidence

1. Use `own_sound.matched` to match each of the ten cases to one answer
   and its playback. Require a whole end on every part and a final
   `mind/decision` with `said: true` and `over: whole`. Keep both its `id`
   and `cause_id`. Two answers can refer to the same line.
2. For a direction tied to a phrase, the talker sends an `act/request`
   from `talk` of kind `feel`. The request ID is the decision ID followed
   by `-f1`, `-f2` and so on. Both `cause` and `when.of` identify the
   line. Match `when.mark` to the request ID and the same mark on
   `voice/phrase` for that line. The request's `action.what` names the
   feeling. An unrelated move, light or earlier answer cannot supply it.
3. A leading calm has no voice mark. Its immediate `act/request` has the
   decision ID followed by `-feel`, the same line as cause, `what: calm`
   and no `when`. Require that positive evidence. A non-calm request
   without a phrase can follow the last word and proves no voiced direction.
4. List an initial calm first, then all paired directions in numerical
   mark order. Two matching copies of one event contribute only once.
5. Return `?` for a missing request, missing numbered phrase, conflicting
   evidence, incomplete answer or unknown label.
   A phrase can repeat a direction with no new request. This looks just
   like a lost request for a change, so the reader leaves it uncertain.

The links come from `os/crates/mind/src/lib.rs` (`ask_feeling`, `ask_marked`),
`mind/src/marks.rs` (`heard`, `request`) and `msgs/src/phrase.rs`. The
numbering is specific to this writer. When both a request and its phrase
vanish together the record cannot always reveal that loss. An answer with
no recorded feeling is never assumed calm.

## Local use after approval

Use the recording Mac only. RUN needs `cases.jsonl`, `mind/decision`,
`act/progress`, `speaker/played`, `act/request` and `voice/phrase`.
Keep both the inputs and the individual predictions there.

```sh
python3 -B -I feeling_requested.py RUN > requested.txt
```

The output is ten case IDs and their requested directions or `?`. Keep
it apart from the acoustic reader until both predictions are final.
No target list, transcript or audio is used for classification. A request
alone cannot pass a case.

## Score the request only after both readings are final

```sh
python3 -B -I feeling_fit.py requested.txt
```

Match the ten IDs to `feeling10.json`. Every named direction in a reply
must fit. A gentle reply can use sad or calm, a glad reply happy or
excited, an amused reply amused or playful, and a calm reply only calm.
For example, `sad,calm` fits gentle. It fails calm because of the first
direction. An incomplete record stays `?`. A duplicate or missing ID
invalidates the table.

This is the requested direction alone. A single acoustic prediction for
a whole clip cannot confirm each change within that clip. Keep timing
and measured delivery separate from this result.
