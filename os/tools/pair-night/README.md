# One night of the new ear, acting, with today's beside it

For one test lamp, by hand. Not part of any build.

The pair tells the lamp's name, and the lamp acts by it. Today's ear goes on beside it: it tells the name alone while the pair rests (heat) or is gone, and where the pair heard nothing it tells what it heard as half sure, which makes a call only together with words that call. "Stop" stays with `pai-stop`. The journal says whose each one is: `by=pair`, `by=ear told=yes`, `by=ear told=no`.

1. The lamp's build must hold this branch's change in `pai-hear`; without it the pair acts all the same, but a long greeting's piece is not read. Build this branch's `pai-name` for the lamp and lay it beside these files. `BUILD` holds the commit it was made over: it must be the build on the lamp.
2. Fetch the folder you were given onto the lamp. If it comes as a zip, unpack it into a new, empty folder, with `unzip FILE.zip -d fetched` or `python3 -m zipfile -e FILE.zip fetched`. `FOLDER` is then the folder **inside**, the one `SHA256SUMS` lies in: `fetched/NAME`.
3. **There:** `sudo ./there.sh FOLDER NUMBER`. It checks everything first, by the one number; then it lays, starts and looks whether the lamp hears. A "Hey Lamp" said meanwhile shortens the wait, else up to 100 seconds.
4. **Back:** `sudo ./back.sh`. It ends in "BACK. The lamp hears its name as before." The build's own `pai-name` is never touched: `there.sh` writes down its sum and its unit's, whatever build that is, and `back.sh` compares them (line 3).

5. **What the night gave:** `journalctl -u pai-name -u pai-hear -u pai-mind -o short-unix --since "…" --until "…" | grep -E " pai-name|pai-hear: line |pai-call: line " > night.txt`, then `python3 count.py night.txt`. It prints numbers alone, no word and no time of day; `night.txt` stays with you. A minute without its line is told as not known, never as quiet. Its first number must be the hours you asked for. `python3 count.py --test` tries it on a made night with holes. It also says how long after each yes that line was over: a call heard at once and answered half a minute later is a line that didn't end. Then `python3 rests.py night.txt`: how long the new ear was deaf, why, and how often soon after a call. `--each` tells each time by itself: that stays with you, as `night.txt` does.
6. **One night is short, or began late? The hours are added up:** `python3 nights.py night.txt night2.txt`, with `--played played.txt` if any list was played meanwhile (a line for each, `FROM TO` as `date +%s` prints it). A quiet hour is one in which the new ear surely heard and nothing was played. How often it woke for nothing is told **only from eight quiet hours on**, and `nights.py` says nothing of it before. Another build in the second night is fine, another `NUMBER` isn't.

- **Never lay the pieces one by one.** With the unit file but without its program the restart reports no fault, and the lamp is deaf to its name. `back.sh` mends that too.
- **Back before any new build comes onto the lamp,** else this program would go on running instead of the build's: what `there.sh` lays outlives an update.
- **It outlives a reboot too:** after one the pair is up again by itself, until `back.sh`.
- **The heat it minds itself:** from 80 °C on, by the board's warmest sensor, it rests, and hears again under 75 °C; also when nobody says how warm the board is. Nobody need watch it.
- **Back at once** if the lamp stays at 80 °C or more for five minutes although the journal says "the pair rests", or if today's ear misses a call it should have answered.
- **After the night** delete the zip and the fetched folder as well, and wherever else it lay on the way.
