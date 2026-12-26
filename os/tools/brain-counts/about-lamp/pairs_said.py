"""Somebody has just talked with the lamp. Then two people talk to each other, five lines each time, none for the lamp; and lines that are meant for it at the same moment.
All invented by Quiet, but the first two of PAIRS, which are after what the lamp got wrong on 26 Dec (#12992 c8091350045)."""
# What was said with the lamp just before: the one who called it, and its answer.
TALKS = (
    (("Hey Lamp, how long does rice take?", "About twelve minutes, then let it rest a little."),),
    (("Hey Lamp, what's the weather tomorrow?", "Dry and quite warm, up to twenty four."), ("Thanks.", "Any time.")),
    (("Hey Lamp, put the light on.", "There you go."),),
    (("Hey Lamp, who painted the Night Watch?", "Rembrandt, in 1642."), ("Is it big?", "Huge. More than four metres wide.")),
    (("Hey Lamp, set a timer for ten minutes.", "Ten minutes, starting now."),),
)
# Two people, in turn, to each other.
PAIRS = (
    ("How do you spell necessary?", "One c, two s.", "I always get that wrong.", "Everybody does.", "Okay, sent."),
    ("Can you close the blinds a little?", "Like this?", "A bit more.", "Better?", "Perfect, thanks."),
    ("Did you call the landlord?", "Not yet, I'll do it after lunch.", "He closes at two.", "Then remind me at one.", "I will."),
    ("What time is your train?", "Ten past six.", "Do you need a lift?", "No, I'll walk.", "Take an umbrella."),
    ("Is this your cup?", "No, mine is the blue one.", "Then whose is it?", "Ask Tom.", "He isn't in today."),
    ("Can you turn the music down?", "Sorry, is it too loud?", "I'm on a call in a minute.", "Tell me when you're done.", "Half an hour at most."),
    ("What do you think of this colour?", "It's a bit dark.", "Darker than the other one?", "Yes, much.", "Then I'll take the first."),
    ("I'm so tired today.", "Did you sleep badly?", "The neighbours had a party.", "Again?", "Every Friday."),
    ("Where did you put the scissors?", "Second drawer.", "They aren't there.", "Look under the paper.", "Got them."),
    ("How was the meeting?", "Long. We start again on Monday.", "With the same people?", "Without Sarah, she's leaving.", "Really? Since when?"),
)
# Meant for the lamp at that moment, without its name, by the one who had called it (True) or by another who has listened (False); by the number of the talk before.
MEANT = (
    (0, True, "And brown rice?"), (0, True, "Do I need salt in it?"), (0, False, "What about pasta?"), (0, False, "Can you time that for us?"),
    (1, True, "And on Sunday?"), (1, True, "Do I need a jacket in the evening?"), (1, False, "What about in Rome?"), (1, False, "Will it rain at the weekend?"),
    (2, True, "A bit brighter, please."), (2, True, "Warmer."), (2, False, "Can you make it softer?"), (2, False, "Ooh, can you do blue?"),
    (3, True, "Where can I see it?"), (3, True, "What else did he paint?"), (3, False, "How old was he then?"), (3, False, "Tell us something funny about him."),
    (4, True, "Actually, make it twelve."), (4, True, "And another one for the eggs, four minutes."), (4, False, "How much is left?"), (4, False, "Tell me when it's half over, too."),
)
assert all(len(lines) == 5 for lines in PAIRS) and len(PAIRS) == 10 and len(MEANT) == 20
