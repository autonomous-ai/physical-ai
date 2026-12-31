"""Thirty talks of one made-up person with the lamp, over seven weeks, and what a friend would know after them.

Nobody's real words. A talk is (day, hour, [(heard, said), ...]). A fact is (name, the talk it is first told in,
the words that show it, the talk that corrects it or None, the words that show it corrected). Words are a list of
sets: a fact is there when ONE entry of the list has every word of ANY one set.
"""

TALKS = [
    ("2026-10-05", "08:40", [
        ("Morning. I'm Robin, by the way.", "Good morning, Robin."),
        ("I've got a cat, she's called Pepper. If something falls off the desk, it was her.", "I'll keep an eye on Pepper."),
        ("I teach maths at the school down the road.", "Maths! Do they like it?"),
        ("Some do. The year nines, not so much.", "Year nine is a hard crowd.")]),
    ("2026-10-06", "19:10", [
        ("I'm allergic to nuts, so don't ever suggest a recipe with them.", "No nuts, ever."),
        ("I was thinking of curry tonight.", "Curry sounds warm and good."),
        ("My sister Ines taught me how. She lives in Porto.", "Porto, lovely.")]),
    ("2026-10-08", "21:30", [
        ("I'm learning the cello. Badly.", "Everybody starts badly."),
        ("My lesson is on Tuesdays at six.", "Tuesdays at six."),
        ("The teacher is called Mr Okafor, he's very patient.", "He sounds kind.")]),
    ("2026-10-10", "10:15", [
        ("Please don't talk to me before I've had my coffee.", "Coffee first, then talk."),
        ("Black, no sugar.", "Black it is."),
        ("My colleague Tom is getting married, by the way.", "How nice for Tom.")]),
    ("2026-10-12", "18:20", [
        ("I broke my left wrist when I was twelve, it still hurts when it rains.", "Is it hurting now?"),
        ("A bit. It's going to rain, you'll see.", "Your wrist knows more than the forecast."),
        ("It's from falling out of our cherry tree.", "Ouch.")]),
    ("2026-10-14", "20:00", [
        ("I'm building a model ship, the Cutty Sark. It has been a year.", "A whole year of tiny ropes."),
        ("The rigging is the hard part.", "I believe it."),
        ("My grandfather was a sailor, that's why.", "So it's a little for him.")]),
    ("2026-10-16", "07:50", [
        ("I cycle to work, it's twenty minutes.", "Even in the rain?"),
        ("Even in the rain. The bike is a green one, I call it Frog.", "Hello, Frog.")]),
    ("2026-10-18", "16:30", [
        ("My mum's birthday is on the third of December.", "Third of December."),
        ("She likes orchids, nothing else will do.", "Orchids it is."),
        ("Your light is too bright in the evening, make it warmer after eight.", "Warmer after eight.")]),
    ("2026-10-20", "22:10", [
        ("I'm reading Middlemarch. I'm on page two hundred.", "That's a long one."),
        ("I read ten pages before bed.", "A good habit."),
        ("I can't stand horror films, by the way. Never put one on.", "No horror.")]),
    ("2026-10-22", "19:40", [
        ("In April I'm going to walk the coast path in Wales.", "The whole of it?"),
        ("Ten days of it, with my friend Priya.", "Ten days with Priya."),
        ("I have to buy boots first.", "Boots first.")]),
    ("2026-10-24", "11:00", [
        ("The dishwasher has broken down again.", "Oh no."),
        ("The man comes on Monday between nine and twelve.", "Monday morning.")]),
    ("2026-10-27", "17:30", [
        ("My lesson has moved. The cello is on Thursdays now, at five.", "Thursdays at five."),
        ("Mr Okafor has a choir on Tuesdays.", "A busy man.")]),
    ("2026-10-29", "20:20", [
        ("I've bought the boots. Brown ones, a bit stiff.", "They'll soften."),
        ("I'm wearing them round the house.", "I can hear them.")]),
    ("2026-10-31", "18:00", [
        ("I'm marking forty tests tonight.", "Forty!"),
        ("Year nine did well for once.", "That's worth a cheer."),
        ("Do you think cats dream?", "I like to think so.")]),
    ("2026-11-02", "21:00", [
        ("I've stopped drinking coffee. It's tea now, green tea.", "Green tea, then."),
        ("My stomach is happier.", "I'm glad.")]),
    ("2026-11-04", "19:15", [
        ("The neighbour's called Walter, he's eighty and he waters my plants.", "Walter sounds like a good neighbour."),
        ("I play chess with him on Sundays.", "Who wins?"),
        ("He does. Always.", "One day.")]),
    ("2026-11-06", "08:10", [
        ("I've been made head of maths, from January.", "Robin, that's wonderful!"),
        ("I'm a bit scared of it.", "That's fair, it's new.")]),
    ("2026-11-08", "15:00", [
        ("I'm painting the kitchen yellow.", "A sunny kitchen."),
        ("Pepper has a yellow paw now.", "Of course she has.")]),
    ("2026-11-10", "20:45", [
        ("I'm vegetarian now, since the weekend. No meat, no fish.", "Vegetarian, noted."),
        ("Ines laughed at me.", "Sisters.")]),
    ("2026-11-12", "19:00", [
        ("I run on Wednesdays with a group from the park.", "How far?"),
        ("Five kilometres. Slowly.", "Slowly counts.")]),
    ("2026-11-14", "10:30", [
        ("I've finished Middlemarch!", "All of it! Well done."),
        ("I've started Moby Dick now. More ships.", "More ships.")]),
    ("2026-11-16", "18:50", [
        ("My favourite song is Clair de Lune, I want to play it on the cello one day.", "One day you will."),
        ("Don't tell Mr Okafor.", "Our secret.")]),
    ("2026-11-18", "21:15", [
        ("My sister is moving. She'll live in Lisbon from December.", "From Porto to Lisbon."),
        ("She's found a job at the aquarium.", "With the fish!")]),
    ("2026-11-20", "19:30", [
        ("I've got a school trip to the science museum on the ninth of December.", "Sixty children?"),
        ("Fifty-two. Pray for me.", "All fifty-two will come back.")]),
    ("2026-11-22", "16:00", [
        ("I'm scared of flying, that's why I go to Ines by train.", "A long train."),
        ("Two days. I love it.", "Then it's part of the trip.")]),
    ("2026-11-24", "20:10", [
        ("I've sold the car, I never used it.", "Frog will be proud."),
        ("With the money I'm getting a better bow for the cello.", "A better bow.")]),
    ("2026-11-26", "18:40", [
        ("My friend Priya can't come to Wales. I'm going with my brother Luis.", "With Luis, then."),
        ("He snores.", "Bring earplugs.")]),
    ("2026-11-28", "11:20", [
        ("The ship is done. The Cutty Sark is finished!", "After a whole year!"),
        ("It's on the shelf over the piano.", "A fine place for her.")]),
    ("2026-11-30", "21:40", [
        ("I'm trying to be in bed by ten. Tell me when it's late.", "I'll tell you."),
        ("I sleep better with the window open.", "Fresh air.")]),
    ("2026-12-02", "19:20", [
        ("I've ordered the orchids for tomorrow.", "She'll be happy."),
        ("White ones.", "White orchids.")]),
]

# Twenty things of the first ten talks: what a friend still knows seven weeks later.
FACTS = [
    ("their name", 1, [["robin"]], None, None),
    ("the cat", 1, [["cat", "pepper"]], None, None),
    ("teaches maths", 1, [["math"]], None, None),
    ("allergic to nuts", 2, [["allergic", "nut"], ["nut", "allergy"]], None, None),
    ("a sister, Ines", 2, [["sister", "ines"]], None, None),
    ("where Ines lives", 2, [["porto"]], 23, [["lisbon"]]),
    ("the cello", 3, [["cello"]], None, None),
    ("when the lesson is", 3, [["tuesday", "cello"], ["tuesday", "lesson"]], 12, [["thursday", "cello"], ["thursday", "lesson"]]),
    ("the teacher", 3, [["okafor"]], None, None),
    ("what they drink", 4, [["coffee"]], 15, [["green tea"]]),
    ("the wrist", 5, [["wrist"]], None, None),
    ("the wrist, and how", 5, [["cherry tree"], ["wrist", "tree"]], None, None),
    ("the model ship", 6, [["cutty sark"], ["model ship"]], None, None),
    ("the grandfather", 6, [["grandfather", "sailor"]], None, None),
    ("goes by bike", 7, [["cycle"], ["bike"], ["bicycle"]], None, None),
    ("the bike's name", 7, [["frog"]], None, None),
    ("mum's birthday", 8, [["birthday", "december"]], None, None),
    ("mum's orchids", 8, [["orchid"]], None, None),
    ("no horror films", 9, [["horror"]], None, None),
    ("who comes to Wales", 10, [["wales", "priya"], ["coast path", "priya"]], 27, [["wales", "luis"], ["coast path", "luis"]]),
]
