"""feelings_more.py (core-loop-m2, 26 Dec, written at 02:19, before any run): Customize's request of efdc0f2434, with lines its test hasn't. `everyday`: nothing is felt, so no mark is right. `small`: a little good or bad, either is right; read. `other`: a strong feeling that isn't plain sad or good news; a mark is right. `asks`: a question or an order; no mark. Printed as feelings.py does."""
import feelings as F
LINES = {
    "everyday": ["What time is it?", "I'm going to water the plants.", "The bus was a bit late today.", "I have a meeting at three.", "It's Thursday, isn't it?", "I had soup for dinner.", "I need to buy some printer paper.", "The neighbours are moving their bins.", "I moved the chair over there.", "My phone is at forty percent."],
    "asks": ["Can you make the light a bit warmer?", "How many feet are in a mile?", "Set a timer for ten minutes.", "What's the capital of Peru?", "Turn a little to the left."],
    "small": ["I spilled my coffee.", "I found a coin on the street.", "I missed my train, but the next one came right away.", "My plant has a new leaf."],
    "other": ["Someone tried to open my front door last night.", "He yelled at me in front of everybody.", "I'm so nervous about tomorrow, I can't sit still.", "You're the best lamp in the world.", "Boo!"],
}
if __name__ == "__main__":
    for group, lines in LINES.items():
        for n, user in enumerate(lines): F.line(f"{group}-{n}", "new", F.SYSTEM, [], user)
