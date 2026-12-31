# The living lamp's score

Every build of the living lamp (#12872) is scored the same way: with the sound off, can someone who was not told name the feeling? The target is 8 of 10 at medium and big.

1. `score.py plan DIR` draws the clips in a random order: 13 feelings at three strengths, and three clips with nothing asked. What each clip shows is in `DIR/key.json`, which the judge never gets.
2. `score.py film DIR --film "CAMERA {out}" --ask "ASK {feeling} {strength}"` films each clip and asks the lamp for its feeling a moment into it. The camera and the ask are commands, so the virtual lamp is scored the same way as a real one. `--settle "COMMAND"` puts the lamp back to feeling nothing before each clip, so none begins with the feeling before it. A clip whose camera or ask failed is not kept: the next run films it again.
3. `score.py held DIR --bus RECORDING --offset-ms N` throws out each clip in which the lamp did not feel what was asked, or felt something else after it, or stopped feeling it, and `film` takes those again. The lamp goes on thinking while it is filmed. It needs `expression/state` recorded meanwhile (`pai-bus record`), and N is the lamp's clock less this computer's.
4. `score.py sheet DIR` puts 12 pictures of each clip on one strip, in time order, and all strips on `DIR/all.jpg`. **Look at it, and write the names of the clips with nobody in them into `DIR/cleared.txt`.** Only those are sent to the judge.
5. `score.py judge DIR --model M --url U` asks a model three times for each clip, with the feelings in another order each time. It may answer "can't tell". The key comes from the environment.
6. `score.py table DIR --build SHA --model M` prints the build's table for the issue.

A clip is right when two of its three tries name what was asked. Luck alone gives about 1 in 13. If the judge names feelings in the clips where nothing was asked, it is guessing, and the build's score means little.

`DIR` stays on the bench computer. `film` and `judge` go on where they stopped when run again.

**The idle half hour:** `python3 os/tools/living-score/idle.py RECORDING.jsonl` counts, from a bus recording, what the body did with nobody asking it anything: how much of the time it moved, how often it turned back, how many moves and poses came again, and the longest stretch of breath alone. It passes or fails nothing.

**Not here yet:** whether the light moves first, whether movement and light agree, and the motors' warmth.

Tests: `python3 -B os/tools/living-score/score-test.py` and `python3 -B os/tools/living-score/idle-test.py`.
