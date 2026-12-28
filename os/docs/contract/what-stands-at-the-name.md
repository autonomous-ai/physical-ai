# (number open)

Writer: `pai-hear`. Reader: `pai-mind`.

**A line says what was written down at the moment its name was heard** (the PM on #13038, 28 Dec 2026, 8145035937). *A draft: it is built only if its count holds (8144796524).*

- **The fault.** The judge hears "640 ms after the start of this line you heard something much like your name: 96 of 100", and no word of the line has a time. So it can't know whether that was "Land" in "Land, play some music" or "lid" in "Somebody left the lid open". Among people on 28 December the sound was sure 36 times and somebody had called in 14 or a few more; five answers went to people who hadn't.
- **`name_at` on `hearing/line`** (new, left out when not known): `{word, over_room_db, talk_db}`, of the surest hearing of the name in the line.
  - `word`: which of the line's `words` lies at that moment, counted from 0. **Left out where none is written there,** also when the name came before the first word. A name can be left out by the reader as well as misread.
  - `over_room_db`: how loud it was in just that moment, over the room's own quiet. `talk_db`: the loudest of the four seconds before it, the same way; left out where there was no sound of a voice.
- **Only of a reading that has a time for each word,** so of the better reader's. Without times `name_at` isn't there, and then nobody knows. It goes with each such reading anew, as the words change.
- **How the judge is told:** in words and never as milliseconds. "It was the first thing said, and nothing is written down for it." · "It was in the middle of what they said, where "lid" is written down." And how loud beside it. It weighs that itself: there is no bar and no list of words that a name is misread as.
- **What it is asked of:** a line whose name was surely heard and stands in no word. Where the name is written, nothing changes; where no word was read, the sound calls as before.

**If it can't tell** (the second step, by itself and later): it looks up, says nothing, and the next line is judged with "you looked up at something like your name just now". A lost call costs one more sentence, a wrong one a glance.

**What gets worse.** Such a line waits for the better reading before it is judged. "Lamp?" read as "Plan?" and said alone stays open to a mistake: it is the first thing said, and a word stands there.

An older `pai-mind` leaves the field out. An older `pai-hear` never says it, and the judge is told what it is today.
