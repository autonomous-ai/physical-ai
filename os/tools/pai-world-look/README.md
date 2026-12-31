# pai.world on a real robot: a look of two minutes, reading only

**What it asks:** does `pai.world` tell the same as the robot itself, which fields does it call "unknown", and do they flicker?

    bash os/tools/pai-world-look/begin.sh LAMP        # its name or address; 100 seconds of looking, some 110 in all; Ctrl-C ends it

**Where:** on a computer in the robot's own network, from a checkout of this branch. *Nothing is copied to the robot,* so there is nothing to take away. Python 3.10 or newer, no download. The robot's bridge must be on already. If it is off, the look ends with `FAILED: NotConnected`: please leave it off, and say so.

- **It reads** `world/state`, `setup/language`, `setup/zone`, `setup/voice`, `apps/installed`, `apps/tools`, `apps/context`.
- **It prints** seven points: names of fields, kinds ("yes/no", "number", "a word (not shown)"), times, and how often something came or turned. *No value, no word, no name, no place, and not how many people there are.* A failure prints its kind alone.
- **It writes** nothing on the robot: no setting, no act, no sound, no light. On the computer a temporary folder, gone at its end. *The lamp's own journal gets two lines, that somebody connected and left.*

**What to expect, with contract 0.607 on the robot:** point 2 "yes" · point 4 "wrong: none" · point 5 no wait over 3 s · point 6 `someone_talking` and `people_in_view` not "unknown" while the ears and the eyes are up. *Is one of them unknown much of the time, or does it turn often, that is a find.*

**Tried** in the virtual lamp with `pai-world` and `pai-bridge` of `fc89b46116`: all up, each moment the same as the robot's own; the same with `pai-hear` stopped; with `pai-world` stopped one silence, all "unknown", and back. No topic and no publisher left behind; the only files written meanwhile were `pai-memory`'s own day record. *There the ears and the eyes tell nothing, so those two fields are what a real robot is for.* **Not tried:** a real robot, a Mac.
