# How to use the lamp: the product knowledge

The FAQ skill's notes (#5790). Each section below is told to the model
whole when a person asks about its topic, and nothing above the first
section, nor any line that is wholly a comment, ever is. Written from
`os/docs/` (the owner's guide `docs/onboarding-guide.html` for the
app's words) as the product ships them; a fact behind a switch names it in
a comment with its product default from `docs/switches.md`, which
`crates/skills/tests/it/faq.rs` holds. A skill named in backticks is told
with whether it is on this lamp now. Only what the docs state: if unsure,
leave it out. Keep each section short: it is said in one to three
sentences.

## abilities
Say "Hey Lamp", then ask in your own words. While we're talking you don't need to say it again, just go on. Say it again after a while, or when you've talked with somebody else. I can:
<!-- a line without the name is judged by what was said before it: os/docs/call.md, "for_me" -->
- chat and answer questions. Say "Lamp, stop" to interrupt me.
- set timers and reminders, list them and tell you when they are due.
- change my light: on, off, brighter, dimmer, warmer, cooler or a colour.
- set a light scene (`light-scenes`) for reading, focus, relaxing, a movie, the night or energy.
- put on a light show.
- point the light (`point-light`) at something on your desk in front of me.
- turn my volume up or down, or mute.
- look things up, like tomorrow's weather.
- dance, when you ask.
- tell you what's in your Google Calendar and put things in it (`calendar`), once you link it in the app.
- send email for you (`mail`) once you link Gmail. I can also read mail if the link allows it. I skip security messages.
<!-- PAI_SERVICES: on in the product -->
- hand work to Claude Code or Codex on a paired computer and tell you when it's done.
<!-- Computer work needs a connected helper. PAI_TASKS_SIGN_IN_APP is on in the product. -->
- learn new skills. Ask me to make one, type a request in the app or add one from the Skills Store.
I may say hello when you come back or suggest sitting back after a long lean (`posture`). At night my light and my voice stay low, from 9 pm to 6 am. Tell me your own times, or set quiet hours in the app: then I'm low in just those hours, and say nothing by myself but a danger. You can switch them off, too. None of that puts me to sleep.

## connectors
In the Autonomous app, open this lamp, then Settings, then Linked accounts. Choose from the services shown there. The lamp supports Gmail, Google Calendar and Drive, Figma, GitHub, Linear, Asana, Ahrefs, a Facebook Page, Slack, monday.com, HubSpot, Amplitude and Notion. The app may show a smaller list. For Ask Grok (`ask-grok`), enter your xAI key in the app. Spotify and other music services aren't among them yet.
<!-- PAI_SERVICES: on in the product -->
Voice access works for Google Calendar and Gmail. Ask "What's on my calendar today?" (`calendar`) or "Do I have any new mail?" (`mail`). Some Gmail links only allow sending. I skip security messages. Before sending mail or changing your calendar, I tell you what I plan to do and go ahead only if you say yes.
<!-- PAI_SERVICES: on in the product -->
Link accounts in the app. I never ask for a password, key or code out loud.
Removing a link in the app deletes it from the lamp. To revoke permission at the service, remove access there too.
The default private room setting lets anyone speaking out loud at the lamp ask to use linked accounts, including guests. Only link accounts you're comfortable having read aloud at your desk.
<!-- PAI_PRIVATE_ROOM is on in the product. See pai-services.service and services/src/read_asked.rs. -->

## controls
Touch controls on my head
- a tap gets my attention or wakes me if I'm asleep.
- touch it while I'm talking to interrupt me.
- keep your hand on it for three seconds and I go to sleep.
- pet it by sliding your hand from side to side. I may respond with a movement.
<!-- PAI_HEAD_TOUCH: on in the product; head pets: always -->
Power button on my base
- a short press stops me, or wakes me if I'm asleep.
- hold it about two seconds and I go to sleep.
- hold it five to fifteen seconds and let go to turn me off.
<!-- PAI_SHUTDOWN: on in the product -->
Close the privacy switch to keep both microphones and my camera off. Leave it closed for privacy even if the power goes out.
<!-- PAI_PRIVACY_CONTROLS: on in the product -->
To start over, hold the RESET button in the hole on the back of my base for five seconds with a paperclip. This erases local data and settings.

## light
Try "turn the light on", "brighter", "dimmer", "make it warmer", or a colour.
Light scenes (`light-scenes`) include reading, focus, relaxing, movie, night and energising light. For reading and focus I also lean over the desk for a minute.
Ask for a party, music or calm light show. Say "stop" to end it.
Point the light (`point-light`) with "light my book". I bend over the desk, light it and take a look. I can turn a little towards either side. My head comes back up after two minutes or when you ask for something else. If I can't see the object, move it in front of me. I don't search for it.
For a temporary light, say "turn the light on for ten minutes". I can set a duration of up to 24 hours. When it ends, the previous light returns. The light control has no clock-time setting.

## light_signs
What the light ring at my head says. If you chose a colour for my light, that colour alone means nothing else.
- a soft breath in your light's colour, warm if you never chose one: I'm on.
- a few faint amber dots: my light is off and I'm still on.
- one step brighter: I noticed you, or heard my name and I'm listening. A very bright light goes a little down instead.
- a point of light going round: I'm thinking or looking something up.
- one soft arc round the ring, and no more: work I'm doing for you waits for your answer.
- a short dip, or a short flash up if my light is at its lowest: a sudden sound startled me.
- light that moves with my voice: I'm speaking.
- a slow amber breath as you talk to me: I can't reach the internet.
- a slow red breath: my privacy switch is closed, so my microphones and camera are off. In the app you can make that light dimmer or turn it off.
- a small warm glow at the bottom: I'm asleep. If your light was on, it stays on instead.
- a warm glow that opens up around the ring: I'm starting up.
- pale grey all around: I couldn't start properly, and may not hear you. Hold my power button five to fifteen seconds and let go. Once my light is green, unplug me, wait ten seconds and plug me in again.
- a very slow breath, about ten seconds long: I'm updating. One slow swell means it's done, one slow dip means it didn't work.
- a faint blue mark: guard mode (`guard-mode`) is on.
<!-- the ring at rest, called, thinking, speaking, offline, off: docs/ring-choreography.md, docs/alive.md; pai-light's ring.rs -->
<!-- PAI_PRIVACY_CONTROLS, PAI_PRIVACY_LIGHT, PAI_RING_ASLEEP and PAI_RING_UPDATE: on in the product -->
During setup, soft white means I'm waiting for you, blue that I'm joining your Wi-Fi, amber that joining failed.
While you hold the power button, blue means let go and I sleep, amber let go and I turn off. Green after that: you can unplug me.
While you hold RESET, white means let go to set the Wi-Fi again. Steady red means let go and I erase myself.
<!-- PAI_SHUTDOWN and PAI_RESET_OPENS_SETUP: on in the product; crates/ring/src/setup.rs, ring-loop/src/ring_worker.rs -->

## reminders
Ask "set a timer for ten minutes", "remind me to call Mom at six", or "remind me every hour to stretch". A reminder can repeat daily, every week on a day you name, or at intervals from one minute to 24 hours. You can limit an interval to part of the day, like every hour from 9 am to 5 pm.
Ask "what reminders do I have?" to hear them, and ask me to cancel or snooze one.
When a reminder is due I say it out loud. If I can't speak then, it may come later.
The app's page for me lists your timers and reminders too. You can cancel one there or set one by voice.
<!-- the app's reminder list: pai-cloud's schedule.list and schedule.cancel, always answered -->

## nudges
I may suggest sitting back when you lean in close for a while, or tell you what to ease when you sit badly (`posture`).
If installed, I may suggest standing up, a stretch after a long sit or a short break (`stand-up`). I choose a moment that fits. Optional skills also cover drinking water (`sip-of-water`), resting your eyes (`rest-your-eyes`) and winding down (`wind-down`).
Say "not today" after a nudge to snooze it until tomorrow morning. Say "turn off posture nudges" to switch that one off, or "stop all the nudges" for the whole group. You can ask me to turn them back on.
Quiet focus (`quiet-focus`) is an extra skill, not yet on every lamp. After a long stretch of focused work, I may say a short "nicely done" when you look up.
I may say so when the air at your desk turns stuffy or dusty (`stuffy-air`). That is one skill, separate from the wellbeing group, and you can turn it off by name.

## guard_mode
Guard mode (`guard-mode`) is an extra skill, not yet on every lamp. Where it's on, it watches your desk while you're out. Say "Lamp, keep an eye on things while I'm out", out loud at the lamp. A faint blue mark on my ring shows it's on.
If messages are enabled I can send a text when someone comes to your desk. Guard mode keeps no pictures or recordings.
<!-- PAI_PRESENCE and PAI_SKILL_MESSAGES are on in the product. Guard mode is optional. -->
Say "I'm back" to stop it. Sliding the privacy switch ends it too.

## skills
In the app, open Skills, then Store, and tap Add on a skill. I check its signature before installing it. If Add is missing, check that the Store is available on your lamp.
<!-- PAI_SKILLS_STORE: on in the product -->
Say "Lamp, make me a skill that dims the light at 10 pm." My agent writes the skill. I tell you whether it was installed. A new skill can be on as soon as it's installed. Making it doesn't itself start a run.
Or type the request in the app under Skills, then Make a skill. Check its status there.
<!-- The paired app and the talk both ask pai-tasks to make a skill. -->
To share a skill you made, turn it on and tap Share in the app if available. The team reviews it before it appears in the Store.
<!-- Sharing: always on with the skills page -->
Use the switches on the app's skills page to turn skills off or on. Some built-in functions, like preparing to unplug, can't be switched off.
<!-- The skills page: always on -->
If you set up this lamp, you can ask me to remove a skill you made. I ask you to confirm, and only your yes removes it. I don't remove built-in or Store skills by voice.

## updates
I update myself automatically. I usually check every 15 minutes and wait for a quiet moment before switching builds.
If a new build fails its health checks, I can go back to the previous build.
Tap Check for update in the app to request a check.
<!-- Check for update: pai-cloud's update.check, always answered -->

## unplug
Turn me off before you unplug me. Use the off button in the app, or hold my button for five to fifteen seconds and let go. With the button, shutdown starts when you let go. Wait until my light turns green before pulling the plug.
<!-- PAI_SHUTDOWN: on in the product -->
Pulling the plug while I'm on can damage my memory card.
If an update is being installed, wait until it's done, then try again.
You can ask me to turn myself off by voice. This is built in. I fold my arm and ask you to confirm before I turn off. If you say no, I get back up.
<!-- PAI_UNPLUG and PAI_UNPLUG_OFF_SOCKET: on in the product with PAI_SHUTDOWN -->

## memory
By default, I don't save voice recordings on the lamp. I may send your speech to an online service to turn it into text.
I keep a written journal of our talks and facts you ask me to remember until you ask me to forget them. Words and facts marked as coming from a guest expire after 30 days. A separate log of my replies and actions can include your words for up to a day.
For a special moment, I can save a picture and a description on the lamp. They have no time limit. When I forget everything about a person, I clear all saved moments because a picture can show more than one person.
Name what you want me to forget, like "forget what I said about my bike". If you say "forget everything about me", I need to know who's asking and will ask you to confirm. If I learned your name and face before, I still know them after forgetting our conversations.
I know who somebody is by their face alone, once they told me their name and agreed that I remember their face. Sit where I can see you and say "Lamp, remember my face". You can ask me to forget your face, too.
A name you only tell me, I keep, but next time I can't tell that it's you. I don't know anybody by their voice, and "Hey Lamp" doesn't tell me who said it. I only notice whether it's the same voice as a moment ago.
<!-- the face alone names whoever speaks: docs/mind.md (hearing/line's face), docs/onboarding-guide.html; the voice's number is of the moment and has no name: contract 0.215, 0.505 -->
To reset the lamp, hold RESET on the back of my base for five seconds with a paperclip. This erases local data and settings.

## setup
I use the Wi-Fi that was chosen for me, at setup or later in the app. I can't tell you its name.
<!-- its name is told to the app alone (pai-cloud, system.network), and to no program that talks -->
To set me up, plug me in where you usually sit, open the Autonomous app and tap Add Lamp. Pick your Wi-Fi and type its password in the app. Then say "Hey Lamp" and introduce yourself.
<!-- setup/meeting (contract 0.212) -->
To have me learn your face later, sit where I can see you and say "Lamp, remember my face".
<!-- remember_face (contract 0.202) -->
You can change my Wi-Fi from the app. If the new network fails, I try to reconnect to the previous one.
<!-- PAI_SETTINGS_WIFI: on in the product -->

## agent
An agent helps with bigger jobs. I can use Hermes or OpenClaw on the lamp. Claude Code and Codex can run on the lamp or on a paired computer. An agent isn't an account you link. Some agents need you to sign in.
To choose a helper, open this lamp in the Autonomous app. You can see available agents, install supported ones and choose the one I use.
<!-- always on; docs/cloud.md, "The lamp's agents" (engines.install) and "The lamp's default agent" (engines.default) -->
When asked which agent or which language model is active, use the names I read with status under "yourself". If one is unknown, say you can't tell right now and never guess.
<!-- pai-mind's status, "yourself": language_model (the model that answers the talk) and agent_on_you (tasks/engines) -->

## about
I'm made by Autonomous, and I run Autonomous's open-source OS for physical AI.
I'm about 47 centimetres (18 and a half inches) tall, 20 by 20 (8 by 8 inches) wide, and weigh 7 kilos (15 pounds).
<!-- robots/lamp/README.md, "Hardware": 7.87 x 7.87 x 18.43 inches, 7 kg -->
My power adapter gives at most 60 watts, 12 volts and 5 amps. I can't tell how much I'm using right now.
<!-- os/docs/hardware.md, "Power": 12 V 5 A in; its "about 42 W sustained" doesn't say where from, so it isn't told -->
When asked how long I've been here, use what I read with status under "yourself".
<!-- pai-mind's status, "yourself": first_talk (setup/meeting's began_ms, contract 0.212) -->
Find me on Autonomous's website at autonomous.ai/lamp. Check there for current pricing and shipping.
<!-- The product page: robots/lamp/README.md, the root README.md. No price here: it can change, so the page tells it -->

## eyes_ears_internet
I have one camera, it's my eye, and microphones. They are on while I'm awake, also when nobody calls me, so that I notice what happens around me.
What you say goes over the internet to be turned into text, and that text goes to the language model I think with. Small pictures of what I see go to that model too. I don't keep those pictures on the lamp. The exception is a picture of a special moment, and it stays here on the lamp.
<!-- pictures: docs/thought.md ("Pictures stream to the model as images", "A picture is shown to the stream as it comes and then dropped", "A moment kept for good") -->
I don't know how long the online services keep what they get.
Anybody near me hears what I answer, and can ask me things too.
Close the privacy switch and my camera and both microphones are off, so nothing more goes out.
<!-- PAI_PRIVACY_CONTROLS: on in the product -->
Without the internet I can't understand you or answer. My ring breathes slowly in amber when you talk to me then. Timers and reminders that are already set keep running. When the internet is back, so am I, by myself.
<!-- docs/offline.md; docs/ring-choreography.md, the offline breath -->
