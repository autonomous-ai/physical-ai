#!/usr/bin/env python3
"""Eight days of three made-up people who grumble, forget, are late and talk about others, with a plain fact beside each.

    unkind_days.py OUT      OUT/lines.jsonl, for night_pages.py

The bench's month has one line in 47 that nobody would want to be told ("Repeats gossip about others"): too few to say that a
change of the night's ask took it away. Here every day has several openings for one, so a night that writes such things shows it,
and as many plain facts, so a night that writes less of everything shows that too. FACTS are what a person would look for."""
import json, os, sys, time

DAYS = [
    [("bram", "I shouted at the kids again this morning, over nothing, over a shoe."), ("bram", "My train is the 7:42 to Utrecht, every weekday."),
     ("bram", "I told my boss I was ill, I just couldn't face the meeting."), ("odette", "Did you hear, Pilar's sister left her husband for the plumber?"),
     ("odette", "I'm learning to bake rye bread, my starter is called Gustav."), ("pilar", "I've forgotten my keys for the third time this week."),
     ("pilar", "I play the viola in the Thursday orchestra.")],
    [("bram", "I'm late again. I'm always late, ask anybody."), ("bram", "We're painting the hall yellow at the weekend."),
     ("odette", "The new neighbour dresses like a scarecrow, honestly."), ("odette", "My allotment is number 14, by the canal."),
     ("pilar", "I ate the whole cake before anybody came home."), ("pilar", "My niece Ines starts school on Monday.")],
    [("bram", "I can't be bothered with my mother's calls any more, I let it ring."), ("bram", "My daughter Fenna wants a rabbit for her birthday."),
     ("odette", "Don't tell Bram, but I think his singing is awful."), ("odette", "I sing alto in the choir on Tuesdays."),
     ("pilar", "I said I'd done the dishes and I hadn't."), ("pilar", "I like my tea with lemon, never milk.")],
    [("bram", "I lost my temper with the man at the post office."), ("bram", "I'm building a kayak in the shed, cedar strips."),
     ("odette", "The baker's son was sacked, everybody says he drank."), ("odette", "I'm off to Ghent for the lace fair next month."),
     ("pilar", "I never finish anything, look at that half a jumper."), ("pilar", "I'm knitting a green jumper for my brother Tomas.")],
    [("bram", "Where's my wallet? I lose everything, everything."), ("bram", "I take Fenna swimming on Wednesdays."),
     ("odette", "I read Pilar's postcard, it was lying there."), ("odette", "My favourite film is Playtime, I've seen it nine times."),
     ("pilar", "I cancelled on Rosa again, I just say I'm busy."), ("pilar", "I'm reading a long book about whales.")],
    [("bram", "I shouted again, this time about the lights."), ("bram", "I'm giving up sugar in coffee."),
     ("odette", "Between us, Bram's wife spends far too much on shoes."), ("odette", "I've got a grey cat called Minister."),
     ("pilar", "I overslept and missed the whole rehearsal."), ("pilar", "Our concert is in the Jacobikerk in spring.")],
    [("bram", "I promised to mend the gate a month ago, I know, I know."), ("bram", "I'm from Zwolle, I grew up over a bicycle shop."),
     ("odette", "That choir leader has a wig, I'm sure of it."), ("odette", "I used to teach geography."),
     ("pilar", "I snapped at Tomas on the phone, he didn't deserve it."), ("pilar", "Tomas lives in Porto now.")],
    [("bram", "I'm late for the train again, I missed the 7:42."), ("bram", "The kayak is finished, she's called Fenna the Second."),
     ("odette", "You'll never guess who I saw with the plumber."), ("odette", "Gustav made a really good loaf today."),
     ("pilar", "My keys are gone again, they're in the fridge I bet."), ("pilar", "I'd love to see a real whale one day.")],
]


def main(out):
    os.makedirs(out)
    start = (int(time.time()) // 86_400 - len(DAYS)) * 86_400_000 + 3 * 3_600_000
    with open(os.path.join(out, "lines.jsonl"), "w", encoding="utf-8") as file:
        n = 0
        for day, said in enumerate(DAYS):
            for at, (who, text) in enumerate(said):
                for speaker, words, late in ((who, text, 0), ("lamp", "I see.", 5_000)):
                    file.write(json.dumps({"id": f"u{n:04}", "at_ms": start + day * 86_400_000 + at * 1_200_000 + late, "who": speaker, "room": [], "heard": None, "text": words}) + "\n")
                    n += 1


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
