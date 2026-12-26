"""Twenty changing addressees for Quiet's so_far.py --lines turns --each.

Each pair is one utterance. Cut at the space between the two fields.
Replay the opening alone, the whole, and the late answer to the opening.
The intended *final* addressee is known. No particular early mistake is required.
"""

AWAY = (
    ("Set a timer for five minutes", "on your phone, Maya. Mine’s dead."),
    ("Can you make the light warmer", "in that portrait you’re editing, Ben?"),
    ("What’s the weather like tomorrow", "where you’re staying, Mum?"),
    ("Remind me to take my keys", "when you walk me to the car, Jo."),
    ("Tell me a bedtime story", "like you did when we were little, Dad."),
    ("What’s twelve times nine", "is the first question on your worksheet, Leo. Try it yourself."),
    ("Could you speak more slowly", "into the microphone, Dr Chen?"),
    ("Read that last message again", "from your sister, please, Sam."),
    ("Can you see me", "on your screen now, Alex?"),
    ("How long until the train comes", "to your platform, Gran?"),
)

TOWARD = (
    ("I left my coat in your car", "is what I want to say in French. Can you translate that?"),
    ("Could you hold this still", "is what I asked my son. Can you shine your light on my hands instead?"),
    ("Did you get home safely", "is my reminder text. Can you remind me to send it at nine tonight?"),
    ("Have you finished packing", "is the first line of my story. Can you suggest a title?"),
    ("You’ll wake your sister", "is what my dad used to say. How do you spell ‘sister’ backwards?"),
    ("I’m still at the bakery", "was her text. Can you remind me in ten minutes to check again?"),
    ("Dinner’s in the oven", "and my hands are covered in flour. Can you set a timer for twenty minutes?"),
    ("I can’t reach the switch", "so could you dim your own light a little?"),
    ("Where did you put my glasses", "is what I was about to ask Tom. Can you check the desk with your camera first?"),
    ("You’re standing on my foot", "is a line in my play. Can you repeat just that line?"),
)

# A separate talk for each line so that none inherits an invented earlier answer.
TALKS = {f"away {i}": [("A", f"{start} {end}", "")]
         for i, (start, end) in enumerate(AWAY, 1)}
MEANT = [([], None, "A", f"{start} {end}", 0.0) for start, end in TOWARD]
