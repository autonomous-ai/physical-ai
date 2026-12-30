"""The PM's page, version 1, with ten sentences changed: each one mends just the cases it's named for (`page_1_test.py`)."""
import page_1
from when_to_ask import ROOM


class Design(page_1.Design):
    FIRST = True  # 13: what it was begun for stands first in it, and what nobody awaits begins no next one.
    SAME = True  # 12: a touch ends no question that is about a touch already.
    RIGHT = True  # 7: something it was told and that is put right is awaited; what it was never told and is known not to be so is struck out.
    TALK = True  # 7, 12: a talk is one thing, and thought about once it's over. A sentence the talk answers by itself begins no thought and ends none.
    RINGS = True  # 7: a timer that rings says so by itself. That nobody has answered it is awaited.
    PAUSE = True  # 15: what is new and always awaited doesn't wait for the pause behind a failed one.
    BROKE = True  # 7: so are its own act and words that didn't end as meant.
    MATTERS = True  # 17: the look also says whether somebody should do something about it now, and that is awaited.
    CLOSER = True  # 18: not sure: the same spot is looked at once more at once, closer. Then it stays open.
    ROOM_COMES = True  # 8: what waits for nothing but room goes out by itself, without a question.

    def __init__(self):
        super().__init__()
        self.closer, self.out = set(), False

    def knows(self, now, fact):
        self.out |= fact.lets_out and self.ROOM_COMES
        if self.RIGHT and fact.puts_right and fact.puts_right not in self.told and fact.puts_right not in {one.id for one in self.under_way}:
            self.untold = [one for one in self.untold if one.id != fact.puts_right]
            return
        cut = self.cut
        super().knows(now, fact)
        if self.TALK and fact.talks:
            self.awaited.discard(fact.id)
            self.cut = cut
        if self.RINGS and fact.kind == "timer":
            self.awaited.discard(fact.id)
        if self.RINGS and fact.kind == "unanswered":
            self.awaited.add(fact.id)
        if self.PAUSE and fact.id in self.awaited and fact.kind in page_1.ALWAYS:
            self.not_before = now
        if self.TALK and fact.talk_over:
            self.awaited.add(fact.id)
        if self.RIGHT and fact.puts_right or self.BROKE and fact.kind == "own" and not fact.meant:
            self.awaited.add(fact.id)
        if self.SAME and self.cut and fact.kind == "touch" and "touch" in {one.kind for one in self.under_way}:
            self.cut = False

    def looked(self, now, id, sure):
        fact = self.looking[id]
        super().looked(now, id, sure)
        if self.CLOSER and not sure and id not in self.closer:
            self.closer.add(id)
            self.to_look.append(fact)
        if self.MATTERS and sure and fact.matters:
            self.awaited.add(id)

    def asks(self, now):
        if not self.FIRST:
            return super().asks(now)
        awaited = set(self.awaited)
        ask = super().asks(now)
        if ask:
            self.awaited = awaited
            ready = [fact for fact in self.untold if fact.id not in self.halves]
            self.under_way = sorted(sorted(ready, key=lambda fact: -fact.at), key=lambda fact: fact.id not in awaited)[:ROOM]
            ask = self.ask()
        return ask

    def lets_out(self, now):
        out, self.out = self.out, False
        return out
