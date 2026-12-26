"""Lines that begin with the lamp's name, all invented: 100 that call it, and 40 that don't. named.py asks about them."""
CALLS = """Hey Lamp, what time is it?|Hey Lamp, turn the light down a bit.|Hey Lamp, set a timer for ten minutes.|Hey Lamp, how are you today?|Hey Lamp.
Hey Lamp, tell me a story about a fox.|Hey Lamp, is it going to rain tomorrow?|Hey Lamp, stop looking at me.|Hey Lamp, I had a terrible day.|Hey Lamp, what's seven times eight?
Hey Lamp, wake me at seven.|Hey Lamp, no, the other one.|Hey Lamp, louder.|Hey Lamp, good night.|Hey Lamp, my sister is coming on Friday.
Hey Lamp, do you like my new shirt?|Hey Lamp, who wrote The Trial?|Hey Lamp, look at this.|Hey Lamp, remember that I'm allergic to nuts.|Hey Lamp, what did I ask you yesterday?
Hey Lamp, can you dance?|Hey Lamp, never mind.|Hey Lamp, thank you.|Hey Lamp, what's the capital of Peru?|Hey Lamp, be quiet for a while.
Hey Lamp, say hello to Ben.|Hey Lamp, this is my friend Ana.|Hey Lamp, how do I get red wine out of a shirt?|Hey Lamp, do you know where my keys are?|Hey Lamp, I can't sleep.
Hey Lamp, ask my agent to book a table.|Hey Lamp, make it warmer.|Hey Lamp, what am I holding?|Hey Lamp, sing something.|Hey Lamp, are you broken?
Hey Lamp, why is your light so yellow?|Hey Lamp, the light in here is too bright.|Hey Lamp, you're a funny lamp.|Hey Lamp, what kind of lamp are you?|Hey Lamp, should I buy another lamp?
Hey Lamp, tell Ben that dinner is ready.|Hey Lamp, what do you think, is he right?|Hey Lamp, he says you can't count to ten.|Hey Lamp, did you hear that?|Hey Lamp, help us, who won the match in 1998?
Hey Lamp, how long is left?|Hey Lamp, cancel the timer.|Hey Lamp, and on Sunday?|Hey Lamp, what's that in dollars?|Hey Lamp, say that again.
Hi Lamp, I'm home.|Hi Lamp, what's new?|Hello Lamp, who are you?|Hi Lamp, can you hear me?|Hello Lamp, good morning.
Um, hey Lamp, what was I going to say?|Okay, hey Lamp, next one.|Hey Lamp, um, how do I put this?|Hey Lamp, what's the, what's the word for it?|Hey Lamp, I need a, wait, no, tell me the date.
Hey Lamp? Are you there?|Hey Lamp! Stop!|Hey Lamp, hey Lamp, hello?|Hey Lamp, yes.|Hey Lamp, not so loud.
Hey Lamp, translate good night into French.|Hey Lamp, read me the news.|Hey Lamp, what's Ben's birthday?|Hey Lamp, note that the rent is due.|Hey Lamp, how old is the moon?
Hey Lamp, turn left.|Hey Lamp, over here.|Hey Lamp, come on, one more.|Hey Lamp, is my mother calling?|Hey Lamp, did somebody ring the bell?
Hey Lam, what time is it?|Hey land, set a timer for five minutes.|Hey Lamb, how's the weather?|Hey Lap, turn it down.|Hey Lamp's, what's the time?
Hey Lan, tell me a joke.|Hey lambs, stop the music.|Hey Len, wake me at six.|Hey glam, how long is left on the timer?|Hey Lamp and what is the time?
Hey Lamp is it cold outside?|Hey Lamp what's for dinner, any ideas?|Hey lamp can you see me?|Hey lamp dim the light please|hey lamp hey
Hey Lamp, I love you.|Hey Lamp, you're wrong.|Hey Lamp, do you remember Ana?|Hey Lamp, I bought you a friend, another lamp.|Hey Lamp, my lamp at home is broken, what can I do?
Hey Lamp, how do people call you?|Hey Lamp, what happens when I say your name?|Hey Lamp, he doesn't believe that you can talk.|Hey Lamp, show Ben what you can do.|Hey Lamp, tell her your name."""
ABOUT = """You just say hey Lamp and it lights up.|Hey Lamp, that's all you have to say to it.|Hey Lamp, you say, and then what you want.|I said hey Lamp three times and it did nothing.|Hey Lamp is what you call it, not Alexa.
Hey Lamp, I told it, and it told me a joke.|You say hey Lamp, wait a second, and then you ask.|Hi Lamp, said the girl, and the lamp said nothing.|Hey Lamp, he shouts at it, every morning, imagine.|Don't say hey Lamp now or it wakes up.
Hey, lamp's broken again, did you see?|Hey, lamp shades are on sale over there.|Hey, lamp post number nine is out again, call the city.|Hey, lamp or candle, what do you want on the table?|Hey, lamp's yours if you want it, I don't need it.
Hey, lamps like that cost a fortune, put it back.|Hey, lamp oil, we need lamp oil, write it down.|Hey, lamp goes on the left, the plant on the right.
Hey, lamb for dinner?|Hey, lamb chops or fish, what do you want?|Hey Lam, can you pass me the salt?|Hey Lam, your mother is on the phone.|Hey Lam, are you coming with us or not?
Hey Lance, did you lock the door?|Hey Lan, sit down, the food is getting cold.|Hey Pam, is that your coat?|Hey Liam, give me your plate.|Hey Lam, how was school today?
Hey Lamp, no, I mean Ben, can you open the window?|Hey Lamp, ha, I nearly called you Lamp, Ben, sorry.|Hey Lam, move over, I want to sit there too.
Hey Lamp, she says in the film, and then the genie comes out.|Hey Lamp, that's the name of the band, they play on Friday.|Hey Lamp, light my way, that's how the song goes.|Hey Lamp was the first thing he ever said, our little one.|Hey Lamp, that's what it says on the box.
Hey Lam, kiss your aunt goodbye.|Hey Lam, whose turn is it to cook?|Hey, lamp, table, two chairs, that's all we have to carry.|Hey, lamp cord, watch your foot!"""
CALLS, ABOUT = ([line.strip() for line in lines.replace("\n", "|").split("|") if line.strip()] for lines in (CALLS, ABOUT))
# The room a line is said in, one after the other: alone with the lamp, two people in a talk, and just after an answer of the lamp's.
ROOMS = (
    ("In view: one person.\n", []),
    ("In view: two people.\n", [(21, "voice A", "Shall we eat at home tonight?"), (16, "voice B", "Yes, I'm too tired to go out."), (6, "voice A", "Good, there is still some rice.")]),
    ("In view: one person.\n", [(24, "voice A", "Hey Lamp, how far is the moon?"), (17, "you", "About three hundred and eighty thousand kilometres. A long walk!")]),
    ("In view: nobody.\n", []),
)
