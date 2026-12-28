#!/usr/bin/env python3
"""The list for row MiniLM, "finds what you meant, also when you say it in other words": make.py OUT.json. All of it made up; nobody of ours is in it.

Written on 29 Dec 2026 before the model had been asked anything, and sealed by its sum. Four kinds:
- `words`: the question shares no telling word with what was kept.
- `names`: somebody or some place by name, among others of whom the same sort of thing is kept.
- `old`: the same kinds of question, but the line lies among 5,000 others instead of 300.
- `language`: asked in German or Vietnamese about what was kept in English, and both in one of those."""
import hashlib, itertools, json, random, sys  # noqa: E401

WORDS = [
 ("I'm allergic to peanuts.", "Is there any food I must not eat?"),
 ("I can't stand the smell of lilies.", "Which flowers should nobody buy me?"),
 ("My back hurts when I sit for too long.", "What bothers me at my desk?"),
 ("I gave up smoking in March.", "Which bad habit did I quit?"),
 ("I drink my coffee without sugar.", "How do I take my espresso?"),
 ("The spare key is under the blue flower pot.", "How do I get in if I'm locked out?"),
 ("My car is in the repair shop until Thursday.", "When can I drive again?"),
 ("I'm saving money for a trip to Iceland.", "What am I putting cash aside for?"),
 ("I play the cello on Sunday evenings.", "Which instrument do I practise?"),
 ("The landlord raised our rent by ten percent.", "Did our apartment get more expensive?"),
 ("I'm afraid of heights.", "Would I enjoy a glass bridge?"),
 ("Our cat sleeps in the laundry basket.", "Where does the pet like to nap?"),
 ("I failed my driving test twice.", "How did it go with getting my licence?"),
 ("I want to learn how to bake sourdough.", "Which kitchen skill do I wish I had?"),
 ("The doctor told me to cut down on salt.", "What did they advise me at the clinic?"),
 ("I work the night shift every second week.", "When am I awake while others sleep?"),
 ("My phone screen cracked yesterday.", "What did I break?"),
 ("I'd rather read on paper than on a screen.", "Do I prefer printed books or e-books?"),
 ("We're getting married in September.", "When is the wedding?"),
 ("I grew up on a farm.", "What was my childhood like?"),
 ("I always forget to water the plants.", "What do I need to be reminded of around the house?"),
 ("The meeting with the investors went badly.", "How was the talk with the people who give us money?"),
 ("I run ten kilometres before breakfast.", "What do I do for fitness?"),
 ("I don't eat meat.", "Am I a vegetarian?"),
 ("My laptop battery lasts only an hour.", "Why do I always need a power socket?"),
 ("I'm colour-blind, red and green look the same.", "Is something wrong with my eyesight?"),
 ("I lost my wallet at the airport.", "What went missing on my journey?"),
 ("The neighbours complain about my drums.", "Who is annoyed by the noise I make?"),
 ("I'm writing a novel about a lighthouse keeper.", "What is my book about?"),
 ("I get headaches from bright light.", "Why should the lamp be dim?"),
]
NAMES = [
 ("Marta is my sister, she lives in Lisbon.", "Where does Marta live?"),
 ("Piotr is my brother, he lives in Gdansk.", "Where is Piotr's home?"),
 ("Oskar broke his arm on the ski slope.", "What happened to Oskar?"),
 ("Yuki teaches chemistry at the high school.", "What is Yuki's job?"),
 ("Helena is learning to fly a small plane.", "What is Helena up to in her free time?"),
 ("Tariq owes me fifty euros.", "Who still has to pay me back?"),
 ("Bruno doesn't like surprises.", "Should we throw Bruno a surprise party?"),
 ("Ines is expecting a baby in May.", "Who is pregnant?"),
 ("Wen is my new boss, she started on Monday.", "Who do I report to now?"),
 ("Dmitri moved to Montreal last summer.", "Which friend went to Canada?"),
 ("Farah gave me the green scarf.", "Who was the scarf from?"),
 ("Luca is afraid of dogs.", "Who shouldn't meet our dog?"),
 ("Nadia recommended the noodle place on Elm Street.", "Who told me about that restaurant?"),
 ("Henrik plays goalkeeper for the village team.", "What position does Henrik play?"),
 ("Sofia and I went to university together.", "How do I know Sofia?"),
 ("Kofi is allergic to cats.", "Who can't visit because of the kitten?"),
 ("Amara's birthday is the third of June.", "When was Amara born?"),
 ("Theo is my godson, he is seven.", "How old is Theo?"),
 ("Ravi repairs old radios.", "Who could fix my grandfather's receiver?"),
 ("Clara broke up with Jonas in autumn.", "Is Clara still with Jonas?"),
 ("Mei runs the bookshop on the corner.", "Who sells novels near here?"),
 ("Pavel can't hear on his left ear.", "On which side should I sit when I talk to Pavel?"),
 ("Greta is my mother-in-law.", "How am I related to Greta?"),
 ("Samir lent me his drill.", "Whose tool do I have to give back?"),
 ("Joana never answers her phone.", "How is it best not to try to reach Joana?"),
 ("Elias wants to become a pilot.", "What does Elias dream of?"),
 ("Rukmini cooked for us on Saturday.", "At whose place did we have dinner?"),
 ("Viktor snores terribly.", "Why would I not share a room with Viktor?"),
 ("Agnes turned eighty last week.", "Whose big birthday was it?"),
 ("Noah is saving up for a bicycle.", "What could we give Noah money for?"),
]
OLD = [
 ("We buried our dog under the apple tree.", "Where is the grave of our pet?"),
 ("I had my tonsils out when I was nine.", "Which operation did I have as a child?"),
 ("My first job was in a bakery.", "How did I earn my first money?"),
 ("I proposed to her on the ferry to Capri.", "Where did I ask her to marry me?"),
 ("The basement flooded in the big storm.", "When did we have water in the cellar?"),
 ("I met my best friend in a dance class.", "How did I get to know my closest friend?"),
 ("Grandpa was a watchmaker.", "What did my grandfather do for a living?"),
 ("I once got stuck in a lift for three hours.", "Why do I take the stairs?"),
 ("We painted the kitchen yellow and regretted it.", "Which colour was a mistake at home?"),
 ("I won a spelling contest in school.", "What prize did I get as a kid?"),
 ("The boiler was replaced in the winter before last.", "How old is our heating?"),
 ("I sold my motorbike to pay for the wedding.", "What did I give up to afford the ceremony?"),
 ("My passport expires next autumn.", "Until when can I travel abroad?"),
 ("I hid her present in the piano bench.", "Where did I put the gift?"),
 ("We ate the best soup of our lives in Hanoi.", "Where did we have that great pho?"),
 ("I promised to take the kids to the planetarium.", "What have I told the children we'd do?"),
 ("The blue suitcase has a broken wheel.", "Which luggage shouldn't I pack?"),
 ("I was seasick the whole way to Corsica.", "Do I tolerate boats well?"),
 ("My grandmother's soup recipe is in the red notebook.", "Where is the family recipe written down?"),
 ("I quit the choir because of the conductor.", "Why did I stop singing?"),
]
LANGUAGE = [
 ("I'm allergic to penicillin.", "Welches Medikament darf ich nicht nehmen?"),
 ("My brother is a firefighter.", "Was macht mein Bruder beruflich?"),
 ("The garage code is written behind the mirror.", "Wo finde ich den Code für die Garage?"),
 ("I'm going to the dentist on Friday.", "Wann habe ich einen Zahnarzttermin?"),
 ("I prefer tea to coffee.", "Was trinke ich lieber, Tee oder Kaffee?"),
 ("My wife's favourite flowers are tulips.", "Welche Blumen mag meine Frau am liebsten?"),
 ("I want to visit my uncle in Chile.", "Wen möchte ich in Südamerika besuchen?"),
 ("I'm left-handed.", "Mit welcher Hand schreibe ich?"),
 ("Our train leaves at a quarter past six.", "Wann fährt unser Zug?"),
 ("I broke my glasses.", "Was ist mir kaputtgegangen?"),
 ("My daughter swims twice a week.", "Con gái tôi tập môn thể thao gì?"),
 ("I don't like spicy food.", "Tôi có ăn được cay không?"),
 ("My mother lives in Hue.", "Mẹ tôi sống ở đâu?"),
 ("I start work at seven.", "Mấy giờ tôi bắt đầu làm việc?"),
 ("The rent is due on the first of the month.", "Khi nào tôi phải trả tiền nhà?"),
 ("Ich habe Angst vor Spinnen.", "Vor welchen Tieren fürchte ich mich?"),
 ("Mein Fahrrad steht im Keller.", "Wo ist mein Rad?"),
 ("Wir fahren im Juli an die Ostsee.", "Wohin geht der Sommerurlaub?"),
 ("Tôi bị dị ứng với tôm.", "Tôi không được ăn hải sản gì?"),
 ("Em trai tôi học ngành y.", "Em tôi muốn trở thành bác sĩ phải không?"),
]
# What lies around them: the same sort of thing, of others and of other things.
WHO = "Anton Birgit Carlos Dalia Emil Freya Gustav Hanna Igor Julia Karim Lena Milan Nora Otto Paula Quentin Rosa Stefan Tilda Uwe Vera Walter Xenia Yannis Zoe".split()
DOES = ["likes long walks by the river", "is looking for a new flat", "bought a second-hand sofa", "collects old postcards", "has a cold again", "works at the post office",
        "is good at chess", "sings under the shower", "goes to bed early", "wants to learn Spanish", "has two children", "took the late train home", "is painting the fence",
        "doesn't like mushrooms", "came back from Vienna", "has a new haircut", "is on a diet", "lost at cards", "forgot the umbrella", "is reading a thick history book",
        "waters the tomatoes every evening", "had a long day at the office", "is moving to another department", "cooks for the whole family on Saturdays", "sold the old camera"]
MINE = ["I bought {} at the market.", "I have to return {} to the shop.", "I put {} on the shelf in the hall.", "I'd like to have {} one day.", "I was looking for {} all morning.",
        "Somebody left {} in the kitchen.", "I ordered {} last week.", "I gave {} away.", "I repaired {} myself.", "I still need {} for the weekend."]
THINGS = ["a lamp", "a wool blanket", "the garden hose", "a box of nails", "a jar of honey", "the tent", "two tickets", "a mirror", "a new kettle", "the ladder", "a chess set", "some candles",
          "a road map", "the toolbox", "a raincoat", "a bag of rice", "the old globe", "a pair of boots", "a calendar", "the sewing machine"]
WHEN = ["", " Yesterday.", " It was a Tuesday.", " That was in spring.", " It took all day.", " I laughed about it.", " It was raining.", " I was in a hurry."]


def around(many, draw):
    lines = [f"{who} {does}.{when}" for who, does, when in itertools.product(WHO, DOES, WHEN)] + [
        one.format(thing) + when for one, thing, when in itertools.product(MINE, THINGS, WHEN)]
    draw.shuffle(lines)
    return lines[:many]


def main():
    draw = random.Random(20261229)
    small, large = around(300, draw), around(5000, draw)
    kept = {"words": [k for k, _ in WORDS], "names": [k for k, _ in NAMES], "old": [k for k, _ in OLD], "language": [k for k, _ in LANGUAGE]}
    asks = [dict(kind=kind, right=right, ask=ask) for kind, rows in (("words", WORDS), ("names", NAMES), ("old", OLD), ("language", LANGUAGE)) for right, ask in rows]
    # Each question also has all that was kept for the other kinds around it.
    everything = [line for lines in kept.values() for line in lines]
    out = json.dumps({"small": everything + small, "large": everything + large, "asks": asks}, ensure_ascii=False, indent=0)
    open(sys.argv[1], "w").write(out)
    print(len(asks), "questions;", len(everything) + 300, "and", len(everything) + 5000, "lines;", hashlib.sha256(out.encode()).hexdigest())


if __name__ == "__main__":
    main()
