"""The PM's page, version 3 (#13196, 8218945541), as a design for when_to_ask.py: each line by the page's own number, and nothing added to it.

The changes below are no part of the page: each is off, and mends just the cases `page_3_test.py` names for it."""
from when_to_ask import ROOM, Ask, standing
from when_to_ask import Design as Any

ALWAYS = {"touch", "danger", "bang", "comes", "goes", "turns", "unanswered", "no answer"}  # 7
CUTS = {"danger", "stop", "words"}  # 12
AGAIN_S = (0, 5, 15, 30)  # 14: "the pause". How long it is the page leaves open.


class Design(Any):
    RIGHT = False  # 11: what it was told and wasn't so, put right, begins one. More about what was so goes along.
    ROOM_COMES = False  # 5, 8: what it made up and waits only for room goes out with it, and no thought is begun for that.
    WAKING = False  # 10, 16: a spot with nothing to hold it against is known now, and isn't "new to me here".
    PLACE = False  # 8: the answer to "where is it?" is for the head, and begins no thought.
    ONE_HOUR = False  # 9: when it looks up again is one hour, and the newest thought's word takes the place of the one before.
    CAME = False  # 8: what came while the thought ran that now says it waits for it has come, and begins the next one.
    DONE = False  # 8: what a thought waits for has come, so its hour is over too.
    NO_ANSWER = False  # 14, 16: a look that brought no answer at all isn't "not sure": it's asked again behind the pause.

    def __init__(self):
        self.untold, self.told, self.late = [], {}, []  # 1, 14; the waits whose hour is why it asks.
        self.awaited, self.halves = set(), set()
        self.later = []  # Looks that brought no answer, and when they are asked again.
        self.asked_for, self.waits = {}, {}  # 8: set by a person or a skill; by a thought.
        self.to_look, self.looking, self.understood, self.closer = [], {}, set(), set()
        self.under_way, self.failed, self.not_before, self.cut, self.was_cut, self.values, self.out = [], 0, 0, False, False, {}, False

    def begins(self, fact):  # 7
        if fact.kind == "words":
            return not fact.talks  # "One that hands something over"; else the talk is thought about once it's over.
        return fact.kind in ALWAYS or fact.talk_over or fact.kind == "own" and not fact.meant

    def on_the_list(self, fact):
        self.untold.append(fact)
        later = fact.kind == "touch" and fact.later_of  # 11: that a hand strokes is a later word on the hand, and no new one.
        every = list(self.asked_for.values()) + list(self.waits.values())
        right = self.RIGHT and fact.puts_right in self.told
        if self.begins(fact) and not later or right or any(wait.waits_for == fact.of for wait in every):  # 7, 8, 10
            self.awaited.add(fact.id)
            self.cut |= bool(self.under_way) and fact.kind in CUTS  # 12

    def knows(self, now, fact):
        self.halves.discard(fact.half_of)
        self.out |= fact.lets_out and self.ROOM_COMES
        if fact.kind == "worded" or fact.sways or fact.lit or fact.kind == "seen" and fact.like in self.understood:  # 2, 3, 15
            return
        if fact.id in self.told or fact.id in self.understood or any(one.id == fact.id for one in self.untold):  # 1, 6
            return
        if fact.puts_right and fact.puts_right not in {*self.told, *(one.id for one in self.under_way)}:  # 2: the entry is put right, and nobody was told.
            self.untold = [one for one in self.untold if one.id != fact.puts_right]
            return
        if fact.margin:  # 3
            was = self.values.get(fact.of)
            if was is not None and abs(fact.value - was) < fact.margin:
                return
            self.values[fact.of] = fact.value
        if fact.kind == "seen":  # 15
            self.to_look.append(fact)
            return
        if fact.waits_for:
            self.asked_for[fact.id] = fact
        if fact.more:
            self.halves.add(fact.id)
        self.on_the_list(fact)
        self.come(fact)
        if fact.id in self.awaited and self.begins(fact):  # 14
            self.not_before = now
        self.over(fact.ends)

    def come(self, fact):
        if self.DONE:
            self.waits = {id: wait for id, wait in self.waits.items() if not wait.waits_for or wait.waits_for != fact.of}

    def over(self, id):
        self.asked_for.pop(id, None)
        self.waits.pop(id, None)

    def looks(self, now):
        begun, self.to_look = self.to_look + [fact for at, fact in self.later if now >= at], []
        self.later = [(at, fact) for at, fact in self.later if now < at]
        self.looking.update({fact.id: fact for fact in begun})
        return [fact.id for fact in begun]

    def looked(self, now, id, sure):
        fact = self.looking.pop(id)
        if sure:
            self.understood.add(id)
            self.on_the_list(fact)
            if not (fact.small or self.WAKING and fact.first or self.PLACE and fact.kind == "place"):  # 7, 16: new to it here.
                self.awaited.add(id)
            self.over(fact.ends)
            self.come(fact)
        elif sure is None and self.NO_ANSWER:
            self.later.append((now + AGAIN_S[1], fact))
        elif id not in self.closer:  # 16: once more, closer; then it stays open.
            self.closer.add(id)
            self.to_look.append(fact)

    def asks(self, now):
        late = [wait for wait in (*self.asked_for.values(), *self.waits.values()) if wait.due is not None and now >= wait.due]  # 8, 9
        ready = [fact for fact in self.untold if fact.id not in self.halves]
        if now < self.not_before or not (late or any(fact.id in self.awaited for fact in ready)):  # 11
            return None
        self.late = [wait.id for wait in late]
        ready.sort(key=lambda fact: (fact.kind != "danger", fact.id not in self.awaited, -fact.at))  # 13: what it was begun for, then the newest
        self.under_way = ready[:ROOM]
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
        elif not self.was_cut:  # 14; one that was ended for something else has not failed.
            self.not_before = now + AGAIN_S[min(self.failed, len(AGAIN_S) - 1)]
            self.failed += 1
        self.under_way, self.was_cut = [], False

    def says(self, now, waits):  # 8, 9: each stands by itself until it has come, or its time.
        for wait in waits:
            if wait.kind == "place":  # 8: "to name a thing is to wait for its place", and 17: that question goes behind the naming.
                self.to_look.append(wait)
                continue
            if self.ONE_HOUR and not wait.waits_for:
                self.waits = {id: one for id, one in self.waits.items() if one.waits_for}
            came = [fact.id for fact in self.untold if self.CAME and wait.waits_for and fact.of == wait.waits_for]
            self.awaited |= set(came)
            if not came:
                self.waits[wait.id] = wait

    def keeps(self):  # 6
        return self.told, self.untold, self.awaited, self.asked_for, self.waits, self.understood

    def lets_out(self, now):
        out, self.out = self.out, False
        return out

    def takes_up(self, kept):
        self.told, self.untold, self.awaited, self.asked_for, self.waits, self.understood = kept
