# "Stop" over the lamp's own voice, on a real lamp

`make_list.py` writes `sixty.json`, in the form of the player's plans: 30 real stops (five ways, three voices, loud and 12 dB softer),
30 lines with words like it that aren't for the lamp, and 15 times a minute of its own talk. 45 to 55 minutes. `stops.py FOLDER` reads what was
played: how many real ones ended the talk, how many false ones an hour, and at which link a missed one was lost.
`stops.py --own FOLDER…` counts the false ones in any other list. Bars: 27 of 30, and 1 an hour.

Record `hearing/word` and `stop/settled` too: without them the script can't say how the sound was read. Each has words in it and stays with the recording.

`make_wishes.py` writes `wishes.json`: eight times "stop the timer" into a story, with a timer set before it and all timers taken away after it, about nine
minutes. `wishes.py FOLDER` says for each whether the talk ended, whether the timer was taken away, and by which line the words reached the mind (contract
0.550). Eight are a first look and no row.

`make_soft.py` writes `soft.json`: twelve stops, eight of them soft, into short stories, some nine minutes. Played with the lamp's speaker as it stood and at half of
that, it says whether how loud the lamp talks is what loses the soft ones. `stops.py` reads it.

`day.py RECORD` reads a day among people, in which nobody played anything: how often a stop sound over its own words ended its talk, and whether a reader had
the word. Where none had it, it was nobody's (bar: 1 an hour of its talk). `day.py --try` is its own test.

`make_far.py` writes `far.json`: thirty stops, normal and 6 dB softer, into stories, some twenty minutes. Played on two builds that differ in the ear, `far.py BEFORE AFTER` sets each stop against itself and says
whether the ear stays.
