# Half an hour with a person at the lamp

Ten things can only be shown by people in front of a real lamp. This page takes thirty minutes. You don't need to know the lamp, and nobody has to help you.

**Three people.** **You** sit at the lamp. **Your friend** is somebody the lamp has never seen. **The operator** sits at the computer, starts and ends everything, and is the only one who touches a plug.

**Say yes first.** Sound and pictures of the two of you are recorded, only on the lamp and on the operator's computer. If one of you doesn't want that, stop here.

## The rules that keep you and the lamp whole

- **Never push, turn or hold the lamp, and never bend its arm.** Touch only the top of its head, with a flat hand, as you'd touch a cat.
- **From step 14 on the arm moves. Nobody has a hand, a face, a cup or a cable within a metre of it,** also when it looks still.
- **If it sags or falls, let it.** Never catch it. Move back.
- **"Stop" ends it at any time:** say it, and the operator ends the trial.

## Before you come (the operator, 10 minutes)

1. The lamp stands on a desk by daylight, a metre free around it, folded. Its slide is open. A second camera sees the whole lamp and the chair.
2. The body is off. It goes on only at step 14, by the page of the slow arm trial (`arm-trial.md`, a draft of its own), and only if that page is approved. If not, stop after step 13: those twenty minutes count by themselves.
3. Start the recording. **Command: open, asked of Pipeline.**
4. Beside it, start the steps: `python3 -B -I os/tools/half-hour/half-hour.py steps.json`. It shows one step at a time. **Press Enter as the step begins.** That is all anybody has to write down.

## The steps

If the lamp gets something wrong, don't repeat it and don't help it. Go on. A wrong answer is worth as much to us as a right one.

| Step | Starts | Who | Do | Say | It counts for |
|---:|---:|---|---|---|---|
| 1 | 0:00 | all | Leave the room and shut the door. | nothing | Nobody there |
| 2 | 1:30 | you | Walk in, sit down, look at the lamp for ten seconds, then look at your phone. | nothing | Walking in |
| 3 | 2:30 | you | Look up at the lamp for five seconds, then back at your phone for fifteen. Three times. | nothing | Turning to it |
| 4 | 3:45 | you | Leave the room for a minute and a half. Come back, sit down, look at the lamp. | nothing | Coming back |
| 5 | 6:00 | you | Sit. Then stand at the door. Then sit with your back to it. | each time: "Hey Lamp, what day is it today?" | You call it |
| 6 | 7:30 | you | Look at the lamp. | "Hey Lamp, my name is Sam. Please remember my face." If it asks something: "Yes." | It knows you |
| 7 | 8:45 | you | Leave the room for half a minute, come back, sit down. | "Hey Lamp, do you know who I am?" | It knows you |
| 8 | 10:00 | friend | Come in, sit down beside the other. Both look at each other. | Talk for one minute about dinner. Don't say its name. | Among yourselves |
| 9 | 11:15 | friend | Look at the lamp. | "Hey Lamp, do you know who I am?" | A stranger |
| 10 | 12:00 | you | Look at the lamp. | "Hey Lamp, and who am I?" | Two people |
| 11 | 12:45 | you | Friend moves back. Tap its head once, wait five seconds; three times. Then stroke it for three seconds, wait five; three times. Then lay both hands on it for one second; twice. | nothing | You touch it |
| 12 | 14:30 | you | Hands in your lap. Then lay one hand on its head for two seconds as you ask. Twice each. | "Hey Lamp, can you feel my hand?" | You touch it |
| 13 | 16:15 | you | As it tells the story, touch its head once. Three times. | "Hey Lamp, tell me a long story." | A hand stops it |
| 14 | 19:00 | operator | **Everybody back, a metre away.** Put the body on and wait until the lamp stands still. | nothing | – |
| 15 | 21:00 | you | From the left, from the right and from the middle, two metres away. Look at it. | each time: "Hey Lamp, look at me." | You call it, and it turns to you |
| 16 | 23:00 | you | Stay two metres away. Say "stop" in the middle of the dance. Twice. | "Hey Lamp, dance for me." … "Stop!" | A move stops |
| 17 | 25:00 | operator | A hand in its way. **Open: how, or whether at all, is asked of Arena. No person's hand goes near the arm.** | nothing | A hand in its way |
| 18 | 28:00 | operator | Put the body off by the arm trial's page: folded first, then off. | nothing | – |
| 19 | 29:00 | you | Sit down. | "Hey Lamp, forget me." If it asks something: "Yes." | It forgets you |

**Two things for the voice and the name:** use the name Sam, not your own, so that nothing of yours stays on the lamp. And if the lamp already knows you, change places with your friend.

## After it (the operator, 2 minutes)

1. End the recording, copy it to the computer.
2. `python3 -B -I os/tools/half-hour/half-hour.py steps.json --count recording.jsonl` prints one line for each row. It prints numbers only, never a word that was said.
3. Put those lines on the issue where the lamp is talked about. The recording stays where it is.

What didn't fit into the half hour, by what it's worth: a name over the lamp's own voice, a yes that is said while the face turns away, the same steps in the evening with little light, a child's voice.
