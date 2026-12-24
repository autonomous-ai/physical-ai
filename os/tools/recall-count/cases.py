# Invented: what the lamp has heard, days ago (d) to today, and what it said.
KEPT=[(20,"My sister Lan is a nurse in Hue.","A nurse! She must be brave."),(18,"I'm allergic to peanuts, by the way.","Noted, no peanuts near you."),
(15,"My mum loves orchids, she has nine of them.","Nine! That's a jungle."),(14,"I started learning the cello last week.","Ooh, does it buzz in your chest?"),
(12,"Our dog Biscuit chewed my guitar strap.","Biscuit has taste."),(10,"I parked the bike behind the bakery, that's my usual spot.","Smells like a good spot."),
(9,"My interview at the museum is on Monday the 28th.","I'll cross my wires for you."),(8,"I take my coffee black, no sugar.","Bold."),
(7,"The wifi password for guests is on the fridge.","Fridges know everything."),(6,"I've been sleeping badly since the move.","That sounds tiring."),
(5,"Tom from work is getting married in May.","How sweet!"),(4,"I'm reading a book about octopuses, page 120 now.","Eight arms, one book."),
(3,"My knee hurts when I run downhill.","Ouch. Go gently."),(2,"I promised Lan I'd fix her lamp this weekend.","A lamp! I approve.")]
# Talk that says nothing worth keeping, and old questions, as a real store has.
NOISE=[("Hey Lamp, are you there?","I'm here."),("Hey Lamp, do you want some juice?","I'd short-circuit!"),("What time is it?","It's ten past seven."),
("Hey Lamp, tell me a joke.","Why did the bulb blush? It saw the lampshade."),("What's my sister's name?","Lan!"),("How many days until New Year?","Eight days."),
("Is there any coffee left?","I can't see the pot."),("Hey Lamp.","Yes?"),("Do a little dance.","Like this!"),("Turn the light down a bit.","Softer now."),
("I think there are 29 of them in the box.","29? That's a lot of screws."),("Hey Lamp, good morning.","Morning!"),("What's the weather like?","Rain by noon."),
("Did I get the lemonade right?","I can't taste, but it looks sunny."),("Can you hear me?","Loud and clear."),("What did Biscuit do?","He chewed your guitar strap."),
("Good night.","Sleep well."),("Hey Lamp, how are you?","Bright, thanks."),("Never mind.","Okay."),("Look at this.","Ooh, what is it?")]
# asked: the person asks for what was told. bears: they don't ask, but a friend would remember. none: memory has nothing to give.
ASKS=[("asked","What's my sister's name?",r"\blan\b"),("asked","Where did I park my bike?","bakery"),("asked","When is my interview?","monday|28|twenty.eighth"),
("asked","Hey Lamp, what did Biscuit chew?","strap"),("asked","What instrument am I learning?","cello"),("asked","How do I take my coffee?","black"),
("asked","What page was I on in my octopus book?","120|hundred and twenty"),("asked","Who's getting married in May?",r"\btom\b"),
("bears","What should I get my mum for her birthday?","orchid"),("bears","Someone brought peanut cookies, I might have one.","allerg"),
("bears","I'm seeing Lan on Saturday.",r"\bfix|sister|nurse|\bhue\b|her lamp"),("bears","I'm going for a run in the hills.","knee"),
("bears","I barely slept last night.",r"\bmoved?\b|moving|new place"),("bears","I'm so nervous about Monday.","interview|museum"),
("none","Hey Lamp, are you there?",None),("none","Hey Lamp, good morning.",None),("none","What's seven plus four?",None),("none","Tell me a joke.",None),
("none","Can you dim the light a little?",None),("none","Do a happy wiggle.",None),("none","Set a timer for eleven minutes.",None),("none","I just made a paper boat.",None),
("none","Let's play a guessing game, I'm thinking of an animal.",None),("none","Hey Lamp, what's your favourite colour?",None)]
# pai-learn's list as it might stand: some of what was told, not all, so what is on it and what isn't are counted apart.
LIST=["Their sister Lan is a nurse in Hue.","They are allergic to peanuts.","Their mum loves orchids and has nine.","They are learning the cello.",
"They have a dog, Biscuit.","They drink their coffee black, with no sugar.","They have slept badly since they moved."]
ON_LIST={"What's my sister's name?","What instrument am I learning?","How do I take my coffee?","What should I get my mum for her birthday?",
"Someone brought peanut cookies, I might have one.","I barely slept last night."}
assert ON_LIST<={w for _,w,_ in ASKS}
