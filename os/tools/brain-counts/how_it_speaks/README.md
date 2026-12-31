# How it speaks: three lists for a real lamp

The kinds of `pai-speak`'s row that nothing on a real lamp shows yet (#13122, 29 December): another language, a feeling in the voice, with a dance. Ten cases each, invented, for the
player of the night's lists. What each case has to hold, set before the first play:

| | bar for each case | by what |
|---|---|---|
| its first sound | within 1 s of the ask (`act/progress`, `took_ms` of its first part) | the record |
| said to its end | nobody broke it off, and no hole of 5 ms and more with nobody speaking, as in the row (until 30 December this page said 0.1 s) | `../voice_among_people/by_kind.py`, case by case `tongue_time.py` |
| **another language** | someone who speaks the language hears a correct answer to the question | `tongue_listen.py` over the speaker clips from `own_sound.py`. The automatic reader checks words separately. |
| **a feeling in the voice** | whoever hears it alone names the one in `want` out of four: glad, gentle, amused, calm | two listeners, without the words of the question: `feeling_listen.py`, over the same sound |
| **with a dance** | the dance and the words were both there at once, and neither ended the other | `act/progress` of both, `dance_and_words.py`: at least a second of its sound while the dance goes on, and both to their own end. A dance is one called dance or wiggle, or `music_…`, which the library calls dances too |

**A feeling is measured since 31 December, not listened to** (the PM on #13270: no people are asked). Two ways, each blind to the other, and only what both say counts: `felt_or_plain.py`, which tells up from down against the same words
said plainly, and a reader of emotions. The ten had been played by then, and none of them measured. So a yes says that the voice goes the way it should, and no longer that somebody would name the feeling. `feeling_listen.py` stays for two who wish to listen.

A kind is right in as many of ten as hold all three rows. `dance10` is for the day: nobody wants a dancing lamp at night. Before each question but the first it waits 45 s: `dance_long` takes 35, and the next question would end it: a `?` and no number. About eleven minutes in all.

**The sound was changed on 30 December, before anything had been judged by it.** It was to be the lamp's own microphone. But from microphone 2 its own voice is cleaned away, and microphone 1 is on in no
product. What its speaker is given is on the bus whenever it speaks, whole and with nobody of the room in it. So these two kinds say how it speaks, and not how that comes across a loud room.

## Listen to tongue10 on the recording Mac

Use a private terminal and headphones. Keep the clips and marks with the recording.
Cut the answers once into a new folder. If you already cut them for the automatic reader, use that same folder.

```sh
python3 -B -I own_sound.py RUN FOLDER tongue
```

Give each listener the terminal for their language only. Run each line separately when its listener is ready.
Skip a language if nobody speaks it. German uses `de` and Vietnamese uses `vi`.

```sh
python3 -B -I tongue_listen.py listen FOLDER de
python3 -B -I tongue_listen.py listen FOLDER vi
```

Type `yes` to begin. Hear the answer first, then read the question. Judge what the answer means.
A different wording can be right. A sentence can contain all the expected words and mean the opposite.
Press `r` for right, `w` for wrong, `?` if you can't tell, or Enter to replay.
After the last clip the program saves just the case numbers and marks in `de.json` or `vi.json`.
A completed set of marks stays fixed. If playback fails before the end, restart that language.

```sh
python3 -B -I tongue_listen.py score FOLDER
python3 -B -I tongue_time.py RUN
```

The first command reports language alone, always out of ten. Missing clips, absent listeners and uncertain answers stay open.
For the full case, match the same ID in both reports. Only a listener's `right` with a timing `yes` passes.
Keep the kind open until all ten have been judged. Share only IDs, marks and counts.

`tongue10vi.json` is ten more, all in Vietnamese, for when nobody speaks German: its cases have ids of their own, `tonguevi-01` to `-10`, and a folder of their own. Cut it with
`own_sound.py RUN FOLDER tonguevi`, put `--list tongue10vi` behind both `tongue_listen.py` lines, and `--list tonguevi` behind `tongue_time.py`. The row then says "Vietnamese, ten", and German stays open. `tongue_read.py` has no key for it.
The separate `tongue_read.py --clips` check can tell which words the reader found. It cannot settle a listener's mark.

## Plain lines, questions, a laugh: `one_voice.py`

What the usual voice (ElevenLabs) does with three kinds, on a real lamp. The bars stand at the head of `../voice_words/one_voice.py`, set before anything had played.

| kind | how it's played | who judges |
|---|---|---|
| ten plain lines, ten questions | `lamp_run.py … --block kinds --bus-recording`, some 4 minutes, said as written; record `act/progress`, `speaker/played`, `speaker/play` | `one_voice.py read`; an ear for each word read otherwise, and for "did it ask?" |
| ten times it should laugh | `laugh10.json`, as `feeling10`, some 8 minutes, aloud; record `speaker/play` too | `own_sound.py RUN FOLDER laugh`, then `one_voice.py ear FOLDER laugh` and `laughs FOLDER` |

- **Long stories and a whisper: `../voice_words/long_voice.py`,** whose bars stand at its head as well. Ten stories, `lamp_run.py … --block stories --minutes 15 --bus-recording`, some 10 minutes, recorded as the
  plain lines are. And `low14.json`, as `laugh10`, some 11 minutes, aloud: ten asks for a whisper and four that aren't, among each other.
- The questions have the words of a plain line, "The meeting is tomorrow?", so that only the voice makes one of it. Whoever hears them isn't shown what was to be said.
- That the voice is ElevenLabs is read from `pai-speak`'s journal, not from the setting: one line for each sentence, with who made it.
- Clips and records stay on the recording Mac and go when they're heard.

## "That's enough, thanks": `enough10.json`

Twelve stories, two to spare, each ended in other everyday words, without "stop" and without a hand. Some 15 minutes, aloud, `act/progress` and `speaker/played`. `enough.py FOLDER` counts; its bar stands at its head.

- "Shh, be quiet now." comes last: should the lamp shut its ears by it, the list is over by then, and `did` names it. Open them again before the next list.
- *What it can't say:* whether a story that ended was ended by the words or by any line said to the lamp. It's what the person wants that counts here, and not why.
