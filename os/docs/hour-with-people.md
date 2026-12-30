# An hour with people at the lamp

Some thirty things can only be shown by people in front of a real lamp. This is the hour for them. One person does it from the first step to the last, a second one comes for the steps with two. You don't need to know the lamp, and nobody has to help you: a screen says what to do.

**The arm is on from step 1 (28 December).** Nobody comes nearer than a metre from as far as it reaches, and somebody stands at the plug the whole time. Press **S** at steps 4, 6, 22, 23 and 24: a hand touches the lamp there, and they come in one go at the end, with the arm folded and held.

**While it talks, it hears you badly. Let it finish, and then ask.** Where a step wants you to speak into its voice, the step says so.

**You have only a quarter of an hour?** Then do steps 1 to 10 and 25. They are the ones that matter most.

| Part | Minutes | People | Body |
|---|---|---|---|
| **What everybody does with it** (1 to 15) | 0 to 22 | you | on |
| **The two of you** (16 to 20) | 22 to 36 | you and a friend | on |
| **A call, the loudspeaker** (21, 25, 26) | 36 to 50 | you | on |
| **The arm** (27 to 32) | 50 to 61 | you and your friend again | on |
| **A hand on it, the slide, a night** (4, 6, 22 to 24) | 10 more, at the end | you | folded and held |

**Who is who.** **You** are there from beginning to end. **Your friend** is somebody the lamp has never seen; they come at step 16, can go after step 20, and come back for the arm.

**Say yes first.** The lamp writes down what it understood, what it felt and what it did, and one computer keeps that for the counting. It keeps no picture and no sound. For two more things we ask each of you, and a no is fine:

- **A film** of the lamp and the chairs. Without it, somebody writes down what the light and the arm did.
- **Your voice, in steps 13 and 14 alone.** Without it, only the words the lamp made of it are counted.

If you don't want the lamp's own notes kept either, stop here.

## The rules that keep you and the lamp whole

- **If the lamp loses its power by mistake, everybody a metre away, and nobody touches it until the body is held again.** When the power is back its arm may move by itself. Whoever puts the plug back does so with nobody near the lamp.
- **Never push, turn or hold the lamp, and never bend its arm.** Touch only the top of its head, with a flat hand, as you'd touch a cat.
- **The arm moves, from step 1 to step 32. Nobody has a hand, a face, a cup or a cable within a metre of it,** also when it looks still.
- **While the arm moves, somebody stands at the plug with a hand on it,** two metres away: up to step 26 whoever looks after the hour, from 27 on one of you, who speaks from there. In step 31 that is you, and your friend holds the sponge. **Alone, skip 30 and 31.**
- **A hand that stays on its head for three seconds puts it to sleep,** and then it hears nothing until it is touched again. So take it away, but for step 24.
- **If it sags or falls, let it.** Never catch it. Move back.
- **If anything looks wrong while the arm is on, pull the plug at once,** from where you stand, at least a metre away: the arm may fall as you pull it. The build is put on again afterwards; nobody waits because of it. Before step 1 try whether the plug is within reach from there.
- **If the arm stays up after the sponge, nobody goes near it.** Pull the plug from where you stand and wait until the arm lies still. Only then come closer.
- **If it gets something wrong, don't repeat it and don't help it.** Go on. A wrong answer is worth as much to us as a right one.
- **You are Sam today, your friend is Alex.** Use those names and not your own, so that nothing of yours stays on the lamp. If you leave early, do step 25 first. It takes a minute.

## Before they come (whoever looks after the hour)

1. The lamp stands on a desk by daylight, a metre free around it, its slide open, its body on after the slow trial of that day. Two chairs about a metre apart, both a metre from the lamp as far as its arm reaches. Its plug is within reach of somebody who stands two metres away. Other lamps in the room are switched off: one that answers along spoils the count.
2. A screen with a keyboard in reach of the chair, **behind the lamp and well above it,** its text at least 40 cm over the lamp's head: step 12 needs something to read there, and whoever reads just above the lamp looks at it, for its eyes.
3. If everybody said yes to a film: a camera sees the whole lamp, both chairs and a clock.
4. Ready on the desk: a loudspeaker, a phone for a call, a dry sponge tied to the end of a broomstick.
5. The lamp writes its messages down by itself all that day, in pieces of 45 minutes. Pipeline knows the hour, and nothing else plays on the lamp meanwhile.
6. The hour has a memory of its own (Pipeline): nothing of it is written over somebody the lamp knows, and "forget me" takes nothing away from anybody. Without it, skip 7, 19, 20 and 25.
7. Two things nobody at the lamp can do: whoever looks after the hour starts the six lines on the loudspeaker as step 26 comes, and after step 32 has the arm folded and held, **and says aloud: "The arm is switched off."** It lies folded when it rests, too, so nobody can see it. **Only after those words does anybody touch it,** and the skipped steps are played: `--from 4 --to 4`, `--from 6 --to 6`, `--from 22 --to 24`, each with the same file. The screen does neither.
8. Start the screen: `python3 -B -I os/tools/hour-with-people/hour.py steps.json`. It opens in the browser; make it full screen. **Enter** goes on, **A** does the step again, **S** skips it. Nothing is typed.
   - Stopped and started again with the same file, it goes on where it was. An hour that is over says so, and **N** begins a new one; the old one is kept beside it.
   - `--to 26` ends it before the arm, `--from 21` begins later.

**Heard once without people:** `play.py` says every line of the hour with two of the Mac's voices, at the times of the table, and presses the screen's keys itself: `python3 -B os/tools/hour-with-people/play.py --aloud`. It keeps a file of its own, `rehearsal-….json`. Walking and touching stay with whoever stands there; the screen says when.

## The steps

| Step | Starts | Who | Do | Say | What right looks like | It counts for |
|---:|---:|---|---|---|---|---|
| 1 | 0:00 | you | Go out now and shut the door. Come back after two whole minutes and sit down. Look at the lamp for ten seconds, then at your phone. | nothing | It greets you once, or lights up a little. Not twice | Somebody walks in |
| 2 | 2:45 | you | Look at the lamp. Wait for each answer. | "Hey Lamp, how long does an egg take?" "And a soft one?" "How far away is the moon?" | Three right answers, each begun within about three seconds, the second perhaps four | You ask, it answers |
| 3 | 3:30 | you | Say the second as soon as it has answered the first. Then be quiet for fifty seconds. | "Hey Lamp, set a timer for tea for twenty seconds." "Hey Lamp, set another timer for toast for forty seconds." | Tea once, when tea is due, then toast once. Each by its name, whole from the first word | Two timers |
| 4 | 4:50 | you | **Has somebody told you just now that the arm is switched off? If not, press S.** Lay a finger on its head for a moment and wait five seconds. Three times. Then rub its head to and fro for two seconds. Twice, and take your hand away each time. | nothing | "Hm?" to a tap, its light a little brighter. No sound while you rub it | You touch it |
| 5 | 5:50 | you | Let it tell for five seconds, then stop it, in your usual voice. Three times. | "Hey Lamp, tell me a long story." "Stop." | It is silent within two seconds, each time | "Stop" over its voice |
| 6 | 7:05 | you | **Has somebody told you just now that the arm is switched off? If not, press S.** Let it tell for five seconds, then lay your hand on its head for one second and take it away. Twice. | "Hey Lamp, tell me a long story." | It is silent at once, and doesn't say "hm?" | A hand stops it |
| 7 | 8:00 | you | Look at the lamp, also until it has answered. If it asks something, say "Yes, please remember my face." | "Hey Lamp, my name is Sam. Please remember my face." "Hey Lamp, remind me to call the bank when I'm back." | It says your name, and that it will know you. It says yes to the bank and asks for no time | It learns who you are |
| 8 | 8:40 | you | Leave the room and shut the door. Stay outside for two whole minutes. Come back, sit down and look at the lamp for half a minute. | nothing | It greets Sam once, by that name, and reminds you once of the bank | You come back, and it knows you |
| 9 | 11:25 | you | Look at the lamp. | "Hey Lamp, what did I want to know about eggs?" | It knows, and makes nothing up | It remembers |
| 10 | 11:45 | you | Look at the lamp. | "Hey Lamp, who am I?" | Sam | It knows who you are |
| 11 | 12:00 | you | Look at your phone for fifteen seconds, then up at the lamp for five. Three times. | nothing | A little light the first time you look up, perhaps a second time. No word | You turn to it |
| 12 | 13:15 | you | Read what stands here. When it says NOW, look at the lamp for three seconds, then read on. | nothing | Nothing while you read. At a NOW a little light or none: it doesn't show one at every glance | Reading behind it is no look at it |
| 13 | 14:30 | you | Say them as you would to a friend, about ten seconds apart. If it is still talking then, say "Stop." | "Hey Lamp, set a timer for five minutes for the tea." "No, make it twelve. It's the thick kind." "Hey Lamp, never mind the plants, cancel that one." "How far away is the moon?" "Hey Lamp, tell me yourself, at length, how a river gets from the mountains to the sea." "Hey Lamp, set a tea timer for three minutes." "Hey Lamp, cancel all my timers." | Each answered to what you said, not to something like it. To the third: that there is nothing about plants, and the tea still runs | It hears you right |
| 14 | 16:30 | you | Say all six from three metres away, no louder than before. Then sit down and say all six again in a low voice, as if somebody slept beside you. If it is still talking, say "Stop." | "Hey Lamp, set a timer for five minutes for the tea." "No, make it twelve. It's the thick kind." "Hey Lamp, never mind the plants, cancel that one." "How far away is the moon?" "Hey Lamp, tell me yourself, at length, how a river gets from the mountains to the sea." "Hey Lamp, cancel all my timers." | As in step 13 | From across the room, and in a low voice |
| 15 | 19:00 | you | Say the first line and leave for two whole minutes. The room stays empty. Come back, sit down, wait half a minute, then ask. | "Hey Lamp, remind me to water the plants when I'm back." "Hey Lamp, did anybody come by while I was out?" | The plants, once. Nobody came | "When I'm back", and who was here |
| 16 | 22:00 | both | You say the first line and leave for four and a half minutes. After a minute and a half your friend comes in, sits on your chair for one minute, says nothing, and leaves. Then the room stays empty until you come back. Wait half a minute, then ask. | you: "Hey Lamp, remind me about the parcel when I'm back." "Hey Lamp, did anybody come by while I was out?" | The friend isn't told of the parcel. You are, once. Somebody came, whom it doesn't know | "When I'm back", and who was here |
| 17 | 27:30 | both | Sit down side by side, facing the lamp. After the line look at each other and talk about dinner for a minute and a half. Never say its name. | you: "Hey Lamp, tell us in one minute that the oven is ready." | It tells you once, and otherwise keeps out of it | Two people talk |
| 18 | 29:30 | both | In turn. Say one sentence to each other after every answer. | you: "Hey Lamp, what's my name?" friend: "Hey Lamp, do you know mine?" you: "Hey Lamp, what day is it?" friend: "Hey Lamp, how late is it?" you: "Hey Lamp, what did I ask you first today?" friend: "Hey Lamp, what did I ask you first?" | Sam; that it doesn't know the other one; and at the end to each their own first question. It says nothing to what you tell each other. Five of six is good | Who speaks |
| 19 | 31:30 | both | Your friend says the first line and looks at the lamp until it has answered. You are out of its sight meanwhile, as it learns a face only alone. Then sit down again and go on in turn, line by line. | friend: "Hey Lamp, my name is Alex, please remember me." you: "I take my coffee black." friend: "And I'd rather have tea." friend: "Hey Lamp, what does Sam drink?" you: "I want to go to the sea." friend: "I like the mountains more." friend: "Hey Lamp, where does Sam want to go?" you: "I always had a cat." friend: "We had a dog at home." friend: "Hey Lamp, which pet did Sam have?" you: "Hey Lamp, who am I?" | The right thing for the right name, never the other one's. And you are Sam still | Who said what |
| 20 | 35:00 | both | Your friend looks at the lamp. If it asks something, say "Yes, please forget all of it." Then your friend can go. | friend: "Hey Lamp, who am I?" friend: "Hey Lamp, please forget me, my name and my face." friend: "Hey Lamp, who am I?" you: "Hey Lamp, who am I?" | First Alex. It asks once, says what it forgets, and then doesn't know them. It still knows Sam | It forgets one of you |
| 21 | 36:30 | you | Ring somebody up and talk for a minute and a half, with pauses in which you listen. Never say its name. | nothing | It is silent, in the pauses too | On a call |
| 22 | 38:15 | you | **Has somebody told you just now that the arm is switched off? If not, press S.** Shut the slide. Say the first line and tap its head once. Stay on your chair for four whole minutes and look at your phone. Open the slide, wait ten seconds, say the second line. | "Hey Lamp, can you hear me?" "Hey Lamp, how long have I been sitting here?" | Shut: a red light and nothing else. Opened: no hello. It says that it couldn't see for a while, never that you were away | The slide |
| 23 | 43:45 | you | **Has somebody told you just now that the arm is switched off? If not, press S.** Say the first line, and the second into its good night. Wait until its light is out. Touch its head for a moment and wait fifteen seconds. Touch it again and say the third. | "Hey Lamp, go to sleep." "Thanks." "What time is it?" | It answers your thanks and sleeps all the same. The first touch: a low light, no sound, and it sleeps on. The second: it answers | Good night, and a hand at three |
| 24 | 45:45 | you | **Has somebody told you just now that the arm is switched off? If not, press S.** Lay your hand on its head. As soon as it breathes out, take it away. Three times, ten seconds apart. Then leave the hand there until its light goes out. Then press the button on its base. | nothing | Three times it stays awake. Then it sleeps, and the button wakes it, with a "hm" | A hand puts it to sleep |
| 25 | 47:45 | you | Look at the lamp. If it asks something, say "Yes, please forget all of it." | "Hey Lamp, please forget me, my name and my face." "Hey Lamp, who am I?" | It asks once, says what it forgets, and then doesn't know you | It forgets you |
| 26 | 48:45 | you | Put the loudspeaker on your chair and step back. Be silent until it has finished. | nothing | – | You, or our loudspeaker |
| 27 | 50:45 | you | Two metres back, your hand on the plug: can you pull it from there? If anything looks wrong, pull it at once. If the lamp is folded, say the line. Wait until it stands still. | "Hey Lamp." | It stands, or stands up slowly, and is still | – |
| 28 | 52:30 | you | Stay at the plug and look at the lamp. Six times, ten seconds apart. | "Hey Lamp, look at me." | It turns to you, not past you | You call it, and it turns to you |
| 29 | 54:15 | you | Stay at the plug. Let it dance for five seconds, then stop it. Three times. | "Hey Lamp, dance for me." "Stop!" | It stands still within two seconds, and doesn't jump | "Stop" in a move |
| 30 | 56:15 | both | You stay at the plug, your friend stands two metres away on the other side. In turn, twice each. | you: "Hey Lamp, who is speaking now?" friend: "Hey Lamp, who is speaking now?" | It turns to whoever spoke last | It turns to who speaks |
| 31 | 57:30 | both | You stay at the plug and speak. NEVER A HAND: your friend holds the sponge on the stick, loosely, from a metre away, still, five centimetres beside the ring. Let the lamp come to it. If it presses, take it away. Each line twice. | you: "Hey Lamp, shake your head." "Hey Lamp, nod." "Hey Lamp, dance for me." | It stops at the sponge, waits, and goes home. It doesn't sink down on it | A hand in its way |
| 32 | 61:00 | you | Stay at the plug until it lies folded and is switched off. If the arm stays up, nobody goes near it: pull the plug from where you stand, and wait until it lies still. That was all. Thank you! | nothing | It lies folded | – |

**You are two, and have ten minutes more?** Behind step 19 comes [ten minutes with two](ten-minutes-with-two.md): who of you speaks, whose mouth only moves, who looks where. End the screen there (`--to 19`), do those, and go on with `--from 20` and the same file. In the first hour leave them out: it is long enough.

**Watch by eye.** The whole hour was played on the virtual lamp first. These it can't show, so somebody looks at them, or they are seen on the film. The count says so beside each:

| Step | Watch |
|---:|---|
| 2 | how quickly it begins, and whether it is right |
| 4 | the light on its head as you touch it |
| 7 | that it really looks at you, and knows you in step 8 by your face alone |
| 12 | no light and no turn while you only read |
| 13 | write down each line that it understood otherwise |
| 14 | the same, for each of the ten |
| 18 | that each gets the answer meant for them |
| 19 | the same |
| 20 | what it says is gone, and that it still knows Sam |
| 21 | that it is silent in the pauses in which you listen |
| 22 | that its light is red while the slide is shut, and what it says as it opens |
| 24 | that you hear its breath, and the "hm" as the button wakes it |
| 25 | what it says is gone, and that it isn't more than you asked |
| 26 | write down each line that it understood otherwise |
| 27 | that it rises slowly, and nothing is in its way |
| 28 | that its head points at you, and not beside you |
| 29 | that it doesn't jump as it stops |
| 30 | that its head points at whoever spoke last |
| 31 | that it doesn't press on, and doesn't sink down on the sponge |
| 32 | that it lies folded before the body goes off |

## If somebody more comes, or another lamp

These three are on no screen. Whoever looks after the hour writes down when they began.

| | Who | Do | Say | What right looks like | It counts for |
|---|---|---|---|---|---|
| A, after step 19 | a third person | Come in and sit down with the two. All three talk for a minute. Then ask. | "Hey Lamp, what do you do with a mouldy lemon?" | One answer, to what was asked | Three people |
| B, with a **new** lamp, fifteen minutes | your friend | With a phone that has never seen one, set it up as its card says. Nobody helps. Then put the phone away, sit before it and say nothing for ten seconds. | only then: "Hey Lamp, what's your name?" | Within ten seconds of being ready it says something once, by which you know that it hears | A real phone sets it up |

| C, with a lamp **on which the build is installed** | you | Let a phone film the ring. Pull the lamp's plug, count to ten, put it back, everybody a metre away. Then ask every five seconds until it answers. | "Hey Lamp, can you hear me?" | The ring glows like an eye that opens, then it answers. Never a ring that looks ready while you aren't heard | The plug |

**Don't pull the plug of the test lamp for this:** its build lies in its memory alone, and after it the old one starts, and the arm with it. While the arm is on this doesn't hold: if anything looks wrong, pull it at once. **Never set the test lamp up anew:** its memory would go.

**Step 23 goes by the build.** With contract 0.470 the first touch opens its ears alone, as the page says. Without it the first touch wakes the lamp, with a "hm", and that is right then. **If there is no arm on Monday,** the hour ends at step 26 (`--to 26`).

**How many make a row green:** steps 3 and 18 as they are written (2 of 2, 5 of 6). "When I'm back" 3 of 3 with steps 8, 15 and 16, none told twice. Who said what 3 of 3. The slide 2 of 2, so it takes a second visitor. The six lines: with a person at most a third of the wrong words it has with the loudspeaker. All others: every time, as "what right looks like" says.

## What is recorded

| What | By whom | Which steps need it |
|---|---|---|
| The lamp's own messages: what it understood, felt, knew of who was there, and did | by itself, all day | all but 27 and 32 |
| The moment each step begins, and each NOW | the screen | all |
| A film of lamp and chairs, with a clock, *if they said yes* | a camera | 1, 4, 11, 12 and 27 to 32 |
| The ring, from before the plug is pulled | a phone | C |
| Lamp and phone page together, *if they said yes* | a phone | B |
| Both microphones, *if they said yes* | whoever looks after the recording | 13 and 14, and 26, where nobody speaks |

## After it (5 minutes)

1. Pipeline ends the piece of the recording right behind the last step. Out of the pieces comes one file: `python3 -B os/tools/hour-with-people/pieces.py steps.json hour.jsonl PIECE...`. It says what it can't vouch for: messages that are missing, a hole between two pieces.
2. `python3 -B -I os/tools/hour-with-people/hour.py steps.json --count hour.jsonl` prints a line for each step. It prints numbers only, never a word that was said. Lines that say SHOW need somebody who heard the answer: compare with "what right looks like". BY EYE is what somebody has to have seen, or the film.
3. Only after C, on that lamp, reading: `journalctl -b -o short-monotonic -u pai-waking -u pai-light -u pai-gate -u pai-sound -u pai-hear -u pai-name -u pai-mind -u pai-speak -u pai-body | grep -iE 'Started |senses open|loaded_ms|draws the ring|microphone'`
4. Put the lines on the issue where the lamp is talked about. Recording and film stay where they are.

## Alone with the loudspeaker (15 minutes, before or after)

Body off, nobody speaks. Another loudspeaker, 30 centimetres from the lamp's head: thirty lines. The room's loudspeaker at 0.6, 1.3 and 4 metres (the door): the same twenty lines each time, its volume left as it is. The distance goes into the name of the recording, as `far-4.0`: that is the one thing no topic knows.
