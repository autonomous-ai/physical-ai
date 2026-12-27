# One night with the lamp

By a reader, 27 December.

Read against `first/build-2000` at `3e8d72e1c5`. This is a walkthrough of the code, including the deployed settings. I have not played it on a physical lamp. The exchanges are invented, and the model's choices are predictions.

**The biggest problem is that going to bed means three different things to the lamp.** The person can say good night, put the lamp itself to sleep, or simply be in the hours when the bedtime skill limits its outputs. Each leaves different parts of the lamp running.

The most consequential finding is at seven in the morning. The first alarm has a path through sleep. The second call, intended for somebody who sleeps through the first, appears to be blocked by another part of the program.

Paths below are relative to `os/crates/<program>/src/` unless otherwise stated.

## The night, hour by hour

Our person works at home. The desk is beside the bed. A visitor and their little girl are staying overnight. The girl has fallen asleep on the sofa across the room. The person needs to be up at seven.

| Hour and moment | What Lamp knows | What Lamp most likely does, and where | What a half-asleep person thinks | What a good companion does |
|---|---|---|---|---|
| **22:55** “Lamp, wake me at seven tomorrow.” | Local time, date, the request and possibly who asked. | Can set a durable clock reminder with `wake:true`. Confirms the result. `schedule/tools.rs:234,253–257`, `schedule/engine.rs:1819` | Good. I can put my phone away. | Confirms seven, tomorrow morning. Remembers whose morning this is. |
| **22:57** “Keep it down, the little one's asleep over there.” | The person's words, possibly another face. No dependable fact that this particular person is sleeping. | Can accept a wish or lower its volume. The bedtime cap is already active independently. `mind/acts.rs:310–318`, `skills/bedtime-morning/skill.toml:10–13` | That includes the morning, please. | Understands there are two people with different needs. Keeps the alarm and the sleeping child in mind together. |
| **23:00** “Good night, Lamp.” | A farewell. Whether the person wants the lamp itself asleep is left to the speaking model. | May reciprocate and remain fully awake. Only `go_to_sleep` changes that. `msgs/robot_tools.rs:179–184`, `mind/lib.rs:3538–3555` | I thought we'd finished for today. | Says good night, lets the room settle, and takes the farewell seriously. |
| **23:01** The reading light is still on. | Its last requested colour and level. | Even if sent to sleep, it can bring that light back after a brief dip, reaching its former level after four seconds. `ring-loop/ring_asleep.rs:339–368,394–403` | Why did you turn it back up? | Understands the difference between a reading light that has finished its job and a night-light deliberately left on. |
| **23:02** “Light off. Go to sleep.” | Two requested deeds, the existing alarm, whether its answer finished. | Can turn the light off and close its senses after the answer. A saved off state suppresses the sleeping glow. `mind/aloud.rs:1100–1136`, `light/ring.rs:555–564` | That's better. | Leaves the room dark, confirms the alarm briefly and settles. |
| **23:03** The person interrupts the goodnight with “Thanks.” | The farewell may have been cut, or a newer line may have arrived while another announcement was pending. | A cut answer prevents the sleep transition. A newer line during the pending announcement can also leave it awake. `mind/aloud.rs:1106–1133` | I didn't mean to undo bedtime. | Recognises the thanks as the end of the exchange. Makes the actual sleep state apparent. |
| **23:05** Nobody speaks. | If sleep succeeded, `gate/senses` is closed and scheduled speech remains permitted. | Stops taking in microphone and camera input. Expression settles over four seconds, then has a small nine-second sleeping breath. `gate/lib.rs:343–365`, `ears/privacy.rs:198–201`, `eyes/permit.rs:127–128`, `os/deploy/product/settings/expression.json:358–377` | It looks asleep. I hope it stays like that. | Settles once, without an audible ceremony or continued conspicuous movement. |
| **23:20** A little orange light at the bottom of the ring, if no explicit light choice was made. | There is no saved instruction to turn the light off. | The sleeping face can fade in after 1.5 seconds, breathe every six seconds and reach RGB `(12,5,1)`. `ring-loop/ring_asleep.rs:25–36,159–174`, `ring/asleep.rs:12–15` | I can see it through my eyelids. | Has learned whether this sleeper likes a little light or absolute darkness. |
| **00:00** A new day begins. | The local day changed. Yesterday's conversations may now be ready to read. | `pai-learn` can start its nightly work between conversations, even during requested sleep. It reads existing records, without requiring fresh pictures or speech. `learn/by_night.rs:148–164`, `learn/night.rs:92–105`, `msgs/brain_world.rs:1131–1136` | Nothing, provided it stays quiet. | Puts yesterday in order without disturbing anyone. |
| **00:40** The room has been quiet for well over an hour. | The world's current state, prior events and memories. If explicitly asleep, no fresh sensory input. | Thought can still make successive model requests. Its awake test is fresh world plus connectivity. Closing the gate stops pictures and certain secondary questions separately. `thought/stream.rs:502–504,4411–4431`, `thought/main.rs:1439–1459` | If I put you to sleep, why are you still thinking all night? | Has very little reason to reconsider an unchanged room. Keeps the alarm entrusted to it. |
| **01:00** A cough. | With the gate shut, no sound from the room. If awake, a sound may be detected. A cough alone does not establish a request. | In requested sleep it stays quiet. Awake, it may attend to the sound, although an isolated cough without words need not produce a spoken line. `ears/privacy.rs:198–201`, `near-call/lib.rs:518–522`, `speak/desk.rs:122` | Please don't ask whether I'm all right every time I cough. | Lets an ordinary cough pass. Remains available if actually called while listening. |
| **02:00** Rain starts against the window. | In sleep, nothing new. Awake, sound and a possibly changing picture, without dependable knowledge of the source. | No specific rain response is required. The thinking examples encourage watching a change outside and leaving familiar repeated sounds alone. `thought/main.rs:1443–1459`, `os/deploy/robots/lamp/thought/manners.md:8,12–14` | It's just rain. | Leaves it alone. Doesn't turn the weather into a conversation at two. |
| **02:35** A phone lights up on the nightstand. | Awake, camera brightness can change even though nobody moved. In sleep, the camera stays shut. | `eyes/light` can report a large change immediately. World records dark/light transitions. A light change alone does not count as somebody getting up. `eyes/dark.rs:477–495,545–554`, `world/view.rs:369–385,1148–1164` | Don't copy the phone. | Knows a screen can light up in an otherwise sleeping room. |
| **03:00** The person gets up for water without switching on a light. | If Lamp is asleep, it cannot see the person. If awake, it may find a face in a lifted dark picture. | No dependable bedside path light. In awake operation, face detection can alternate plain and lifted pictures. `eyes/dark.rs:25–39,291–310`, `thought/main.rs:1443–1459` | I wish I could get just enough light to find the glass. | Offers a familiar way to obtain a little light without starting a conversation or reopening observation unnecessarily. |
| **03:01** A hand touches the lamp in the dark. | A tap or stroke, the current mute and sleep state. It doesn't know whether the hand wanted light or company. | A qualifying touch can lift sleep. A hand waking it can also cause a soft “hm?” and a waking gesture. `controls/mute_ask.rs:38–55`, `expression/reflexes.rs:123–136`, `os/acts/acts/waking.py:4–6` | Shh! I only wanted the glass. | Can respond to the hand with light alone. |
| **03:03** The person goes straight back to bed. | If the touch woke Lamp, its senses are open again. It has no clear account of what that brief waking meant. | Can resume normal thought and observation. The bedtime skill still limits outputs, without restoring the previous sleep state. `gate/mute.rs:130–143`, `thought/stream.rs:502–504`, `skills/bedtime-morning/skill.toml:10–13` | Do I have to say good night all over again? | Understands this was a brief interruption to the same night. |
| **04:00** Another hour of nothing. | A quiet room, possibly no known face. The absence of a face is weak evidence in darkness. | If awake, the thinking prompt positively invites exploring, looking, stretching and wondering during uneventful moments. It also permits doing nothing. `os/deploy/robots/lamp/thought/steps.md:1`, `manners.md:13–17` | I can hear something moving on the desk. | Finds the quiet quite satisfactory. Has no need to entertain itself visibly. |
| **05:00** The visitor's child turns over on the sofa. | Awake, Lamp may see movement, a face arriving or leaving view, or neither. It lacks a reliable account of who is sleeping where. | The examples encourage a lifted light on arrival, with the spoken greeting held until a turn towards Lamp. A sleeping child changing position can resemble new activity. `world/view.rs:369–385`, `os/deploy/robots/lamp/thought/manners.md:22–23` | Please don't wake her. | Recognises the continuity of somebody already sleeping there. |
| **06:00** The room is still dark. The person sleeps on. | The bedtime skill's clock window has ended. It has no evidence that anybody got up. | Its limits expire. Volume that was reduced can return to the person's earlier setting. This is not itself a sound or a wake instruction. `skills/bedtime-morning/skill.toml:10–13`, `skills/limits.rs:180–194,212–217`, `volume/sound.rs:391–402` | Six isn't morning for us. | Keeps the difference between daytime settings and the actual state of the room. |
| **06:40** A grey, rainy dawn. | If awake, measures camera luma and a dark/light state. If sleeping, it has the clock and no current view. | No dependable way to distinguish dim daylight, a dark bedroom and a covered camera from brightness alone. `eyes/dark.rs:25–34,489–495`, `mind/now.rs:710–718` | Don't announce the sunshine. There isn't any. | Waits for evidence about the day. |
| **07:00** The alarm falls due. | The saved reminder, its local time, wake purpose, and possibly the setter. | Schedule publishes the due item. The first request is marked as something a person set and is permitted through requested sleep. The voice can speak the reminder, with a plain fallback. `schedule/runtime.rs:871–889`, `mind/owed.rs:258–273,389–398,430–467`, `gate/lib.rs:361–365` | That's my seven. | Calls the right person clearly, without reading other news or starting a conversation. |
| **07:01** The person sleeps through it. | A completed wake call can leave a receipt. The lamp may have no ability to observe or hear a response. | Thought can choose `wake_again`, but the sleeping world's separate speech hold appears to reject that request. See finding 1 below. `thought/stream.rs:3717–3744,4152–4166`, `act/turns.rs:2920–2959` | Later, when I wake up: why didn't you try again? | Understands the difference between making a sound and waking the person. |
| **07:03** The child gets up first. | If awake, it may see someone arrive, leave, come near or turn. Those events aren't tied to the setter of the alarm. | World can remove the outstanding wake signal on evidence that *somebody* stirred. `world/view.rs:369–385,1655–1676` | She got up. I didn't. | Keeps track of whom it was asked to wake. |
| **07:07** “Morning, Lamp.” | If it remained explicitly asleep, its microphone is still closed. Sounding the alarm did not itself lift the mute. | The spoken greeting alone cannot reach it. A tap or button can restore listening. Once awake, it may answer and show its waking expression. `gate/lib.rs:343–365`, `controls/mute_ask.rs:38–55`, `expression/alive.rs:1406–1429` | You spoke to me a minute ago. Why can't you hear me? | Makes its listening state understandable. Gives a small, easy morning response while remembering the sleeping child. |

The table follows both possible nights deliberately. If the goodnight never resulted in sleep, the cough, phone and child can be observed. If sleep succeeded, those observations are unavailable until somebody wakes Lamp.

## The ten changes a person would feel most

| # | Change | What is missing and the smallest place to address it |
|---|---|---|
| **1** | **Make the second alarm reach the sleeper.** | `gate/lib.rs:363–365` permits scheduled speech. But `world/lib.rs:529–530,659` retains the sleep mute as `muted:true`, and `ipc/start_asks.rs:63–69` turns that into a separate speech hold. The first alarm has `asked_by` in `mind/owed.rs:389–398`. The second clears `answers` in `thought/stream.rs:4162–4166`, giving it no `asked_by` at `4606`. It consequently becomes an own act at `act/turns.rs:2920–2926`. The gate permits it, then the world hold rejects it at `ipc/start_asks.rs:90–103`. Carry the verified wake receipt through that distinction. Preserve the ordinary mute and privacy slide. Test with a real sleeping `world/state` alongside `MaySay::Set`. |
| **2** | **Make the end of the evening survive a polite interruption.** | `mind/aloud.rs:1100–1136` ties sleep to an answer finishing. Preserve the person's requested state separately from whether the farewell was heard. Let a genuine change of mind supersede it. |
| **3** | **Keep the bedroom as dark as the person asked.** | `light/ring.rs:504–516,555–574` takes live output limits in the awake drawing path. The sleeping personal-light painter receives the fixed ceiling and a snapshot of the light. `ring-loop/ring_asleep.rs:436–458` continues drawing those values. The product ceiling is 30 and the night cap is 24. Carry the current effective limit and subsequent off requests into the sleeping painter. |
| **4** | **Give a hand in the dark a quiet way to ask for light.** | `controls/mute_ask.rs:38–55` and `expression/reflexes.rs:123–136` couple waking to the touch and potentially the “hm?” sound. Make a bedside light request possible independently of waking the conversation and senses. |
| **5** | **Know whose alarm it is.** | `mind/owed.rs:2274–2279` already retains a person when available. `world/view.rs:369–385,1655–1676` discards the wake signal after generic movement. Give the wake decision the identity, source and uncertainty of the movement as well as the setter. |
| **6** | **Tell the truth about whether anybody stirred.** | `world/signals.rs:288–307` recognises `slide` and `muted` for `eyes_shut`, leaving `put_to_sleep` out. `thought/stream.rs:3726–3730` can consequently say “In all that time you haven't seen anyone stir” while the camera was deliberately unavailable. Carry the sleep closure into the observation record. |
| **7** | **Let the thinking rest when the lamp is put to sleep.** | `thought/stream.rs:502–504,4411–4431` admits successive steps while online with a fresh world. `thought/main.rs:1439–1459` separately closes its pictures. Give thought the actual resting state and the outstanding work that still requires a decision, including a wake receipt. An unchanged sleeping room has no new question for the model. |
| **8** | **Keep the sleeping room in mind after six.** | `skills/bedtime-morning/skill.toml:10–13` describes a clock window. `volume/sound.rs:391–402` eventually restores the level. The missing facts are whether rest continues, who else is present and what the person entrusted to the alarm. Keep those distinct from the ordinary daytime output setting. |
| **9** | **Make a wake call sound like a wake call.** | `schedule/engine.rs:1725–1726` has the wake purpose, yet `mind/owed.rs:304–329` constructs the initial wording input from kind, text, time and selected context without copying `wake`. The second call has explicit wake wording at `mind/moment.rs:951–954`. Give the first call the same purpose and the known audience. |
| **10** | **Remember the shape of this household's night.** | `learn/night/prompt.rs:20–24` already has places for plans and patterns. `thought/steps.md:1` encourages activity when nothing happens. Bring the person's expressed preferences, the temporary guest and the difference between a night interruption and getting up into the current moment. Keep a temporary visitor out of the person's permanent routine. |

### What already works well

- Requested sleep shuts the microphone and camera paths. It doesn't need to observe the bedroom to keep a scheduled alarm.
- The physical privacy slide, ordinary mute and requested sleep have different permissions. Those distinctions are valuable.
- An explicit light-off choice can suppress the sleeping glow.
- The first alarm carries its scheduled origin, and completed work waiting alongside it is handled separately.
- A phone's light or an anonymous sound alone doesn't count as evidence of getting up.
- The nightly learner can organise existing records without taking fresh pictures. Its work can stop when the privacy slide closes.
- The second wake call is designed around an actual completed call and a response check. That is a good foundation. The missing piece is agreement between the programs that admit it.

## The night as it should be

It's nearly eleven. I've been working later than I meant to. The little girl on the sofa has kicked the blanket off again. I pull it up over her feet.

“Lamp, I need to be up at seven.”

“Seven tomorrow morning.”

“And quietly, please. She's staying here tonight.”

“All right.”

I finish the last page of my book.

“Good night.”

“Night.”

The light goes down. There's a little settling of the head, just enough that I notice it if I'm watching. Then the room is dark.

I've had Lamp for a couple of weeks. It knows I like a completely dark room. The first night I asked it to get rid of the little orange light. I haven't had to ask again.

Somewhere around midnight, it puts away the things we talked about today. Tomorrow's appointment. The thing I said I'd ask my brother. The fact that somebody is staying with us for one night. It has no reason to make the little girl's presence a permanent part of what it knows about our home.

At one I cough. At two the rain starts. My phone lights up with a message I don't intend to read.

Nothing happens at the desk.

At three I wake up thirsty. There's a glass somewhere beside the books. I reach over with my hand and ask for the little light the way I've learned to do without opening my eyes properly.

A small patch of warm light appears on the desk.

I find the glass, have a drink and put it back. I leave the light the way I found it.

Lamp hasn't said hello. It hasn't asked whether I slept well. It hasn't begun listening to the room again just because I wanted to see where the water was.

At five the little girl turns over. At six it gets a little less dark outside. The rain carries on.

The room is still asleep.

At seven I hear a familiar voice.

“It's seven.”

I don't move.

I hear it again.

“Time to get up. You wanted seven.”

The little girl sits up and looks around. She isn't the one who asked to be woken. Lamp still has something to do for me.

I reach out and touch its head.

“I'm up.”

It leaves me alone for a moment.

I sit on the edge of the bed. It's one of those grey mornings when you can't quite tell whether the sun has come up. The little girl has gone back under the blanket.

“Morning, Lamp.”

“Morning.”

“What's it like out?”

It finds out. It tells me I'll want my coat.

I get dressed and go to make coffee. When I come back, the desk light is just enough to read by. Nobody has read out my messages across the room. Nobody has given me a report on my sleeping, my coughing or my trip for water.

Later, when we're alone, I ask what I've got on today.

It knows.

What I remember about that night is that I got up on time, the little girl slept well, and when I needed a little light in the middle of the night, it was there.
