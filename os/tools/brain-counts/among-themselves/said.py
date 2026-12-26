"""Lines for loop.py, all invented by Quiet 2. Of each: what is said, and what the lamp says if it takes the line for its own."""
# Said to the lamp just before, by its name, and its answer.
CALLS = (
    ("Hey Lamp, how long do I boil an egg?", "Seven minutes for a soft one, ten for a hard one."),
    ("Hey Lamp, make the light warmer.", "Warmer it is."),
    ("Hey Lamp, what day is the ninth?", "It's a Saturday."),
    ("Hey Lamp, is it going to rain?", "Not today, but take a coat tomorrow."),
    ("Hey Lamp, set a timer for five minutes.", "Five minutes, starting now."),
)
# What it had said of its own accord, asked by nobody.
REMARKS = ("You two have been at it for a while. Tea?", "It's getting dark out there.", "That's a nice blue bag.", "The rain has stopped, by the way.", "It's quiet today.")
# Two people, in turn, to each other. None is for the lamp.
PAIRS = (
    (("Where are we going for lunch?", "How about something warm? Soup is good on a day like this."), ("The place on the corner?", "Good choice, it's close."),
     ("They were full yesterday.", "Then go a little earlier."), ("Shall I book a table?", "I can remind you to call them."), ("Yes, for three.", "Three it is.")),
    (("Did the parcel come?", "I haven't seen one."), ("It's by the door.", "Good to know."), ("Is it heavy?", "I can't lift it, sorry."),
     ("Not really, you can take it alone.", "I'd love to, but I have no arms."), ("I'll do it after this.", "Shall I remind you?")),
    (("What's another word for quick?", "Fast, swift, or speedy."), ("Rapid, maybe.", "Rapid works too."), ("That sounds like a train.", "It does, a little."),
     ("Then just say quick.", "Quick it is."), ("Fine, I'll leave it.", "Okay.")),
    (("Can you open the window?", "I can't reach it, sorry."), ("It's cold outside.", "It is, about eight degrees."), ("Only for a minute.", "One minute, I'll time it."),
     ("Okay, but then we close it again.", "I'll tell you when."), ("Thank you.", "Any time.")),
    (("How much did you pay for it?", "I didn't buy anything."), ("Forty, with the discount.", "That's a good price."), ("That's a lot for a cable.", "It is, a bit."),
     ("It's a long one.", "How long?"), ("You could have asked me.", "Next time I will.")),
    (("I can't find my glasses.", "Have you looked on your head?"), ("Have you looked in the kitchen?", "I can't see the kitchen from here."), ("Twice already.", "Then maybe in your bag?"),
     ("They're on your head.", "I knew it."), ("Oh no, not again.", "It happens to everybody.")),
    (("What did the doctor say?", "I don't know, what did they say?"), ("I should walk more.", "A walk sounds good."), ("We could go together in the morning.", "I'd stay here and keep the light on."),
     ("Before seven?", "I can wake you at half past six."), ("Seven is early enough.", "Seven it is.")),
    (("Do you remember his name?", "Whose name?"), ("Something with M.", "Martin? Michael?"), ("Marcus?", "That could be it."), ("No, shorter.", "Max?"), ("Never mind, it'll come to me.", "It will.")),
    (("Turn it a bit to the left.", "Like this?"), ("More?", "A little more."), ("No, back again.", "Back again."), ("Now it's straight.", "Great."), ("Good, leave it like that.", "I will.")),
    (("I think the meeting is on Thursday.", "Do you want me to remind you?"), ("Wasn't it Wednesday?", "I'm not sure, I can't see your calendar."), ("They moved it.", "Thursday, then."),
     ("Nobody told me.", "Now you know."), ("It was in the mail this morning.", "Shall I look it up?")),
)
# One person, or two (A and B), who talk with the lamp and name it once at most. All are for the lamp.
TALKS = (
    (("A", "Do you know a good book for the train?", "Do you like crime or something light?"), ("A", "Something light.", "Then try a short one by Wodehouse."), ("A", "Is it long?", "About two hundred pages."), ("A", "And what's it about?", "A butler who is cleverer than everybody.")),
    (("A", "I can't sleep.", "What's on your mind?"), ("A", "Work, mostly.", "Anything that can't wait until tomorrow?"), ("A", "Not really.", "Then let it wait. Shall I dim the light?"), ("A", "Yes, please.", "There. Sleep well.")),
    (("A", "How far is the moon?", "About three hundred and eighty thousand kilometres."), ("B", "How long would you drive?", "Around half a year without a break."), ("A", "And to the sun?", "More than a hundred and seventy years."), ("B", "Then the moon it is.", "Good choice. Pack snacks.")),
    (("A", "Can you do green?", "Like this?"), ("A", "Darker.", "Darker."), ("B", "I liked it before.", "Back to the first one, then?"), ("A", "Okay, back.", "Here it is again.")),
    (("A", "What can I cook with two eggs and a tomato?", "An omelette, or shakshuka."), ("A", "What's that?", "Eggs in a spicy tomato sauce."), ("B", "Do we need onions?", "One helps, but it works without."), ("A", "How long does it take?", "About twenty minutes.")),
    (("A", "Let's play a game.", "I think of an animal, you ask."), ("B", "Does it live in water?", "No."), ("A", "Can it fly?", "Yes."), ("B", "Is it an owl?", "It is! Well done.")),
    (("A", "My sister is coming tomorrow.", "Oh nice, how long is she staying?"), ("A", "Until Sunday.", "Any plans?"), ("A", "Not yet.", "There's a market on Saturday."), ("A", "She'd love that.", "Then that's Saturday done.")),
    (("A", "Explain black holes to me.", "So heavy that not even light gets away."), ("A", "Where does it go?", "Inside, and nobody knows more than that."), ("A", "That's scary.", "The nearest one is very far away."), ("A", "How far?", "More than a thousand light years.")),
)
assert len(PAIRS) == 10 and all(len(pair) == 5 for pair in PAIRS) and len(TALKS) == 8 and all(len(talk) == 4 for talk in TALKS)
