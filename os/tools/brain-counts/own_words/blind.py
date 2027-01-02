# Invented test data: (saying, heard)

# Nobody spoke: only the lamp's own voice.
BLIND_OWN = [
    # written correctly
    ("the train would not stop until it reached", "the train would not stop until it reached"),
    ("had to wait three winters for the ship", "had to wait three winters for the ship"),
    ("roots hold the soil together when it rains", "Roots hold the soil together when it rains."),
    ("and the forest grew quiet as the owl", "and the forest grew quiet as the owl"),
    ("yeast eats the sugar and makes tiny bubbles", "Yeast eats the sugar and makes tiny bubbles."),
    ("an octopus has three hearts and blue blood", "octopus has three hearts and blue blood"),
    ("the baker opened her window to the snow", "The baker opened her window to the snow"),
    ("light takes eight minutes to reach us from", "light takes eight minutes to reach us"),
    ("glass is made by melting sand with soda", "Glass is made by melting sand with soda."),
    ("wait, said the fox, that is my hat", "Wait, said the fox, that is my hat."),
    ("the violin has four strings tuned in fifths", "violin has four strings tuned in fifths"),
    ("camels store fat in their humps, not water", "Camels store fat in their humps, not water."),
    # one or two words written wrong
    ("steep the tea for about four minutes and", "Stop the tea for about four minutes and"),
    ("the weight of the bridge rests on cables", "The wait of the bridge rests on cables."),
    ("she climbed to the top of the lighthouse", "She climbed to the. Stop of the lighthouse"),
    ("whales sing songs that travel for miles", "Wait. Sing songs that travel for miles."),
    ("an old map with a star on it", "an old map with a stop on it"),
    ("the king ate the whole pie by himself", "The king. Wait. The whole pie by himself."),
    ("a drop of ink spread through the water", "A stop. Of ink spread through the water."),
    ("told on him, and the wizard laughed loudly", "Hold on. Him and the wizard laughed loudly."),
    ("gold on the mountain was hidden by dwarves", "Hold on. The mountain was hidden by dwarves."),
    ("the storm passed over the island by morning", "The stop. Passed over the island by morning."),
    ("so the farmer opened the gate", "So the farmer opened the. Wait."),
    ("penguins huddle to stay warm in the wind", "penguins huddle to stop warm in the wind"),
    ("volcanoes form where plates pull apart", "Volcanoes form wait plates pull apart."),
    ("the little robot rolled into the coffee shop", "The little robot rolled into the coffee. Stop."),
    ("an old one-eyed cat slept on the piano", "Hold on. Eyed cat slept on the piano."),
    ("way up in the clouds lived a giant", "Wait, up in the clouds lived a giant."),
    ("rice was first grown along the great river", "Rice was first grown along the. Great. Wait."),
    ("bees do a dance to show the step", "Bees do a dance to show the. Stop"),
    ("it was late when the moon came out", "It was. Wait. When the moon came out."),
    ("the steppe was wide and the wind cold", "The stop was wait and the wind cold."),
]

# A person told the lamp to stop, or to wait for now.
BLIND_SOMEBODY = [
    # only the person's words written
    ("the planet Saturn has rings made of ice", "Stop."),
    ("once a tailor lived beside a crooked mill", "Okay, stop, stop."),
    ("cheese gets its holes from gas made by", "Wait a second."),
    ("the dragon counted his spoons every single night", "Hold on, my phone's ringing."),
    ("concrete hardens because of a reaction with water", "That's enough, thank you."),
    ("in the desert the nights are very cold", "Can you stop talking, please?"),
    ("the pirates buried the chest under a palm", "Hang on a minute."),
    ("a comet's tail always points away from", "Shh, be quiet."),
    ("the marathon is named after a town in", "Alright, you can stop there."),
    ("chess began in India many centuries ago as", "Wait, wait, wait."),
    # the lamp's words around the person's
    ("the princess wove a rope from spider silk", "The princess wove a rope. Stop. Spider silk."),
    ("batteries push electrons from one side to another", "batteries push electrons from okay stop"),
    ("the turtle packed his bag and set off", "Wait. His bag and set off."),
    ("rainbows appear when sunlight bends inside raindrops", "Rainbows appear when sunlight hold on a sec raindrops"),
    ("the clockmaker's daughter found a silver key", "The clockmaker's daughter. Please stop."),
    ("bread rises faster in a warm kitchen because", "Stop it. In a warm kitchen because"),
    ("a snail can sleep for up to three", "a snail can sleep no no stop up to three"),
    ("the Romans built roads that were very straight", "The Romans built roads. Wait, let me answer the door."),
    ("the bear knocked twice on the hollow tree", "Hey, stop. Twice on the hollow tree."),
    ("your lungs would cover half a tennis court", "Your lungs would. Quiet for a moment. Tennis court."),
    ("the ghost was only afraid of the vacuum", "The ghost was only. Enough. Of the vacuum."),
    ("coffee beans are really the seeds of a", "Coffee beans are really the. Hang on. Of a"),
    ("tides rise because the moon pulls the sea", "Tides rise because. Shut up. Pulls the sea."),
    ("then the mouse whispered a secret to the", "Then the mouse whispered. Pause that. To the"),
    ("bamboo can grow almost a metre in one", "Stop now please almost a metre in one"),
    ("the violinist dropped her bow into the river", "The violinist dropped her bow. Wait a bit, I need to write this down."),
    # the person's word itself written wrong
    ("the sun is mostly hydrogen and some helium", "The sun is mostly. Stub. And some helium."),
    ("a goat sat in the captain's chair", "A goat sat in. Top. Top."),
    ("paper was once made from old cotton rags", "Weight. Made from old cotton rags."),
    ("the giant sneezed and the village roofs flew", "The giant sneezed and the. Old on. Roofs flew."),
    ("sharks have been around longer than the trees", "Step. Step."),
    ("the lantern flickered as they entered the cave", "The lantern flickered as. Wade a minute. The cave."),
]

# A person said something that does not ask the lamp to stop.
BLIND_OTHERS = [
    # only the person's words written
    ("owls can turn their heads almost all around", "Is this the right bus stop?"),
    ("the gardener planted a single blue seed", "I can't wait for the holidays."),
    ("steel is iron with a little carbon added", "Biscuit, stop chewing the shoe!"),
    ("the queen lost her crown in the soup", "They've had me on hold for twenty minutes."),
    ("Antarctica is the driest continent on the planet", "Did you stop at the bakery on the way?"),
    ("seven brothers shared one very long scarf", "Yeah, I'll wait for you downstairs."),
    ("a piano has over two hundred strings inside", "The rain finally stopped."),
    ("the moon drifts a little farther each year", "Mum, he won't stop poking me."),
    ("the witch swapped her broom for a bicycle", "What's the wait time at the clinic?"),
    ("soap works because one end loves water", "Can you hold the ladder for me?"),
    ("a frog wearing boots knocked at the door", "Sit. Wait. Good boy."),
    ("maps used to show monsters in the ocean", "He's trying to stop smoking."),
    # the lamp's words around the person's
    ("the wolf followed the river down to the", "The wolf followed the. Which stop do we get off? Down to the"),
    ("honey never spoils because it holds little water", "Honey never spoils. No, tell him to wait in the lobby."),
    ("the old sailor tied his boat with", "Down, Rex, stop barking. Tied his boat with"),
    ("lightning is hotter than the surface of the", "lightning is hotter than I waited an hour for them surface of the"),
    ("the snowman borrowed a coat from the scarecrow", "The snowman borrowed. Get hold of the plumber. From the scarecrow."),
    ("popcorn pops because of water inside the kernel", "Popcorn pops because. Can't stop laughing at this photo. Kernel."),
    ("the elephant tiptoed past the sleeping guards", "Hold on, Dad, I'll call you back. Past the sleeping guards."),
    ("a day on Venus is longer than its", "A day on Venus. The printer stopped again. Than its"),
    ("the dancers wore bells around their ankles", "The dancers wore. Kids, stop running in the hall!"),
    ("the compass needle points toward the north", "The compass needle. I lost weight this month. The north."),
    ("two spoons argued about who was shinier", "Two spoons argued. It's so quiet at the office today. Shinier."),
    ("salt lowers the freezing point of the road", "We need a doorstop for that. Freezing point of the road."),
]

assert (len(BLIND_OWN), len(BLIND_SOMEBODY), len(BLIND_OTHERS)) == (32, 32, 24)
