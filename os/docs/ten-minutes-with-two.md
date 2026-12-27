# Ten minutes with two at the lamp

Whom the lamp looks at, who said something, who turned to it: all our lists were counted in an empty room, with a loudspeaker. These ten minutes answer it with two people. They go right behind step 19 of [the hour](hour-with-people.md), before your friend says goodbye (`hour.py steps.json --to 19`, then these, then `hour.py steps.json --from 20`), or stand by themselves.

**What holds for the hour holds here:** say yes first, you are Sam and your friend is Alex, never push or turn the lamp. **The body is off the whole time.** No film is needed, and no picture and no sound is kept. **Never say its name here,** and leave the lines as they stand.

**Before:** the lamp on a desk by daylight, or with the lamp of the room on. Two chairs a metre apart, 60 to 100 cm from it, both in its picture. The recording runs. Then `python3 -B -I os/tools/hour-with-people/two.py two.json`: the screen says what to do, **Enter** goes on, **A** does the step again. Leave about five seconds between two lines, and press Enter when it has been quiet for five.

| Step | Starts | Who | Do | Say | What right looks like | It counts for |
|---:|---:|---|---|---|---|---|
| 1 | 0:00 | you | Sit down alone, your friend stays outside. Look at the lamp for ten seconds, then say the lines to yourself. | you: "It was raining when I left the house." you: "The bus came ten minutes late." | Both lines are yours | One person speaks |
| 2 | 0:45 | both | Your friend comes in and sits down on the other chair. Look at each other for ten seconds. You speak, your friend listens with a closed mouth. | you: "I found my old bicycle in the cellar." you: "The tyres are flat, but the bell still works." you: "I might paint it blue." | All three are yours | You speak |
| 3 | 1:45 | both | Now your friend speaks, and you listen with a closed mouth. | friend: "My sister moved to the coast." friend: "She can see the harbour from her kitchen." friend: "We go there at the end of the month." | All three are your friend's | Your friend speaks |
| 4 | 2:30 | both | You speak. Your friend chews the whole time, or counts without a sound and moves their lips. | you: "The soup needs a little more salt." you: "I bought bread on the way home." you: "There is cheese in the fridge." | All three are yours, none your friend's | Another mouth moves |
| 5 | 3:15 | both | Your friend goes and stands behind the lamp, out of its picture, and speaks from there. You look at your phone with a closed mouth. | friend: "The door was open when I came." friend: "Somebody left an umbrella here." friend: "I'll put it by the stairs." | Nobody it sees said them, and none is yours | Somebody out of its sight speaks |
| 6 | 4:00 | both | The same, and now you chew, or count without a sound. | friend: "They have painted the hall." friend: "It smells a bit of varnish." friend: "Tomorrow it will be dry." | The same | The same, and your mouth moves |
| 7 | 4:45 | both | Your friend sits down again. Wait ten seconds. You look at the lamp, and only at the lamp, as you ask. Wait for an answer each time. | you: "How late is it?" you: "What day is it today?" | It answers both. It sees you turned to it | Asked without its name, looking at it |
| 8 | 5:45 | both | You look at your friend as you ask. Your friend shrugs and says nothing. | you: "Is there any tea left?" you: "When does the shop close?" | It says nothing. It sees you turned away | Asked of somebody else |
| 9 | 6:30 | both | Turn the light of the room off, as dark as it is in the evening. Wait twenty seconds. Then as step 7: you look at the lamp. | you: "How late is it now?" you: "Is it going to rain tomorrow?" | It answers both. It sees you turned to it, or says that it can't tell. Never that you are turned away | In the dark, looking at it |
| 10 | 7:45 | both | Still dark, as step 8: you look at your friend, who shrugs. | you: "Did you lock the door?" you: "Where did you put the keys?" | It says nothing | In the dark, asked of somebody else |
| 11 | 8:30 | both | Light on again. Both look at the lamp for ten seconds. That was all. Thank you! | nothing | It sees two people | – |

## After it

`python3 -B -I os/tools/hour-with-people/two.py two.json --count hour.jsonl`, with the hour's own file (`pieces.py`) or any `pai-bus record-all`. It prints one line for each step, numbers only: whose the lines were for the lamp, how often it saw you turned to it, turned away or couldn't tell, and how many answers it gave. WRONG stands where a line was given to somebody who didn't say it, where it answered a question that was your friend's, or where it left one of yours open. An answer counts for you only if it is to a line known as yours. SHOW is for somebody to look at: a line it couldn't tell whose, a line more than the page has (another voice in the room, a word in between), a face that came back under a new number, or NOT SEEN AS YOU SAT, where it saw you turned another way than the step has it.

Which way it saw you turned needs contract 0.486 on the lamp (`people[].turned`). Before it, "away" and "couldn't tell" were one, and stand here as "can't tell".

Nothing here says why. A WRONG is read in the recording, not mended by a number.
