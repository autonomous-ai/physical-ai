# heard-split

What each speech-to-text model hears of a lamp's day under the speech split
([second-voice.md](../../docs/second-voice.md), "The speech split"), from the lamp's own recording
(`pai-bus record-all`). It prints numbers only, never a word that was said.

    python3 -I os/tools/heard-split/count.py RECORDING...

1. **Sound by model** (`voice/stt`): lines and minutes each was open for, and the second readings, with their wait. A
   line Nova took over counts for both; the sound it was given from before that isn't in its minutes. And two waits:
   from the end of such a line to its words, and from the stream's yes to a line's better words.
2. **Lines by what called them** (`hearing/line`, `call/verdict`): the name, a touch, or the stream's own "for me", which
   is a line said to the lamp without its name. The rest is the room.
3. **Lines in the world view** (`world/state`'s `happened`): of the lines with words, how many got there.

With the split off, `voice/stt` says nothing and Nova heard every line: part 1 is empty then.
`count-test.py` checks it.

## Recording a day

Only the five topics it counts, a file each:

```
pai-bus record DIR voice/stt hearing/line hearing/turn call/verdict world/state --max-mb 3000
nice -n 19 python3 -I count.py DIR/*.jsonl
```

A file stops growing at `--max-mb`, 64 if it isn't given. `world/state` was 160 to 190 KB a second on the test lamp
(Pipeline, 25 Dec), about 600 MB an hour: 3000 is some four hours, so give a longer day more, and see that the disk has it.
The recorder says so when it stops. The same goes for `pai-bus record-all`, whose one file holds every topic;
`count.py` reads that too. `hearing/line` has people's words in it, so count on the lamp and keep the files there.

## What a line's words waited for

`line-end.py` reads the voice's journal for the time between a line's end and its words, by where the words came from, and
counts the answers that a sound cut before a word was heard. `line-end-test.py` checks it.

```
journalctl -u pai-voice -o cat --since 13:33 --until 14:16 | python3 -I line-end.py
```

`finalize`: speech to text answered for all of the line's sound. `close_stream`: its answer stopped short of the sound, so the
stream was closed and the last words waited for.
