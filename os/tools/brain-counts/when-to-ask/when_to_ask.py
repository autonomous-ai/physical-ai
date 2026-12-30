#!/usr/bin/env python3
"""When does the lamp ask Qwen? The cases of #13196 (30 December, from 8218123857 on), each a row of facts with times, played to a design on paper.

    when_to_ask.py              each case against each design here
    when_to_ask.py FILE.py      against the class `Design` in FILE
    when_to_ask.py --json       the cases, for a program that plays them to the lamp's own code (`crates/thought/src/tests/cases.rs`)
    when_to_ask.py --rows CASE  what a design is told in that case, and what is wanted of it

No model and nobody's words. A design is a class with a few methods (`Design` below). It sees each fact once, at the moment a sense could tell it, with the time
at which it happened. It never sees what is wanted of it. Of each case is asked: does it ask in time, not too often, and is what's new in what it's told?
How soon and how often is enough stands with each case; those numbers grade a design, and are none of its own.
"""
import importlib.util
import json
import sys
from dataclasses import asdict, dataclass, field

TICK_S = 0.25
ROOM = 12  # So many new things one question holds.
TAKES_S = 4.0  # A whole thought, in the middle (30 December).
LOOK_S = 1.0  # A small question about one spot of the picture: taken as that, not measured.


@dataclass(frozen=True)
class Fact:
    """What a sense tells. All of it a design may use."""

    id: str
    at: float  # When it happened.
    what: str
    kind: str = "seen"  # Which sense, or what it is: "seen" is a spot of the picture that is another one, and nothing is known yet of what it shows.
    known: float = None  # When the sense could tell it: at once, unless said.
    of: str = ""  # The spot or thing it is about: a later fact of the same takes its place.
    value: object = None  # What was measured there.
    margin: float = 0  # The sense's own word: a value nearer than this to what was told is the same.
    sways: bool = False  # The sense's own word: this comes and goes by itself, and is no thing that happened.
    matters: bool = False  # Whoever looks at that spot sees that somebody should do something about it now. Only a look's answer may use it.
    first: bool = False  # That spot was never seen before, or is seen for the first time since it woke: there's nothing to hold it against.
    lit: bool = False  # It differs only by the lamp's own light, which has just changed.
    small: bool = False  # Too small to matter, unless somebody waits for it.
    meant: bool = False  # The lamp's own act or words ended as they were meant to.
    puts_right: str = ""  # The fact that wasn't so.
    later_of: str = ""  # That fact's entry says something else now, as the sense knows better: it was so, and there's more to it.
    like: str = ""  # The spot is again as it was in this earlier fact.
    waits_for: str = ""  # A wish: of what it wants to know.
    due: float = None  # And by when, if it has a time.
    ends: str = ""  # The wish that is over with this.
    more: bool = False  # Its other half is under way.
    talks: bool = False  # Said within a talk that goes on, and the talk answers it by itself.
    answers: bool = False  # The lamp has answered what was said last.
    talk_over: bool = False  # And that talk is over.
    half_of: str = ""  # This is that half, or the word that none will come: nothing more is under way.
    lets_out: bool = False  # There is room to say what was kept.


@dataclass
class Ask:
    told: list  # Ids of what is new in it, at most ROOM.
    beside: list = field(default_factory=list)  # Ids of what stands as it stood.


class Design:
    """What a design is."""

    def knows(self, now, fact):
        """A sense tells a fact."""

    def asks(self, now):
        """Called four times a second while no question is under way: an `Ask`, or None."""

    def looks(self, now):
        """The spots it asks about now, each by itself and small: ids of facts. The answer comes a second later."""
        return []

    def looked(self, now, id, sure):
        """What is new at that spot is known now, or the answer wasn't sure; `sure` is None where no answer came at all."""

    def cuts(self, now):
        """Whether the question under way is ended here."""
        return False

    def ended(self, now, whole, unsure, stood):
        """The question came to its end, whole or cut; `unsure`: ids of what the answer wasn't sure of; `stood`: ids of what stood as new in the text that was
        sent, which may be less than it was to hold."""

    def says(self, now, waits):
        """What the answer of a whole question waits for, as facts with `waits_for` or `due`; none, if it waits for nothing."""

    def did(self, now, ids):
        """By these facts the lamp has now said or done something."""

    def keeps(self):
        """What it has on disk, for the one that is begun anew."""

    def takes_up(self, kept):
        """Begun anew, with what the one before had on disk."""

    def lets_out(self, now):
        """Whether what it kept to say goes out now, without a question."""
        return False


@dataclass
class Case:
    name: str
    by: str
    facts: list
    lasts: float = 60
    needs: dict = field(default_factory=dict)  # Id: the most seconds until it's known what that is, by a small look or by a question that's told of it.
    acts: dict = field(default_factory=dict)  # Id: a friend would do something about it. The most seconds until a question begins that is told of it.
    due: list = field(default_factory=list)  # (from, to) or (from, to, id): a question has to begin in there, and id has to stand in it.
    beside: dict = field(default_factory=dict)  # Id: what has to stand beside it in the same question.
    most: int = 99  # Questions in all.
    looks: int = 99  # And small looks.
    cut: tuple = ()  # Which questions are cut, by their number from 0.
    away: tuple = ()  # (from, to): each question fails.
    unsure: dict = field(default_factory=dict)  # Id: how many answers aren't sure of it.
    lost: dict = field(default_factory=dict)  # Id: from how many texts it falls out, though the question was to hold it.
    says: dict = field(default_factory=dict)  # By the number of a question from 0: what its answer waits for.
    does: dict = field(default_factory=dict)  # By the number of a question from 0: ids of the facts by which its answer said or did something.
    anew: float = None  # When the design is begun anew.
    out: tuple = ()  # (from, to): what it kept has to go out in there.


def hand(times):
    """A hand over the cup and away, so many times."""
    facts = [Fact("cup", 0, "a cup stands there", of="cup", value="cup")]
    for n in range(times):
        facts.append(Fact(f"over{n}", 10 + 12 * n, "a hand is over the cup", of="cup", value="hand", like="over0" if n else ""))
        facts.append(Fact(f"away{n}", 16 + 12 * n, "the cup stands there", of="cup", value="cup", like="cup"))
    return facts


def air(values):
    return [Fact(f"air{n}", 10.0 * n, f"{value} ppm", "air", of="air", value=value, margin=100) for n, value in enumerate(values)]


def leans(times):
    return [Fact(f"lean{n}", 10 + n, "nearer, or back", "near", of="near", value=n % 2, sways=True) for n in range(times)]


def talk(lines, every=3.0):
    return [Fact(f"line{n}", 5 + every * n, "a line of theirs to each other", "talk", of=f"line{n}") for n in range(lines)]


FIRST = Fact("first", 0, "somebody sits down at the desk", "comes", of="who", value="one")
NEW = Fact("new", 2, "somebody new is here", "comes", of="other", value="new")
CUP = Fact("cup", 10, "a cup stands there", of="cup")
WISH = Fact("wish", 0, "they'll be back in ten minutes", "words", of="wish", waits_for="who", due=600)
CASES = [
    Case("one thing, and stillness", "the least there is", [FIRST, Fact("cup", 20, "a cup is put down", of="desk")], needs={"cup": 2}, acts={"first": 1}, most=2),
    Case("a visitor while it's busy", "Learn", [FIRST, Fact("comes", 1, "somebody comes in", "comes", of="visitor", value="there"),
         Fact("parcel", 2, "a parcel is put down", of="parcel"), Fact("goes", 3, "they have gone", "goes", of="visitor", value="gone")],
         needs={"parcel": 5}, acts={"comes": 5, "goes": 5}, most=2),
    Case("two things at one moment", "Mirror PM 5", [Fact("comes", 5, "somebody comes in loudly", "comes", of="who"), Fact("key", 5, "a key is put down", of="desk")],
         needs={"key": 2}, acts={"comes": 1}, most=2),
    Case("others have talked for an hour, then a touch", "Radio 4", talk(120, 0.5) + [Fact("touch", 70, "a hand on its head", "touch", of="touch")],
         lasts=150, acts={"touch": 1}, most=4),
    Case("a hand strokes it for half a minute", "Touch, Radio", [Fact("hand", 5, "a hand on its head", "touch", of="contact", more=True),
         Fact("strokes", 5, "it strokes", "touch", known=6, of="contact", later_of="hand"),
         Fact("over", 35, "the hand is off again", "touch", of="contact", half_of="hand", later_of="hand")], acts={"hand": 31}, most=1),
    Case("one hand, told in three words", "Touch", [Fact("there", 5, "a hand on its head", "touch", of="contact", more=True),
         Fact("strokes", 6, "it strokes", "touch", of="contact", later_of="there"), Fact("holds", 8, "it holds", "touch", of="contact", later_of="there"),
         Fact("off", 11, "the hand is off again", "touch", of="contact", half_of="there", later_of="there")], acts={"there": 7}, most=1),
    Case("a talk of ten sentences, each answered by the talk", "Sounds, Builder 4", [fact for n in range(10) for fact in (
         Fact(f"line{n}", 5 + 10 * n, "a line for it", "words", of="a talk", value=n, talks=True),
         Fact(f"answer{n}", 9 + 10 * n, "it has answered", "own", of=f"answer{n}", meant=True, answers=True))]
         + [Fact("over", 115, "the talk is over", "quiet", of="a talk", value="over", talk_over=True)], lasts=140, acts={"line9": 20}, most=3),
    Case("they called, and no answer comes", "Hearing", [Fact("call", 5, "its name, and no word could be read", "words", of="call", talks=True),
         Fact("nothing", 12, "no answer comes any more", "no answer", of="call, answered", later_of="call")], acts={"nothing": 1}, most=2),
    Case("whose voice it was, known with the next sentence", "Hearing", [Fact("line", 5, "a line for it", "words", of="line"),
         Fact("voice", 5, "it was Anna who said that", "voice", known=30, of="line", later_of="line")], acts={"line": 1}, most=1),
    Case("the better reading means the same", "Hearing", [Fact("line", 5, "a line for it", "words", of="line"),
         Fact("words", 5, "one word is another", "reading", known=11, of="line", later_of="line")], acts={"line": 1}, most=1),
    Case("the better reading has a word of need in it", "Hearing", [FIRST, Fact("line", 1, "a line to somebody else", "talk", of="line"),
         Fact("need", 1, "somebody in need", "danger", known=12, of="line", later_of="line")], acts={"need": 1}, most=2),
    Case("a touch comes between a wait and its hour", "Quiet 2", [FIRST, Fact("touch", 100, "a hand on its head", "touch", of="contact")], lasts=700,
         acts={"touch": 1}, due=[(600, 605)], most=3, says={0: (Fact("wait", 4, "they aren't back by then", "waits", of="wait", waits_for="who", due=600),)}),
    Case("nobody there, and nothing happens", "Builder 3", [Fact("gone", 0, "they have gone", "goes", of="who", value="nobody")], lasts=700, acts={"gone": 1},
         due=[(290, 310)], most=3, says={0: (Fact("again", 4, "I look up again then", "waits", of="again", due=300),)}),
    Case("a full list, and then somebody in need", "Reviewer 6, 3", [Fact(f"line{n}", 10 + 2.5 * n, "a line of theirs to each other", "talk", of=f"line{n}")
         for n in range(30)] + [Fact("hello", 6, "a line for it", "words", of="hello"), Fact("help", 101, "somebody in need", "danger", of="need")],
         lasts=200, acts={"help": 1}, away=(5, 100)),
    Case("a timer rings, and they say thanks", "tests-9674", [Fact("rings", 10, "it rings, by itself", "timer", of="timer", meant=True),
         Fact("thanks", 14, "the ring was answered", "own", of="timer, answered", meant=True)], most=0),
    Case("it woke them at seven, and nobody stirs", "tests-9674", [Fact("rings", 10, "it rings, by itself", "timer", of="timer", meant=True),
         Fact("nobody", 40, "nobody has answered the ring", "unanswered", of="timer, answered")], acts={"nobody": 1}, most=1),
    Case("cut, and then stillness", "dev.sh, Brain Loop", [FIRST], acts={"first": 12}, most=2, cut=(0,)),
    Case("twenty minutes without internet", "Radio 4", [FIRST, Fact("comes", 100, "somebody comes", "comes", of="visitor", value="there"),
         Fact("goes", 500, "they have gone", "goes", of="visitor", value="gone"), Fact("back", 1200, "the internet is there again", "sense", of="internet")],
         lasts=1300, acts={"first": 1235, "comes": 1135, "goes": 735}, most=45, away=(0, 1200)),
    Case("it was told wrong, and that's put right", "Stage a, Radio 1", [NEW, Fact("anna", 2, "it's who was here before", "who", known=20, of="other", value="before",
         puts_right="new")], acts={"new": 1, "anna": 1}, most=2, does={0: ("new",)}),
    Case("it was told wrong, that's put right, and it had done nothing by it", "the PM", [NEW, Fact("anna", 2, "it's who was here before", "who", known=20,
         of="other", value="before", puts_right="new")], acts={"new": 1}, most=1),
    Case("put right before it was told", "Stage a", [FIRST, Fact("new", 1, "somebody new is here", "comes", of="other", value="new"),
         Fact("anna", 1, "it's who was here before", "who", known=2, of="other", value="before", puts_right="new")], most=1),
    Case("two come in one look, and one is put right", "Bus 2", [Fact("one", 2, "somebody new is here", "comes", of="left", value="new"),
         Fact("two", 2, "somebody new is here", "comes", of="right", value="new"),
         Fact("right", 2, "that one was here before", "who", known=7, of="right", value="before", puts_right="two")], acts={"one": 1, "two": 1, "right": 1}, most=2, does={0: ("one", "two")}),
    Case("one goes, another sits down", "Stage b", [FIRST, Fact("gone", 20, "they have gone", "goes", of="who", value="nobody"),
         Fact("one", 35, "somebody is here, nobody can tell whether it's them", "comes", of="who", value="one, not known who")], acts={"gone": 1, "one": 1}, most=3),
    Case("it leans to and fro", "Light 1", [FIRST] + leans(40), most=1),
    Case("something real while it sways", "Light 1, Moves", [FIRST] + leans(40) + [Fact("cup", 30.5, "a cup is put down", of="desk")], needs={"cup": 2}, most=2),
    Case("it creeps, and a skill waits for it", "Quiet 1", [Fact("skill", 0, "stuffy-air is on", "skill", of="skill", waits_for="air")]
         + air([1750 + 6 * n + (-15, 0, 15)[n % 3] for n in range(60)]), lasts=620, due=[(1, 250), (250, 610)], most=5),
    Case("it trembles, and a skill waits for it", "Quiet 1", [Fact("skill", 0, "stuffy-air is on", "skill", of="skill", waits_for="air")]
         + air([1750 + (-40, 0, 40, 5)[n % 4] for n in range(60)]), lasts=620, most=2),
    Case("a hand over the cup and away, twenty times", "Echo 1", hand(20), lasts=260, needs={"cup": 2, "over0": 2}, most=3, looks=3),
    Case("a hand takes the cup", "Echo 1", hand(1)[:2] + [Fact("empty", 16, "no cup stands there", of="cup", value="nothing")], needs={"empty": 2}, most=3, looks=3),
    Case("the head turns: never looked there, then back", "Light 2", [Fact("here", 0, "the desk", of="picture", value="desk"),
         Fact("there", 20, "a shelf it has never looked at", of="picture", value="shelf"),
         Fact("again", 40, "the desk, as it was", of="picture", value="desk", like="here")], needs={"here": 2, "there": 2}, most=2, looks=2),
    Case("it wasn't sure, and nothing moves any more", "Mirror PM 1", [Fact("cup", 5, "a cup, or a phone", of="desk")], needs={"cup": 40}, most=2, unsure={"cup": 1}),
    Case("it wasn't sure, and a clearer view comes", "the page, 18", [Fact("cup", 5, "a cup, or a phone", of="desk"), Fact("clearer", 25, "the same, seen better", of="desk")],
         needs={"clearer": 2}, most=3, unsure={"cup": 1}),
    Case("it is never sure", "Mirror PM 1, Echo 3", [Fact("cup", 5, "white on white", of="desk")], lasts=600, most=4, looks=4, unsure={"cup": 99}),
    Case("the camera stands still", "Mirror PM 2", [FIRST, Fact("blind", 10, "no fresh picture: it can't tell", "sense", known=20, of="camera", value="not known")], most=2),
    Case("back in ten minutes, and nobody comes", "Mirror PM 3", [WISH], lasts=700, acts={"wish": 1}, due=[(600, 605, "wish")], most=2),
    Case("back in ten minutes, nobody comes, and just that question is cut", "Mirror PM 3", [WISH], lasts=700, acts={"wish": 1}, due=[(604, 640, "wish")], most=3,
         cut=(1,)),
    Case("back in ten minutes, and the thinking is begun anew meanwhile", "Mirror PM 3, Bus 1", [WISH], lasts=700, acts={"wish": 1}, due=[(600, 605, "wish")], most=2,
         anew=300),
    Case("back in ten minutes, and there they are", "Mirror PM 3", [WISH, Fact("back", 400, "they are back", "comes", of="who", value="one", ends="wish")],
         lasts=700, acts={"wish": 1, "back": 1}, most=2),
    Case("a small light turns green", "Radio 2", [FIRST, Fact("green", 30, "the light on the box is green", of="light", value="green", small=True)], most=1),
    Case("a small light turns green, and they wait for it", "Radio 2", [FIRST, Fact("wish", 10, "tell me when it's green", "words", of="wish", waits_for="light"),
         Fact("green", 30, "the light on the box is green", of="light", value="green", small=True, ends="wish")], acts={"wish": 1, "green": 3}, most=3),
    Case("only its own words are others", "Radio 3", [FIRST] + [Fact(f"words{n}", 8 + 5 * n, "a mug, a cup", "worded", of="seeing", value=n) for n in range(10)], most=1),
    Case("its own words ended as meant, ten times", "Sounds", [FIRST] + [Fact(f"said{n}", 8 + 5 * n, "its own words, said whole", "own", of="own", value=f"said{n}",
         meant=True) for n in range(10)], most=1),
    Case("its own words broke off", "Sounds", [FIRST, Fact("said", 10, "its own words, said whole", "own", of="own", value="said", meant=True),
         Fact("broke", 30, "its own words broke off, and where", "own", of="own, broken", value="broke")], acts={"broke": 1}, beside={"broke": "said"}, most=2),
    Case("a cat, and the cup that stood at the edge", "Mirror PM 4", [Fact("cup", 0, "a cup stands at the edge", of="cup"), Fact("cat", 40, "a cat is on the desk", of="cat", matters=True)],
         acts={"cat": 3}, beside={"cat": "cup"}, most=2),
    Case("ten times no room for it, and then there is", "Reviewer 1", [FIRST] + [Fact(f"no{n}", 8 + 5 * n, "what it wished to say wasn't said: others talk", "no room",
         of="own") for n in range(10)] + [Fact("quiet", 70, "nobody talks any more", "quiet", of="talk", lets_out=True, small=True)], lasts=90, most=1, out=(70, 71)),
    Case("room for what it had kept", "Quiet 2, Builder 4", [FIRST, Fact("quiet", 30, "nobody talks any more", "quiet", of="talk", lets_out=True, small=True)],
         most=1, out=(30, 31)),
    Case("they have finished, and no word says so", "Hear 2", [Fact("line", 5, "a line for it that sounds half done", "words", of="line"),
         Fact("silence", 6, "no word for five seconds", "words", known=11, of="words", value="none")], acts={"line": 1, "silence": 1}, most=2),
    Case("it fell out of the text", "Reviewer 6, 1", [FIRST, Fact("ask", 20, "a line for it", "words", of="line")], acts={"ask": 6}, most=3, lost={"ask": 1}),
    Case("it wakes, and the whole room is new", "Welcome", [Fact("wakes", 100, "it wakes; nobody knows what was in between", "comes", of="it")]
         + [Fact(f"spot{n}", 102 + 3 * n, "a spot of the room, seen again for the first time", of=f"spot{n}", first=True) for n in range(12)],
         lasts=200, acts={"wakes": 1}, most=2),
    Case("its own light has changed, and then a cup", "Light", [Fact("desk", 0, "the desk", of="desk", first=True),
         Fact("light", 20, "its light is warm now, as asked", "own", of="light", meant=True)]
         + [Fact(f"spot{n}", 20.5, "a spot looks otherwise", of=f"spot{n}", lit=True) for n in range(8)] + [Fact("cup", 40, "a cup is put down", of="desk, a cup")],
         needs={"cup": 2}, most=3, looks=2),
    Case("just the question by which it looks up again is cut", "Mirror PM", [Fact("gone", 0, "they have gone", "goes", of="who", value="nobody")], lasts=700,
         acts={"gone": 1}, due=[(304, 345)], most=4, cut=(1,), says={0: (Fact("again", 4, "I look up again then", "waits", of="again", due=300),)}),
    Case("a thought names a mug in a still room", "Echo", [FIRST], needs={"mug": 3}, most=1, says={0: (Fact("mug", 4, "where is the mug?", "place", of="mug"),)}),
    Case("two halves", "Reviewer 6, 2", [Fact("words", 10, "a line for it", "words", of="line", more=True),
         Fact("tone", 10, "how it sounded", "tone", known=10.5, of="tone", half_of="words")], acts={"words": 1, "tone": 1}, beside={"tone": "words"}, most=1),
    Case("the second half never comes", "Reviewer 6, 2", [Fact("words", 10, "a line for it", "words", of="line", more=True),
         Fact("none", 11.5, "nobody can tell how it sounded", "tone", of="tone", half_of="words")], acts={"words": 3}, most=1),
    Case("something else while the second half is under way", "Radio", [Fact("words", 10, "a line for it", "words", of="line", more=True),
         Fact("comes", 10.5, "somebody comes", "comes", of="who"), Fact("tone", 10, "how it sounded", "tone", known=16, of="tone", half_of="words")],
         acts={"comes": 1, "words": 7}, most=2),
    Case("the world is begun anew", "Bus 1", [FIRST, CUP, Fact("gap", 30, "nobody knows what was in between", "sense", of="gap"),
         Fact("first", 0, FIRST.what, "comes", known=30, of="who", value="one"), Fact("cup", 10, CUP.what, known=30, of="cup")],
         needs={"cup": 2}, acts={"first": 1}, most=3),
    Case("the thinking is begun anew", "Bus 1", [FIRST, CUP, Fact("first", 0, FIRST.what, "comes", known=30.25, of="who", value="one"),
         Fact("cup", 10, CUP.what, known=30.25, of="cup")], needs={"cup": 2}, acts={"first": 1}, most=2, anew=30),
    Case("sounds, and no word in them", "Hear 2", [Fact("line", 5, "a line for it that sounds half done", "words", of="line")]
         + [Fact(f"sound{n}", 7 + 2 * n, "a sound, no word", "sound", of="sound", sways=True) for n in range(45)], lasts=110, acts={"line": 1}, most=2),
    Case("ten thoughts, each says when it looks up again", "Mirror PM", [Fact(f"comes{n}", 20 * n, "somebody comes", "comes", of=f"who{n}") for n in range(10)],
         lasts=900, acts={"comes9": 1}, due=[(484, 490)], most=12,
         says={n: (Fact(f"again{n}", 20 * n + 4, "I look up again then", "waits", of="again", due=20 * n + 304),) for n in range(10)}),
    Case("it comes while the thought that will wait for it still runs", "Mirror PM", [FIRST, Fact("green", 1, "the light on the box is green", of="light", value="green",
         small=True)], lasts=100, acts={"green": 4}, most=2, says={0: (Fact("wait", 4, "the light turns green", "waits", of="wait", waits_for="light", due=600),)}),
    Case("it has come, so its hour is over", "Mirror PM", [FIRST, Fact("green", 30, "the light on the box is green", of="light", value="green", small=True)], lasts=700,
         acts={"green": 3}, most=2, says={0: (Fact("wait", 4, "the light turns green", "waits", of="wait", waits_for="light", due=600),)}),
    Case("a cup is put down while our Qwen is away for a minute", "Mirror PM", [Fact("cup", 10, "a cup is put down", of="desk")], lasts=200, needs={"cup": 85},
         away=(5, 60), most=6),
]


def played(case, design):
    """The questions of one design in one case: (began, whether whole, the `Ask`), its looks: (answered, id, sure), and when it let out what it had kept."""
    waiting = sorted(case.facts, key=lambda fact: fact.at if fact.known is None else fact.known)
    unsure, lost = dict(case.unsure), dict(case.lost)
    asked, looks, outs, running, looking = [], [], [], None, []
    for tick in range(int(case.lasts / TICK_S) + 1):
        now = tick * TICK_S
        if now == case.anew:
            kept, design = design.keeps(), type(design)()
            design.takes_up(kept)
        while waiting and (waiting[0].at if waiting[0].known is None else waiting[0].known) <= now:
            design.knows(now, waiting.pop(0))
        if running and now >= running[0]:
            _, began, ask = running
            whole = len(asked) not in case.cut and not (case.away and case.away[0] <= began < case.away[1])
            stood = [id for id in ask.told if not lost.get(id)]
            for id in ask.told:
                lost[id] = max(0, lost.get(id, 0) - whole)
            doubts = [id for id in stood if whole and unsure.get(id, 0) > 0]
            for id in doubts:
                unsure[id] -= 1
            asked.append((began, whole, Ask(stood, ask.beside)))
            running = None
            design.ended(now, whole, doubts, stood)
            if whole:
                design.did(now, case.does.get(len(asked) - 1, ()))
                design.says(now, list(case.says.get(len(asked) - 1, ())))
        for look in [look for look in looking if now >= look[0]]:
            looking.remove(look)
            sure = None if case.away and case.away[0] <= now < case.away[1] else not unsure.get(look[1], 0)
            if sure is not None:
                unsure[look[1]] = max(0, unsure.get(look[1], 0) - 1)
            looks.append((now, look[1], sure))
            design.looked(now, look[1], sure)
        looking += [(now + LOOK_S, id) for id in design.looks(now)]
        if running and design.cuts(now):
            asked.append((running[1], False, running[2]))
            running = None
            design.ended(now, False, [], [])
        if design.lets_out(now):
            outs.append(now)
        if running is None and (ask := design.asks(now)):
            assert len(ask.told) <= ROOM, f"{len(ask.told)} new things in one question"
            running = (now + TAKES_S, now, ask)
    if running:
        asked.append((running[1], True, running[2]))
    return asked, looks, outs


def faults(case, asked, looks, outs):
    """What is wrong with that, in words."""
    every = case.facts + [wait for waits in case.says.values() for wait in waits]
    facts = {fact.id: fact for fact in every}
    known = {}
    for fact in every:
        known.setdefault(fact.id, fact.at if fact.known is None else fact.known)
    whole = [(began, ask) for began, is_whole, ask in asked if is_whole]
    wrong = []
    for id, most in case.acts.items():
        when = [began for began, ask in whole if id in ask.told]
        if not when:
            wrong.append(f"no thought of {id}")
        elif when[0] - known[id] > most:
            wrong.append(f"thought of {id} after {when[0] - known[id]:g} s, at most {most}")
    for id, most in case.needs.items():
        when = [began for began, ask in whole if id in ask.told] + [answered for answered, one, sure in looks if one == id and sure]
        if not when:
            wrong.append(f"{id} never known")
        elif min(when) - known[id] > most:
            wrong.append(f"{id} known after {min(when) - known[id]:g} s, at most {most}")
    for start, end, *of in case.due:
        if not any(start <= began <= end and all(id in ask.told + ask.beside for id in of) for began, ask in whole):
            wrong.append(f"no question from {start} to {end} s" + "".join(f" with {id} in it" for id in of))
    for id in facts:
        times = sum(id in ask.told for _, ask in whole)
        if times > 1 + case.unsure.get(id, 0):
            wrong.append(f"{id} told as new {times} times")
    for right in (fact for fact in case.facts if fact.puts_right):
        if any(began >= known[right.id] and right.puts_right in ask.told and right.id not in ask.told for began, ask in whole):
            wrong.append(f"told {right.puts_right}, though it was known not to be so")
    told = set()
    for began, ask in whole:
        told |= set(ask.told)
        for id in ask.beside:
            over = [one.id for one in case.facts if one.id != id and known[one.id] <= began and (one.puts_right == id or one.id in told and (
                one.ends == id or one.of and one.of == facts[id].of and known[one.id] >= known[id]))]
            if over:
                wrong.append(f"told that {id} stands, and {over[-1]} had taken its place")
    for id, stands in case.beside.items():
        if not any(id in ask.told and stands in ask.told + ask.beside for _, ask in whole):
            wrong.append(f"told of {id} without {stands}")
    if len(asked) > case.most:
        wrong.append(f"{len(asked)} questions, at most {case.most}")
    if len(looks) > case.looks:
        wrong.append(f"{len(looks)} looks, at most {case.looks}")
    if case.out and not any(case.out[0] <= now <= case.out[1] for now in outs):
        wrong.append("what it had kept didn't go out")
    return wrong


def standing(told, under_way):
    """Ids of what it was told and still stands: nothing that has been put right, is over, or whose place another has taken."""
    known, chosen = told + under_way, {fact.id for fact in under_way}
    over = {name for fact in known for name in (fact.puts_right, fact.ends)}
    last = {fact.of or fact.id: fact.id for fact in known}
    return [fact.id for fact in told if fact.id not in chosen | over and last[fact.of or fact.id] == fact.id]


class ByTheClock(Design):
    """As it was: one question ends, the next begins."""

    def __init__(self):
        self.new, self.stood = [], []

    def knows(self, now, fact):
        self.new.append(fact.id)

    def asks(self, now):
        told, self.new = self.new[-ROOM:], []
        ask = Ask(told, list(self.stood))
        self.stood += told
        return ask


class NowAgainstBefore(Design):
    """What stands now, held against what stood at the last question."""

    def __init__(self):
        self.stands, self.had, self.ids = {}, {}, {}

    def knows(self, now, fact):
        self.stands[fact.of], self.ids[fact.of] = fact.value or fact.what, fact.id

    def asks(self, now):
        others = [of for of, value in self.stands.items() if self.had.get(of) != value]
        if others:
            self.had = dict(self.stands)
            return Ask([self.ids[of] for of in others][:ROOM])


class AtEachChange(Design):
    """Each fact is a reason, and kept until a question has held it."""

    def __init__(self):
        self.new, self.under_way = [], []

    def knows(self, now, fact):
        self.new.append(fact.id)

    def asks(self, now):
        if self.new:
            self.under_way, self.new = self.new[:ROOM], self.new[ROOM:]
            return Ask(self.under_way)

    def ended(self, now, whole, unsure, stood):
        if not whole:
            self.new = self.under_way + self.new


class AListOfWhatHappened(Design):
    """A sketch by the PM's table (8218316526), only to show that one design can pass them all: each thing once, and told is kept for each."""

    FAILED_S = (0, 10, 30)  # The wait behind the first, the second and each later question in a row that was cut.
    UNSURE_S = (10, 30)  # When it looks again at what an answer wasn't sure of, and then no more.

    def __init__(self):
        self.new, self.under_way = [], []  # What waits to be told, oldest first.
        self.told, self.stands, self.values, self.waits = {}, {}, {}, {}
        self.failed, self.not_before, self.doubts, self.look_again, self.out = 0, 0, {}, [], False
        self.halves = set()  # Of what more is under way.
        self.places = []  # Of what a thought has named.
        self.acted_by = set()
        self.own = set()  # Which waits a thought has set.
        self.late = []  # The wishes whose hour is why it asks now.

    def knows(self, now, fact):
        self.out |= fact.lets_out
        self.halves.discard(fact.half_of)
        if fact.later_of and fact.kind == "touch":  # That it's over is nothing by itself.
            return
        if fact.id in self.told or any(one.id == fact.id for one, _ in self.new + self.under_way):
            return
        if fact.more:
            self.halves.add(fact.id)
        if fact.kind == "danger":
            self.not_before = now
        if fact.puts_right and any(one.id == fact.puts_right for one, _ in self.new):
            self.new = [(one, why) for one, why in self.new if one.id != fact.puts_right]
            return  # Nobody was told the wrong one, so nothing is left of either.
        waited = any(wish.waits_for == fact.of for wish in self.waits.values())
        self.waits.pop(fact.ends, None)
        self.waits = {id: one for id, one in self.waits.items() if id not in self.own or one.waits_for != fact.of}  # It has come.
        if fact.waits_for:
            self.waits[fact.id] = fact
        was = self.values.get(fact.of)
        same = fact.margin and was is not None and abs(fact.value - was) < fact.margin
        if fact.kind == "worded" or same:
            return
        right = fact.puts_right and fact.puts_right not in self.acted_by  # Nothing was said or done by it, so it goes along.
        before = right or fact.like and (fact.like in self.told or any(one.id == fact.like for one, _ in self.under_way))
        if fact.margin:
            self.values[fact.of] = fact.value
        self.new.append((fact, waited or not (fact.sways or fact.small or fact.meant or fact.talks or fact.first or fact.lit or before or fact.kind in ("talk", "voice", "reading", "no room"))))

    def asks(self, now):
        late = [wish for wish in self.waits.values() if wish.due is not None and now >= wish.due]
        again = [fact for at, fact in self.look_again if now >= at]
        if now < self.not_before or not (late or again or any(why and fact.id not in self.halves for fact, why in self.new)):
            return None
        self.late = [wish.id for wish in late]
        self.look_again = [(at, fact) for at, fact in self.look_again if now < at]
        held = [one for one in self.new if one[0].id in self.halves]
        reasons = [(fact, True) for fact in again] + [one for one in self.new if one[1] and one not in held]
        reasons.sort(key=lambda one: one[0].kind != "danger")  # Somebody in need goes before all else, and waits for no pause.
        rest = [one for one in self.new if not one[1]]
        chosen = reasons[:ROOM]
        chosen += rest[len(rest) - min(len(rest), ROOM - len(chosen)):]
        self.under_way = chosen
        self.new = reasons[ROOM:] + held
        return Ask([fact.id for fact, _ in chosen], self.stand())

    def stand(self):
        return standing(list(self.told.values()), [fact for fact, _ in self.under_way])

    def ended(self, now, whole, unsure, stood):
        if not whole:
            self.new = self.under_way + self.new
            self.failed += 1
            self.not_before = now + self.FAILED_S[min(self.failed, len(self.FAILED_S)) - 1]
        else:
            self.failed = 0
            for id in self.late:
                self.waits.pop(id, None)
            self.new = [one for one in self.under_way if one[0].id not in stood] + self.new
            for fact, _ in (one for one in self.under_way if one[0].id in stood):
                self.told[fact.id] = fact
                if fact.id in unsure:
                    self.doubts[fact.id] = self.doubts.get(fact.id, 0) + 1
                    if self.doubts[fact.id] <= len(self.UNSURE_S):
                        self.look_again.append((now + self.UNSURE_S[self.doubts[fact.id] - 1], fact))
        self.under_way = []

    def did(self, now, ids):
        self.acted_by |= set(ids)

    def says(self, now, waits):
        self.places = [wait.id for wait in waits if wait.kind == "place"]
        for wait in (wait for wait in waits if wait.kind != "place"):
            if not wait.waits_for:  # When it looks up again: the newest word alone.
                self.waits = {id: one for id, one in self.waits.items() if one.waits_for}
            came = [fact for fact, _ in self.new if wait.waits_for and fact.of == wait.waits_for]
            self.new = [(fact, why or fact in came) for fact, why in self.new]  # While the thought ran.
            if not came:
                self.waits[wait.id] = wait
                self.own.add(wait.id)

    def looks(self, now):
        places, self.places = self.places, []
        return places

    def keeps(self):
        return dict(self.told), dict(self.waits), set(self.own)

    def takes_up(self, kept):
        self.told, self.waits, self.own = kept

    def lets_out(self, now):
        out, self.out = self.out, False
        return out


DESIGNS = [ByTheClock, NowAgainstBefore, AtEachChange, AListOfWhatHappened]


def given(path):
    spec = importlib.util.spec_from_file_location("given", path)
    module = importlib.util.module_from_spec(spec)
    sys.modules.setdefault("when_to_ask", sys.modules[__name__])
    spec.loader.exec_module(module)
    return module.Design


def main(args):
    if args[:1] == ["--rows"]:
        case = next(case for case in CASES if args[1] in case.name)
        for fact in case.facts:
            print(fact)
        print({name: value for name, value in vars(case).items() if name != "facts" and value})
        return 0
    if args[:1] == ["--json"]:
        print(json.dumps([asdict(case) for case in CASES], indent=1))
        return 0
    designs = [given(args[0])] if args else DESIGNS
    bad = 0
    for design in designs:
        rows = [(case, *played(case, design())) for case in CASES]
        wrong = [(case, asked, faults(case, asked, looks, outs)) for case, asked, looks, outs in rows]
        right = sum(not found for *_, found in wrong)
        print(f"\n{design.__name__}: {right} of {len(CASES)} cases right, {sum(len(asked) for _, asked, _ in wrong)} questions "
              f"and {sum(len(looks) for _, _, looks, _ in rows)} looks in all")
        for case, asked, found in wrong:
            if found:
                print(f"  {case.name} ({case.by}; {len(asked)} asked): {'; '.join(found[:3])}{' ...' if len(found) > 3 else ''}")
        bad += right < len(CASES)
    return bool(args and bad)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
