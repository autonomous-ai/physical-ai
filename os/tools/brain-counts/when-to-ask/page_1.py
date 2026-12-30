"""The PM's page, version 1 (#13196, 8218594092), as a design for when_to_ask.py: each line by the page's own number, and nothing added to it."""
from when_to_ask import ROOM, Ask, standing
from when_to_ask import Design as Any

ALWAYS = {"words", "touch", "bang", "danger", "comes", "turns", "goes", "timer"}  # 7
CUTS = {"words", "touch", "danger"}  # 12
AGAIN_S = (0, 5, 15, 30)  # 15: "at once, then after a growing pause". How it grows the page leaves open.


class Design(Any):
    def __init__(self):
        self.untold, self.told, self.late = [], {}, []  # 1, 14; the wishes whose hour is why it asks
        self.awaited, self.waits, self.halves = set(), {}, set()
        self.to_look, self.looking, self.understood = [], {}, set()
        self.under_way, self.failed, self.not_before, self.cut, self.was_cut, self.values = [], 0, 0, False, False, {}

    def on_the_list(self, fact):
        self.untold.append(fact)
        wanted = any(wish.waits_for == fact.of for wish in self.waits.values())  # 8, 9, 10
        if fact.kind in ALWAYS or wanted:
            self.awaited.add(fact.id)
            self.cut |= bool(self.under_way) and fact.kind in CUTS

    def knows(self, now, fact):
        self.halves.discard(fact.half_of)
        if fact.kind == "worded" or fact.sways:  # 2, 3
            return
        if fact.id in self.told or fact.id in self.understood or any(one.id == fact.id for one in self.untold):  # 6
            return
        if fact.margin:  # 3
            was = self.values.get(fact.of)
            if was is not None and abs(fact.value - was) < fact.margin:
                return
            self.values[fact.of] = fact.value
        if fact.kind == "seen":  # 16
            if fact.like not in self.understood or not fact.like:
                self.to_look.append(fact)
            return
        if fact.waits_for:
            self.waits[fact.id] = fact
        if fact.more:
            self.halves.add(fact.id)
        self.on_the_list(fact)
        self.waits.pop(fact.ends, None)

    def looks(self, now):
        begun, self.to_look = self.to_look, []
        self.looking.update({fact.id: fact for fact in begun})
        return [fact.id for fact in begun]

    def looked(self, now, id, sure):
        fact = self.looking.pop(id)
        if sure:  # 17; else 18: it stays open until that spot is seen better, which comes as a fact of its own.
            self.understood.add(id)
            self.on_the_list(fact)
            self.waits.pop(fact.ends, None)

    def asks(self, now):
        late = [wish for wish in self.waits.values() if wish.due is not None and now >= wish.due]
        ready = [fact for fact in self.untold if fact.id not in self.halves]
        if now < self.not_before or not (late or any(fact.id in self.awaited for fact in ready)):  # 11
            return None
        self.late = [wish.id for wish in late]
        self.under_way = sorted(ready, key=lambda fact: fact.at)[:ROOM]  # 13
        self.awaited |= {fact.id for fact in ready[ROOM:]}  # 13, "what doesn't fit begins the next call"
        return self.ask()

    def ask(self):
        return Ask([fact.id for fact in self.under_way], standing(list(self.told.values()), self.under_way))  # 13, "what stands still"

    def cuts(self, now):
        self.was_cut, self.cut = self.cut, False
        return self.was_cut

    def ended(self, now, whole, unsure, stood):
        if whole:  # 14
            self.told.update({fact.id: fact for fact in self.under_way if fact.id in stood})
            for id in self.late:
                self.waits.pop(id, None)
            self.untold = [fact for fact in self.untold if fact.id not in stood]
            self.failed = 0
        elif not self.was_cut:  # 15; one that was ended for something else has not failed.
            self.not_before = now + AGAIN_S[min(self.failed, len(AGAIN_S) - 1)]
            self.failed += 1
        self.under_way, self.was_cut = [], False

    def keeps(self):  # 6
        return self.told, self.untold, self.awaited, self.waits, self.understood

    def takes_up(self, kept):
        self.told, self.untold, self.awaited, self.waits, self.understood = kept
