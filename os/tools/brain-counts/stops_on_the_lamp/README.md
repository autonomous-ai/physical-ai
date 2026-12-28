# "Stop" over the lamp's own voice, on a real lamp

`make_list.py` writes `sixty.json`, in the form of the player's plans: 30 real stops (five ways, three voices, loud and 12 dB softer),
30 lines with words like it that aren't for the lamp, and 15 times a minute of its own talk. 45 to 55 minutes. `stops.py FOLDER` reads what was
played: how many real ones ended the talk, how many false ones an hour, and at which link a missed one was lost.
`stops.py --own FOLDER…` counts the false ones in any other list. Bars: 27 of 30, and 1 an hour.

Record `hearing/word` and `stop/settled` too: without them the script can't say how the sound was read. Each has words in it and stays with the recording.
