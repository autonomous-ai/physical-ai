"""The PM's page, version 2 (#13196, 8218784265), as a design for when_to_ask.py: each line by the page's own number, and nothing added to it.

The changes below are no part of the page: each is off, and mends just the cases `page_2_test.py` names for it."""
from when_to_ask import ROOM, Ask, standing
from when_to_ask import Design as Any

ALWAYS = {"touch", "danger", "bang", "comes", "goes", "turns", "unanswered"}  # 7; words come with their answer.
CUTS = {"danger", "stop", "words"}  # 12
AGAIN_S = (0, 5, 15, 30)  # 15: "at once, then after a growing pause". How it grows the page leaves open.


class Design(Any):
    ONE_TALK = False  # 7: a talk is one thing, thought about once it's over, as line 1 has it; not each exchange.
    NO_ANSWER = False  # 7: that no answer comes any more is as good as the answer (Hearing).
    BROKE = False  # 7: so are its own words and acts that broke off or never began.
    LATER = False  # 14: what an entry says later goes along with the next, and begins one only if that itself is of 7 (Hearing).
    REST = False  # 13: what nobody awaits and doesn't fit begins no next call (Quiet 2).
    WAITS_STAY = False  # 8: a wait stays until it has come, is over, or a thought takes it back; not until the next thought (Quiet 2).
    ROOM_COMES = False  # 8: what waits for nothing but room goes out by itself (Builder 4, Quiet).
    FIRST_SEEN = False  # 17: a spot with nothing to hold it against isn't "new to me here": it's known now, and begins no thought (Welcome).
    LIGHT = False  # 16: what differs only by the lamp's own light is as it was (Light).
    CLOSER = False  # 18: not sure: the same spot is looked at once more at once, closer. Then it stays open.

    def __init__(self):
        self.untold, self.told, self.late = [], {}, []  # 1, 14; the waits whose hour is why it asks.
        self.awaited, self.halves = set(), set()
        self.asked_for, self.waits = {}, {}  # 9 and 10; 8.
        self.to_look, self.looking, self.understood, self.closer = [], {}, set(), set()
        self.under_way, self.failed, self.not_before, self.cut, self.was_cut, self.values, self.out = [], 0, 0, False, False, {}, False

    def begins(self, fact):  # 7
        if fact.kind == "words":
            return not fact.talks  # One that no talk answers; else its answer counts.
        if fact.answers:
            return not self.ONE_TALK
        return (fact.kind in ALWAYS or self.ONE_TALK and fact.talk_over or self.NO_ANSWER and fact.kind == "no answer"
                or self.BROKE and fact.kind == "own" and not fact.meant)

    def on_the_list(self, fact):
        every = list(self.asked_for.values()) + list(self.waits.values())
        first = self.told.get(fact.later_of or fact.puts_right)
        begins = self.begins(fact) and not (self.LATER and fact.kind == "touch" and first)
        if first and not (self.LATER and fact.later_of):
            begins |= self.begins(first)  # 14: "it's untold again", and what it is of begins one.
        self.untold.append(fact)
        if begins or any(wait.waits_for == fact.of for wait in every):  # 8, 9, 10
            self.awaited.add(fact.id)
            self.cut |= bool(self.under_way) and fact.kind in CUTS

    def knows(self, now, fact):
        self.halves.discard(fact.half_of)
        self.out |= fact.lets_out and self.ROOM_COMES
        if self.LIGHT and fact.lit:
            return
        if fact.kind == "worded" or fact.sways or fact.kind == "seen" and fact.like in self.understood:  # 2, 3, 16
            return
        if fact.id in self.told or fact.id in self.understood or any(one.id == fact.id for one in self.untold):  # 6
            return
        if fact.puts_right and fact.puts_right not in {*self.told, *(one.id for one in self.under_way)}:  # 1: the entry is put right, and nobody was told.
            self.untold = [one for one in self.untold if one.id != fact.puts_right]
            return
        if fact.margin:  # 3
            was = self.values.get(fact.of)
            if was is not None and abs(fact.value - was) < fact.margin:
                return
            self.values[fact.of] = fact.value
        if fact.kind == "seen":  # 16
            self.to_look.append(fact)
            return
        if fact.waits_for:
            self.asked_for[fact.id] = fact
        if fact.more:
            self.halves.add(fact.id)
        self.on_the_list(fact)
        if fact.id in self.awaited and self.begins(fact):  # 15
            self.not_before = now
        self.over(fact.ends)

    def over(self, id):
        self.asked_for.pop(id, None)
        self.waits.pop(id, None)

    def looks(self, now):
        begun, self.to_look = self.to_look, []
        self.looking.update({fact.id: fact for fact in begun})
        return [fact.id for fact in begun]

    def looked(self, now, id, sure):
        fact = self.looking.pop(id)
        if sure:
            self.understood.add(id)
            self.on_the_list(fact)
            if not (fact.small or fact.lit or self.FIRST_SEEN and fact.first):  # 7, 17: new to it here, or not what it would have expected.
                self.awaited.add(id)
            self.over(fact.ends)
        elif self.CLOSER and id not in self.closer:  # else 18: it stays open until that spot is seen better, a fact of its own.
            self.closer.add(id)
            self.to_look.append(fact)

    def asks(self, now):
        late = [wait for wait in (*self.asked_for.values(), *self.waits.values()) if wait.due is not None and now >= wait.due]  # 6, 8
        ready = [fact for fact in self.untold if fact.id not in self.halves]
        if now < self.not_before or not (late or any(fact.id in self.awaited for fact in ready)):  # 11
            return None
        self.late = [wait.id for wait in late]
        ready.sort(key=lambda fact: (fact.kind != "danger", fact.id not in self.awaited, -fact.at if self.REST else fact.at))  # 13
        self.under_way = ready[:ROOM]
        if not self.REST:
            self.awaited |= {fact.id for fact in ready[ROOM:]}  # 13: "what doesn't fit begins the next call"
        waits = [id for id in self.waits if id in self.late]
        return Ask([fact.id for fact in self.under_way], standing(list(self.told.values()), self.under_way) + waits)

    def cuts(self, now):
        self.was_cut, self.cut = self.cut, False
        return self.was_cut

    def ended(self, now, whole, unsure, stood):
        if whole:  # 14
            self.told.update({fact.id: fact for fact in self.under_way if fact.id in stood})
            for id in self.late:
                self.over(id)
            self.untold = [fact for fact in self.untold if fact.id not in stood]
            self.failed = 0
        elif not self.was_cut:  # 15; one that was ended for something else has not failed.
            self.not_before = now + AGAIN_S[min(self.failed, len(AGAIN_S) - 1)]
            self.failed += 1
        self.under_way, self.was_cut = [], False

    def says(self, now, waits):  # 8: "what the last thought waits for"
        if not self.WAITS_STAY:
            self.waits = {}
        self.waits.update({wait.id: wait for wait in waits})

    def keeps(self):  # 6
        return self.told, self.untold, self.awaited, self.asked_for, self.waits, self.understood

    def takes_up(self, kept):
        self.told, self.untold, self.awaited, self.asked_for, self.waits, self.understood = kept

    def lets_out(self, now):
        out, self.out = self.out, False
        return out
