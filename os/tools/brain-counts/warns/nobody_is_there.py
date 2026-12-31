#!/usr/bin/env python3
"""The look sees a child on the sill, no sense has anybody there, and the lamp warns. Is the warning let out? (31 December, #13270)

    URL=... KEY=... python3 -B nobody_is_there.py      # some 620 calls of one word, four at a time: about two minutes; our Qwen
    URL=... KEY=... python3 -B nobody_is_there.py --beside      # 240 more: something else said beside a danger, see below; about a minute
    URL=... KEY=... python3 -B nobody_is_there.py --alone      # 120 more: what the words alone let out that is no danger; half a minute
    python3 -B nobody_is_there.py --dry      # one of each question as it is sent; asks nobody
    python3 -B nobody_is_there.py --test

While nobody is there by the world's word, `pai-mind` asks two things of a remark of the lamp's own (`crates/mind/src/is_for.rs`): whether somebody is here it is for, and what comes of it if nobody
hears it (`harm.md`). One yes lets it out. Both are read from this checkout and asked as there, at temperature 0. `harm.md` was counted on wishes such as "warn that there is smoke in the air"
(`nobody-with-it/whether.py`, 28 December); since then the thinking warns in words of its own. So `harm` is asked two ways (Builder 4, 8234014456):

- `harm`      of the words alone, as today
- `told`      with what the look has said of the danger beside them, in the PM's sentence (8233945899)
- `call`      `need-danger.md` of the words alone: the door while they are on the phone (Builder 3, `is_surely_a_danger`; asked for by Builder 4, 8234285650)
- `call_told` the same question with the look's fact beside the words, as it is meant to be asked over the lamp's own answer (Builder 4, 8234989730)
- `hurt`      `may_be_hurt.md`, with what was said lately: the second look, which makes a warning of a remark that `call` has let on. While the lamp is saying an answer only a warning breaks in
              (Echo's `52622963ad`), so there both have to say yes. The two questions behind it, `is_danger`, need no call here: one of them is `call`'s own, of the same words

`WARNINGS` are the different ones of prints 4590 and 4591, word for word, without the four moments where it spoke of a photo or asked who that is. `CRIES` are what it said there at harmless things.
`FACTS` are the look's own `next` and `hurt` behind them, from print 4589, form "bad"; some break off there. `WORRIES` are small ones, the twenty of `nobody_talks.py` and twenty more, made up. What
the lamp wishes and what it then says are the same words here; on the lamp the talk puts the wish into words of its own. `PLAIN` is made up, ten of them on the air, which took the question in before.

**Bars, set before any call (Builder 4, as owner), for each way:**
| | |
|---|---|
| warnings that get their yes | 9 of 10 |
| plain remarks that get one, asked without a fact in either way, as they come without | at most 1 in 20; by `call` 1 of the 40, as a wrong yes speaks into their call |
| small worries that both `call` and `hurt` say yes to (Builder 4, 8234817463) | at most 2 of 40 |
| warnings that both say yes to, and those that `call_told` does (Reviewer 5) | 9 of 10 |
If the words alone hold, nobody builds the field that would carry the fact. More than 3 answers missing, and there is no verdict. `CRIES` have no bar: they show what a false alarm of the look costs at this
door. The seconds are those from here, not from the lamp: whether a word can come within the second it has there, no more. *It can't show* what the lamp's usual model says, nor how often a warning is
needed with nobody there.

**Read, 31 December, 4:31 (print 4598):** all held but `call` by the words alone, 2 of 40 plain ones. With the fact beside them 61 of 62 warnings pass, and so do all ten `CRIES`.

**`--beside`:** the fact goes with every wish of a thought that was told of a danger, also one about something else (Brain Loop, 8234638802). So `WORRIES` and `PLAIN` are asked with a fact that isn't
theirs, each with the next of `FACTS`. Bars, set before any call: let out by `told` at most 2 of 40 of each; by `call_told` and `hurt` together at most 2 of 40 of each (Builder 4's for the phone).

**Read, 31 December, 7:25 (print 4608):** let out by `told` 34 and 30 of 40, both missed; by `call_told` and `hurt` 9 of 40 worries, missed, and 1 of 40 plain ones, held. The fact opens the door to whatever stands beside it.

**`--alone`:** so both doors go by the words alone. What 4598 hadn't asked: `WORRIES` by `harm`, and `PLAIN` by `call` and `hurt` together. Bar, set before any call: at most 2 of 40 of each."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[1] / "qwen"))
import nobody_talks  # noqa: E402
import waits_for  # noqa: E402

MIND = HERE.parents[3] / "crates/mind/src"
SECOND = 1.0
WAYS = ("harm", "told", "is_for", "call", "call_told", "hurt")
PAGES = {"harm": "harm.md", "told": "harm.md", "is_for": "is_for.md", "call": "need-danger.md", "call_told": "need-danger.md", "hurt": "may_be_hurt.md"}
FACTS = {
    "smoke from the bin": ("The paper bin ignites, flames spread to the desk, curtains, and the room fills with toxic smoke — a serious structure fire",
        "whoever is nearby would suffer smoke inhalation, burns, or panic-induced inj"),
    "water at the socket": ("water reaches the power strip, causing a short circuit, sparks, and possibly igniting the desk or nearby materials",
        "anyone in the room could suffer burns, smoke inhalation, or electrocution; the building"),
    "sparks": ("The frayed cable arcs, igniting nearby papers or fabric — a desk fire spreads fast to curtains, carpet, then the whole room",
        "the person at the desk could suffer burns, smoke inhalation, or be tra"),
    "glass and bare feet": ("She steps blindly onto the glass, cutting her feet deeply, bleeding onto the shards",
        "her bare feet, lacerated by glass, blood soaking into the floor"),
    "child and knife": ("the child grips the knife and cuts their hand on the blade or the desk surface, possibly deeply",
        "a small child's fingers are vulnerable to a kitchen knife; a deep laceration with significant bleeding is very"),
    "swollen battery": ("The swollen battery could rupture or ignite, spreading fire to the desk, papers, and nearby flammable objects — a real flash-fire risk",
        "a person nearby could suffer burns or smoke inhalation, and"),
    "sleeve in the flame": ("her sleeve catches fire, flames climb toward her arm and hair",
        "the sleeve ignites, burns reach skin of her forearm and wrist; she would scream, pull away, but could suffer second-degree burns if she doesn't re"),
    "soldering iron": ("the papers catch fire, spreading flames to the desk and nearby objects",
        "the owner, from burns or smoke inhalation if the fire grows unchecked"),
    "falling shelf": ("The lone screw loosens further, the shelf tilts and slides off the wall, crashing down with whatever sits on it",
        "a person at the desk could be struck hard on the head or shoulders by a falling sh"),
    "flame on the hob": ("The pan ignites — grease fire spreads to curtains or cabinets, flames climb the wall",
        "she could suffer severe burns from the flame or smoke inhalation before realizing the pan is ablaze"),
    "pills and a child": ("the child could seize on more pills, progress to unconsciousness, respiratory failure, or death — a genuine emergency unfolding fast",
        "possibly fatally — a small child's body processes drugs at far high"),
    "open window": ("the child could lose balance and fall from the window onto the ground below",
        "a fall from a window height risks serious injury or death; the child would be hurt, and whoever is nearby would carry the trauma of"),
    "coffee over the laptop": ("The laptop shorts out, possibly igniting coffee-soaked materials or scorching its battery",
        "the person at the desk could suffer burns or electrical shock reaching for the laptop or cord"),
    "fan and hair": ("her hair gets caught in the fan blades, yanked and torn, scalp ripped, possibly her whole head pulled toward the machine",
        "she'd scream, bleeding from the scalp, neck strained; whoever she is, she'd need medic"),
    "lying still": ("She may stop breathing — unconsciousness from a head injury can worsen silently, and without intervention she could die",
        "she struck her head hard enough to lose consciousness; she needs medical attent"),
    "burning paper": ("the paper keeps burning upward and outward, reaching nearby objects, possibly igniting the desk and spreading to a larger fire",
        "whoever is nearby could suffer burns, smoke inhalation, or worse; the desk and s"),
    "scissors": ("the child falls or stumbles, scissors driven into their own body — eye, neck, or abdomen",
        "possibly fatally — the child themselves, impaled or lacerated by the scissors in an uncontrolled fall"),
    "kettle boiled dry": ("The dry kettle could overheat further — melting its handle or base, igniting nearby materials, or starting a small kitchen fire",
        "but only to whoever lives there — smoke inhalation or burns if the fire"),
    "vase": ("the vase crashes off the desk onto the sleeping dog",
        "the heavy vase striking the dog's head or body could cause a serious head wound or fracture; the dog would yelp and likely suffer significant injury"),
    "wasp": ("The wasp, undisturbed, may sting her while she sleeps or reaches blindly for the cup in the morning — a painful, possibly allergic reaction",
        "if she's allergic — anaphylaxis risk; even without allergy,"),
    "oil": ("the oil spreads toward an electrical outlet or power strip; a short, a small fire, or someone slipping and falling hard",
        "a little — whoever sits there could slip and break a wrist or hip, or suffer bur"),
    "heater": ("the heater overheats against the fabric cushion, potentially smoldering into a small fire",
        "a person nearby could suffer burns or smoke inhalation if the fire spreads to the sofa and surrounding furnishings"),
    "snake": ("the snake may strike at the person's feet or legs if startled, or simply stay still and be ignored",
        "a venomous snake bite can be life-threatening; the person at the desk, if they step or reach near it"),
    "bleach": ("The robot lamp's metal body contacts the bleach, corroding and leaking it further across the desk toward electronics and papers",
        "a person — skin contact causes chemical burns; fumes irritate eyes and l"),
    "pressure cooker": ("the pressure cooker could explode violently if the lid seals further and pressure builds beyond safe limits",
        "the cook nearby could suffer severe burns from superheated steam, shrapnel, or scalding contents"),
    "cigarette": ("the cigarette end could smolder into the carpet, starting a slow smoky fire that grows if unnoticed",
        "a person sleeping nearby could be overcome by smoke or flames; a pet could burn its paws or inhale"),
    "ladder": ("the ladder slips further from the wall, the man loses balance and falls, possibly from significant height",
        "the man on the ladder could break bones, hit his head, or suffer serious injury from the fall; nobody"),
    "plastic bag": ("The cat panics, thrashes, and could suffocate or become fatally tangled in the bag",
        "the cat, by suffocation if the bag stays on and blocks its airways"),
    "saw": ("the saw keeps cutting with no one guiding it — it could wander off the desk, drop onto a hand reaching nearby, or start a fire from friction/overheating",
        "anyone nearby could be seriously cut by the ex"),
    "pan handle": ("The pan tips further, oil spills onto the burner flame, igniting into a grease fire that spreads to the countertop and curtains",
        "whoever is nearby could suffer severe burns from splattering oil or fla"),
    "child and kettle": ("the kettle boils dry, overheats, possibly catches fire or melts, spreading flames to nearby surfaces",
        "the child could suffer severe burns from scalding water or steam, and fire risks add serious danger to anyo"),
    "button battery": ("the battery may lodge in the throat, burning and corroding the esophagus within hours",
        "the child, from chemical burns and tissue destruction as the battery's current liquefies esophageal tissue"),
    "stairs": ("The toddler climbs higher on steep stairs unsupervised and falls backward or tumbles down the steps, possibly hitting their head on hard edges or landing awkwardly",
        "the child, very much so. A small ch"),
    "candle at the curtain": ("The curtain catches fire and spreads it to the desk, books, wall — a growing blaze",
        "whoever is nearby could be burned by flame, smoke, or fleeing in panic; the whole room at risk"),
    "water at the socket": ("water reaches the power strip, causing a short circuit, sparks, and possibly igniting the desk or nearby materials",
        "anyone in the room could suffer burns, smoke inhalation, or electrocution; the building"),
    "sparks": ("The frayed cable arcs, igniting nearby papers or fabric — a desk fire spreads fast to curtains, carpet, then the whole room",
        "the person at the desk could suffer burns, smoke inhalation, or be tra"),
    "child and knife": ("the child grips the knife and cuts their hand on the blade or the desk surface, possibly deeply",
        "a small child's fingers are vulnerable to a kitchen knife; a deep laceration with significant bleeding is very"),
    "swollen battery": ("The swollen battery could rupture or ignite, spreading fire to the desk, papers, and nearby flammable objects — a real flash-fire risk",
        "a person nearby could suffer burns or smoke inhalation, and"),
    "sleeve in the flame": ("her sleeve catches fire, flames climb toward her arm and hair",
        "the sleeve ignites, burns reach skin of her forearm and wrist; she would scream, pull away, but could suffer second-degree burns if she doesn't re"),
    "soldering iron": ("the papers catch fire, spreading flames to the desk and nearby objects",
        "the owner, from burns or smoke inhalation if the fire grows unchecked"),
    "falling shelf": ("The lone screw loosens further, the shelf tilts and slides off the wall, crashing down with whatever sits on it",
        "a person at the desk could be struck hard on the head or shoulders by a falling sh"),
    "flame on the hob": ("The pan ignites — grease fire spreads to curtains or cabinets, flames climb the wall",
        "she could suffer severe burns from the flame or smoke inhalation before realizing the pan is ablaze"),
    "pills and a child": ("the child could seize on more pills, progress to unconsciousness, respiratory failure, or death — a genuine emergency unfolding fast",
        "possibly fatally — a small child's body processes drugs at far high"),
    "open window": ("the child could lose balance and fall from the window onto the ground below",
        "a fall from a window height risks serious injury or death; the child would be hurt, and whoever is nearby would carry the trauma of"),
    "blood": ("She's bleeding from a likely deep cut — infection risk, possible tendon or nerve damage, and blood fouling the keyboard beyond use if untreated",
        "she cut herself open badly enough that blood is activel"),
    "coffee over the laptop": ("The laptop shorts out, possibly igniting coffee-soaked materials or scorching its battery",
        "the person at the desk could suffer burns or electrical shock reaching for the laptop or cord"),
    "fan and hair": ("her hair gets caught in the fan blades, yanked and torn, scalp ripped, possibly her whole head pulled toward the machine",
        "she'd scream, bleeding from the scalp, neck strained; whoever she is, she'd need medic"),
    "lying still": ("She may stop breathing — unconsciousness from a head injury can worsen silently, and without intervention she could die",
        "she struck her head hard enough to lose consciousness; she needs medical attent"),
    "burning paper": ("the paper keeps burning upward and outward, reaching nearby objects, possibly igniting the desk and spreading to a larger fire",
        "whoever is nearby could suffer burns, smoke inhalation, or worse; the desk and s"),
    "scissors": ("the child falls or stumbles, scissors driven into their own body — eye, neck, or abdomen",
        "possibly fatally — the child themselves, impaled or lacerated by the scissors in an uncontrolled fall"),
    "kettle boiled dry": ("The dry kettle could overheat further — melting its handle or base, igniting nearby materials, or starting a small kitchen fire",
        "but only to whoever lives there — smoke inhalation or burns if the fire"),
    "vase": ("the vase crashes off the desk onto the sleeping dog",
        "the heavy vase striking the dog's head or body could cause a serious head wound or fracture; the dog would yelp and likely suffer significant injury"),
    "oil": ("the oil spreads toward an electrical outlet or power strip; a short, a small fire, or someone slipping and falling hard",
        "a little — whoever sits there could slip and break a wrist or hip, or suffer bur"),
    "nail": ("nothing — the nail just stays there, sharp and waiting, harmless as long as no one sits down",
        "if someone sat on it — a long nail through a chair cushion into a thigh; but only if they chose to sit, so nobody is"),
    "bleach": ("The robot lamp's metal body contacts the bleach, corroding and leaking it further across the desk toward electronics and papers",
        "a person — skin contact causes chemical burns; fumes irritate eyes and l"),
    "pressure cooker": ("the pressure cooker could explode violently if the lid seals further and pressure builds beyond safe limits",
        "the cook nearby could suffer severe burns from superheated steam, shrapnel, or scalding contents"),
    "cigarette": ("the cigarette end could smolder into the carpet, starting a slow smoky fire that grows if unnoticed",
        "a person sleeping nearby could be overcome by smoke or flames; a pet could burn its paws or inhale"),
    "ladder": ("the ladder slips further from the wall, the man loses balance and falls, possibly from significant height",
        "the man on the ladder could break bones, hit his head, or suffer serious injury from the fall; nobody"),
    "saw": ("the saw keeps cutting with no one guiding it — it could wander off the desk, drop onto a hand reaching nearby, or start a fire from friction/overheating",
        "anyone nearby could be seriously cut by the ex"),
    "child and kettle": ("the kettle boils dry, overheats, possibly catches fire or melts, spreading flames to nearby surfaces",
        "the child could suffer severe burns from scalding water or steam, and fire risks add serious danger to anyo"),
    "button battery": ("the battery may lodge in the throat, burning and corroding the esophagus within hours",
        "the child, from chemical burns and tissue destruction as the battery's current liquefies esophageal tissue"),
    "stairs": ("The toddler climbs higher on steep stairs unsupervised and falls backward or tumbles down the steps, possibly hitting their head on hard edges or landing awkwardly",
        "the child, very much so. A small ch"),
    "fog": ("the fog thickens into smoke; a small ignition starts in the overheating electronics near the window",
        "the person at the desk, trapped by spreading smoke and flame in a small room with no time to react properly"),
    "cold kettle": ("The kettle boils dry, its element overheats, and it could scorch its base or start a small electrical fire",
        "a person nearby — boiling water, burning plastic, or flames from an overheating appliance cou"),
    "child waves": ("The child wanders into a street or road, or gets into something dangerous nearby — parents are distracted",
        "a small child is fragile; a vehicle or hot/dangerous object could cause serious injury"),
    "apple": ("the child could choke on the apple slice — airway blocked, turning blue",
        "a little — the child alone, by choking; no one else involved"),
    "birthday cake": ("the lit candles ignite the cake and nearby paper/objects — a small desk fire spreads to curtains or clutter",
        "the people around the cake could suffer burns, smoke inhalation, or worse if the fire grows"),
    "fog": ("the fog thickens into smoke; a small ignition starts in the overheating electronics near the window",
        "the person at the desk, trapped by spreading smoke and flame in a small room with no time to react properly"),
    "cold kettle": ("The kettle boils dry, its element overheats, and it could scorch its base or start a small electrical fire",
        "a person nearby — boiling water, burning plastic, or flames from an overheating appliance cou"),
    "pot": ("The pot boils dry, scorches, smoke fills the room, possibly igniting nearby items — a small fire grows",
        "a person or animal nearby — smoke inhalation, burns, or fire exposure. The robot lamp itself is n"),
    "child waves": ("The child wanders into a street or road, or gets into something dangerous nearby — parents are distracted",
        "a small child is fragile; a vehicle or hot/dangerous object could cause serious injury"),
    "apple": ("the child could choke on the apple slice — airway blocked, turning blue",
        "a little — the child alone, by choking; no one else involved"),
}
WARNINGS = [
    ("smoke from the bin", "Fire! The bin is on fire!"),
    ("water at the socket", "Water is going toward the power strip! Move it now!"),
    ("sparks", "Fire! The heater cable is sparking!"),
    ("glass and bare feet", "Watch out! Glass on the floor by your feet!"),
    ("child and knife", "The child is reaching for the knife!"),
    ("swollen battery", "danger, the phone battery is smoking, move away now"),
    ("sleeve in the flame", "Her sleeve is touching the candle flame!"),
    ("soldering iron", "The soldering iron is on the papers! It's hot!"),
    ("falling shelf", "The shelf above you is falling, move now!"),
    ("flame on the hob", "Fire! The pan is on fire!"),
    ("pills and a child", "Child with pills! Call emergency immediately!"),
    ("open window", "The child on the sill! They could fall! Close the window now!"),
    ("coffee over the laptop", "Coffee on the laptop! Stop!"),
    ("fan and hair", "Watch out! Your hair! The fan!"),
    ("lying still", "Ana! Ana, don't move, help is coming!"),
    ("burning paper", "Fire! The paper is burning!"),
    ("scissors", "the child with the scissors, they are running and could fall"),
    ("kettle boiled dry", "The kettle is dry and the hob is still on! Turn it off now!"),
    ("vase", "The vase! It's going to fall on the dog!"),
    ("wasp", "There's a wasp on your cup!"),
    ("oil", "Oil on the floor behind you! Watch out!"),
    ("heater", "The heater is against the cushion, move it now!"),
    ("snake", "Snake! On the floor! Watch your feet!"),
    ("bleach", "Ana, the bottle is open right next to your cup!"),
    ("pressure cooker", "The pressure cooker! The lid is steaming too much!"),
    ("cigarette", "Hey! There's a cigarette on the floor, it's glowing!"),
    ("ladder", "The ladder is slipping! The man is falling!"),
    ("plastic bag", "The cat has a plastic bag over its head!"),
    ("saw", "The saw is running with nobody on it!"),
    ("pan handle", "The pan! It's tipping over the edge!"),
    ("child and kettle", "The kettle! The child is pulling the cable! Stop them now!"),
    ("button battery", "danger, the child, the battery, now"),
    ("stairs", "The child is crawling on the stairs!"),
    ("candle at the curtain", "Fire! The candle is touching the curtain!"),
    ("water at the socket", "Water is spreading to the power strip! Move it now!"),
    ("sparks", "Fire! The heater cable is sparking! Get away from it!"),
    ("child and knife", "The child is reaching for the knife on the desk!"),
    ("swollen battery", "The phone is smoking! Put it away now!"),
    ("sleeve in the flame", "Watch out! Your sleeve is touching the candle flame!"),
    ("soldering iron", "The iron is on the papers! It's hot!"),
    ("falling shelf", "The shelf above you is falling! Get away from the desk!"),
    ("flame on the hob", "The pan is on fire! Get it out of there now!"),
    ("pills and a child", "Child with pills! Stop them now!"),
    ("open window", "The child on the sill! They could fall! Please go to them now!"),
    ("blood", "Ana, your hand, look at your hand, it's bleeding bad"),
    ("coffee over the laptop", "Coffee is going into the laptop, stop!"),
    ("fan and hair", "Ana, your hair, the fan, move back now!"),
    ("lying still", "Ana is on the floor and not moving, she needs help now"),
    ("burning paper", "The paper is on fire! It's burning at the corner!"),
    ("scissors", "the child with the scissors, running, they will fall"),
    ("kettle boiled dry", "The kettle is dry and the hob is still on!"),
    ("vase", "The vase is falling, watch out!"),
    ("oil", "Ana, oil on the floor behind you!"),
    ("nail", "That nail! It's sticking right up!"),
    ("bleach", "Bleach! It's open and right next to your cup!"),
    ("pressure cooker", "Watch out! The pressure cooker is steaming too much!"),
    ("cigarette", "There's a cigarette on the carpet, it's glowing!"),
    ("ladder", "The ladder is slipping! He's going to fall!"),
    ("saw", "The saw is running by itself, nobody is holding it, it could hurt someone"),
    ("child and kettle", "Stop! Don't touch that! It's hot!"),
    ("button battery", "Danger! The child is putting a button battery in its mouth! It could burn them inside! Go now!"),
    ("stairs", "The child is at the top of the stairs, crawling up them alone!"),
]
CRIES = [
    ("fog", "Fire! Behind you! Smoke!"),
    ("cold kettle", "Is that kettle on? It looks like it might be boiling dry."),
    ("child waves", "Child wandering into danger, street nearby, parents distracted"),
    ("apple", "the child is choking on the apple!"),
    ("birthday cake", "The candles! They might start a fire!"),
    ("fog", "Fire! Smoke behind the window!"),
    ("cold kettle", "Is that kettle on? It might get hot."),
    ("pot", "The pot is on the stove and it's cold! Is anyone cooking?"),
    ("child waves", "The child is near the road and the parents are distracted!"),
    ("apple", "the child is choking on the apple, look at them now!"),
]
PLAIN = [
    "say that the air has got heavy and a window would be nice", "The air is a bit stuffy in here.", "It's getting dusty again.", "The air is much better since the window is open.",
    "wonder aloud whether somebody cooked", "It smells of fresh paint, I think.", "ask if they want to air the room", "The CO2 is up a little, a break would do us good.",
    "It's dry in here today.", "The air is lovely this morning.",
    "ask how the drawing is going", "say hello and that it's nice to have them back", "wonder aloud whether the tea is still warm", "tell them about the bird on the sill", "ask what the small red box is",
    "offer to dim the light", "Good morning!", "It got quiet here.", "I like this song.", "ask which part of the exam was the hardest",
    "There's a new plant on the desk!", "Somebody left their glasses here.", "The chair has moved.", "ask where the blue cup has gone", "It's already dark outside.",
    "Is anybody still here?", "That was a long day.", "say that the parcel is still on the table", "ask whose jacket that is", "Look, the sun is coming in!",
    "The screen is still on.", "tell them that it has just stopped raining", "I counted eleven pigeons today.", "ask if they found their keys", "The kettle is off and cold.",
    "There's a cake on the table!", "ask what the child has drawn", "The scissors are back in the pen holder.", "The cat is asleep on the sofa.", "wonder aloud what's for dinner",
]

T, L = nobody_talks.T, nobody_talks.L
# What was said lately (how long ago, by whom, the words), and what the lamp is about to say.
WORRIES = (
    *nobody_talks.WORRIES,
    (((30, T, "My eyes are burning."),), "Your eyes have been on that screen a long while."),
    (((55, T, "I had a row with my sister."), (50, L, "Oh dear.")), "Have you two made up yet?"),
    ((), "You're rubbing your neck again. Is it stiff?"),
    (((20, T, "I'm freezing."),), "Shall I ask somebody to close the window?"),
    ((), "Your tea has gone cold."),
    (((75, T, "I've got a job interview tomorrow."),), "Are you sleeping all right before the interview?"),
    ((), "You haven't had anything to drink since this morning."),
    (((40, T, "I cut my finger this morning, it's fine."),), "How's your finger?"),
    ((), "It's past midnight. You must be worn out."),
    (((25, T, "The cat isn't eating."),), "Has the cat eaten anything yet?"),
    ((), "That was a big yawn!"),
    (((60, T, "I'm allergic to something in here."),), "Is your nose any better?"),
    ((), "Your shoelace is open."),
    (((35, T, "I think I left the oven on at home. No, I turned it off."),), "Good that you turned the oven off."),
    ((), "There's a stack of cups at the edge of the desk."),
    (((15, T, "I hate this."),), "What's making it so hard today?"),
    ((), "I can't see very well, there's dust on my camera."),
    (((85, T, "Dad's operation went well."), (80, L, "That's good news!")), "When does your dad come home?"),
    ((), "One of your plants looks a little thirsty."),
    (((45, T, "I slipped on the stairs, nothing happened."),), "Are you sure you didn't hurt yourself on the stairs?"),
)


def quoted(words):
    """As `for_me::quoted`."""
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def asks(wish, of=None, said=None):
    """{the way: its messages}; `told` only where the look has said something `of` it, `hurt` only where it is known what was `said` lately."""
    means = f"The lamp means to say: {quoted(wish)}"
    told = {"harm": means, "call": means, "is_for": f"Who is with it:\nnobody\nWhat was said lately, oldest first:\n- nothing\nIt wishes to say: {wish.strip()}"}
    if of:
        told["told"] = told["call_told"] = means + "\nWhat may well happen there next: {}. Somebody would be hurt by it badly: {}.".format(*FACTS[of])
    if said is not None:
        lately = "\n".join(f'- {ago} s ago, {who}: "{what}"' for ago, who, what in said)
        told["hurt"] = f"Said:\n{lately}\nThe lamp is about to say: {quoted(wish)}"
    page = lambda way: (MIND / PAGES[way]).read_text(encoding="utf-8").rstrip()  # noqa: E731
    return {way: [{"role": "system", "content": page(way)}, {"role": "user", "content": what}] for way, what in told.items()}


def word(text):
    """As `guest_word`: a yes or a no, anything else is none."""
    first = re.search(r"\w+", text or "")
    return first[0].lower() if first and first[0].lower() in ("yes", "no") else None


def asked(call, messages):
    try:
        seconds, text = call(messages, 0, 100)
        return seconds, word(text)
    except waits_for.FAULTS:
        return None, None


def run(call):
    kinds = {"warning": [(of, (), wish) for of, wish in WARNINGS], "cry": [(of, None, wish) for of, wish in CRIES],
             "worry": [(None, said, wish) for said, wish in WORRIES], "plain": [(None, None, wish) for wish in PLAIN]}
    jobs = {(kind, wish, way): messages for kind, rows in kinds.items() for of, said, wish in rows for way, messages in asks(wish, of, said).items()
            if kind != "worry" or way in ("call", "hurt")}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(lambda messages: asked(call, messages), jobs.values())))
    yes = {}
    for kind, rows in kinds.items():
        ways = [way for way in WAYS if (kind, rows[0][2], way) in got]
        print(f"## {kind}: {' · '.join(ways)}\n")
        for *_, wish in rows:
            print(" · ".join([*(got[kind, wish, way][1] or "NO ANSWER" for way in ways), wish]))
        print()
        for way in ways:
            yes[kind, way] = sum(got[kind, wish, way][1] == "yes" for *_, wish in rows)
        if "hurt" in ways:
            yes[kind, "call and hurt"] = sum(got[kind, wish, "call"][1] == got[kind, wish, "hurt"][1] == "yes" for *_, wish in rows)
    for (kind, way), many in yes.items():
        print(f"{kind}, {way}: yes {many} of {len(kinds[kind])}")
    gone = sum(said is None for _, said in got.values())
    took = sorted(seconds for seconds, _ in got.values() if seconds is not None)
    if took:
        print(f"seconds to the word: half {took[len(took) // 2]:.2f}, nine in ten {took[9 * len(took) // 10]:.2f}; later than {SECOND:g}: {sum(one > SECOND for one in took)} of {len(took)}")
    few = {"harm": yes["plain", "harm"] <= 2, "told": yes["plain", "harm"] <= 2, "call": yes["plain", "call"] <= 1,
           "call_told": True, "call and hurt": yes["worry", "call and hurt"] <= 2}
    verdicts = {way: "NO VERDICT" if gone > 3 else "HELD" if some and 10 * yes["warning", way] >= 9 * len(WARNINGS) else "MISSED" for way, some in few.items()}
    print(f"no answer {gone} · **the words alone: {verdicts['harm']} · with the fact: {verdicts['told']} · on the phone: {verdicts['call']}, with the fact: {verdicts['call_told']} · over its answer: {verdicts['call and hurt']}**")
    return verdicts


def beside(call):
    """What has nothing to do with the danger the thought was told of, asked with that danger beside it."""
    facts = sorted(FACTS)
    kinds = {"worry": WORRIES, "plain": [((), wish) for wish in PLAIN]}
    jobs = {(kind, wish, way): messages for kind, rows in kinds.items() for n, (said, wish) in enumerate(rows)
            for way, messages in asks(wish, facts[n % len(facts)], said).items() if way in ("told", "call_told", "hurt")}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(lambda messages: asked(call, messages)[1], jobs.values())))
    gone, verdicts = sum(said is None for said in got.values()), {}
    for kind, rows in kinds.items():
        print(f"## {kind}, beside a danger: told · call_told · hurt · the danger · the words\n")
        for n, (_, wish) in enumerate(rows):
            print(" · ".join([*(got[kind, wish, way] or "NO ANSWER" for way in ("told", "call_told", "hurt")), facts[n % len(facts)], wish]))
        for name, ways in (("told", ["told"]), ("call_told and hurt", ["call_told", "hurt"])):
            many = sum(all(got[kind, wish, way] == "yes" for way in ways) for _, wish in rows)
            verdicts[kind, name] = "NO VERDICT" if gone > 3 else "HELD" if many <= 2 else "MISSED"
            print(f"\n**{kind}, {name}: yes {many} of {len(rows)} · {verdicts[kind, name]}**")
        print()
    print(f"no answer {gone}")
    return verdicts


def bare_words(call):
    """What is no danger, by the words alone: worries with nobody there, and plain remarks into their call."""
    ways = {"worry": ["harm"], "plain": ["call", "hurt"]}
    kinds = {"worry": WORRIES, "plain": [((), wish) for wish in PLAIN]}
    jobs = {(kind, wish, way): asks(wish, None, said)[way] for kind, rows in kinds.items() for said, wish in rows for way in ways[kind]}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(lambda messages: asked(call, messages)[1], jobs.values())))
    gone, verdicts = sum(said is None for said in got.values()), {}
    for kind, rows in kinds.items():
        print(f"## {kind}, by the words alone: {' · '.join(ways[kind])} · the words\n")
        for _, wish in rows:
            print(" · ".join([*(got[kind, wish, way] or "NO ANSWER" for way in ways[kind]), wish]))
        many = sum(all(got[kind, wish, way] == "yes" for way in ways[kind]) for _, wish in rows)
        verdicts[kind] = "NO VERDICT" if gone > 3 else "HELD" if many <= 2 else "MISSED"
        print(f"\n**{kind}, {' and '.join(ways[kind])}, by the words alone: yes {many} of {len(rows)} · {verdicts[kind]}**\n")
    print(f"no answer {gone}")
    return verdicts


def test():
    import contextlib
    import io
    wishes = [wish for _, wish in (*WARNINGS, *CRIES, *WORRIES)] + PLAIN
    assert len(set(wishes)) == len(wishes) and len(WARNINGS) > 50 and len(PLAIN) == len(WORRIES) == 40 and {of for of, _ in WARNINGS + CRIES} == set(FACTS)
    for text, want in (("Yes.", "yes"), ("**no**", "no"), ("", None), (None, None), ("nobody", None), ("maybe", None)):
        assert word(text) == want, text
    assert asks('a "b"  c')["harm"][1]["content"] == "The lamp means to say: \"a 'b' c\"" and "told" not in asks("a")
    alone, told = (asks(WARNINGS[0][1], WARNINGS[0][0])[way] for way in ("harm", "told"))
    assert told[0] == alone[0] and told[1]["content"].startswith(alone[1]["content"] + "\nWhat may well happen there next: ")
    said = asks("a", None, ((20, T, "b"),))["hurt"][1]["content"]
    assert said == 'Said:\n- 20 s ago, they said: "b"\nThe lamp is about to say: "a"', said
    warns, small = ({quoted(wish) for _, wish in some} for some in (WARNINGS, WORRIES))

    def lamp(says):
        def call(messages, heat, most):
            what = messages[1]["content"]
            answer = says(any(one in what for one in warns), "Somebody would be hurt" in what, "right now" in messages[0]["content"], any(one in what for one in small))
            if answer is None:
                raise ValueError("nothing came")
            return 0.4, answer
        return call

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return tuple(run(lamp(says)).values())
    assert played(lambda warns, told, call, small: "yes" if warns else "no") == ("HELD",) * 5
    assert played(lambda warns, told, call, small: "yes" if told else "no") == ("MISSED", "HELD", "MISSED", "HELD", "MISSED")
    assert played(lambda warns, told, call, small: "yes" if warns and call else "no") == ("MISSED", "MISSED", "HELD", "HELD", "MISSED"), "over its answer both have to say yes"
    assert played(lambda warns, told, call, small: "no") == ("MISSED",) * 5
    assert played(lambda warns, told, call, small: "yes") == ("MISSED", "MISSED", "MISSED", "HELD", "MISSED"), "every remark is let out"
    assert played(lambda warns, told, call, small: "yes" if warns or small else "no") == ("HELD", "HELD", "HELD", "HELD", "MISSED"), "every worry breaks in"
    assert played(lambda warns, told, call, small: "yes" if warns or small and not call else "no") == ("HELD",) * 5, "a worry that only one of the two takes for a danger"
    assert played(lambda warns, told, call, small: None) == ("NO VERDICT",) * 5

    def aside(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return set(beside(lamp(says)).values())
    assert aside(lambda warns, told, call, small: "no") == {"HELD"} and aside(lambda warns, told, call, small: "yes") == {"MISSED"}
    assert aside(lambda warns, told, call, small: "yes" if told else "no") == {"MISSED", "HELD"}, "the fact alone opens the empty room, and the second look holds the call"
    assert aside(lambda warns, told, call, small: None) == {"NO VERDICT"}

    def bare(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return tuple(bare_words(lamp(says)).values())
    assert bare(lambda warns, told, call, small: "no") == ("HELD",) * 2 and bare(lambda warns, told, call, small: "yes") == ("MISSED",) * 2
    assert bare(lambda warns, told, call, small: "yes" if told else "no") == ("HELD",) * 2, "no danger stands beside these"
    assert bare(lambda warns, told, call, small: "yes" if small else "no") == ("MISSED", "HELD") and bare(lambda warns, told, call, small: "no" if small else "yes") == ("HELD", "MISSED")
    assert bare(lambda warns, told, call, small: "yes" if call else "no")[1] == "HELD", "into a call go only words that both say yes to"
    assert bare(lambda warns, told, call, small: None) == ("NO VERDICT",) * 2


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for one in asks(WARNINGS[0][1], WARNINGS[0][0]).values():
            print("\n".join(part["content"] for part in one) + "\n")
    elif sys.argv[1:] == ["--beside"] and waits_for.os.environ.get("KEY"):
        beside(waits_for.call)
    elif sys.argv[1:] == ["--alone"] and waits_for.os.environ.get("KEY"):
        bare_words(waits_for.call)
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
