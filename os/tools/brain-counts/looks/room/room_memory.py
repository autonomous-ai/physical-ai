#!/usr/bin/env python3
"""Does the lamp know its own room? Each picture is held against EVERY view it remembers, not against the last one of the same stand of the arm (the PM, 1 January, #13392, L).

    see(picture, seconds) -> None                              nothing to ask, nothing to tell
                             ("new", share, past, spot)        something none of its views shows, and it has been still for `rest`: ONE look, at this spot
                             ("back", share, past, spot)       a spot is in a state it has been in before: told in the words of then, no model asked

How, in five steps, on a small grey picture (the lamp's glimpses, 160x120; here 128x96):
1. Where do the remembered views lie under this one? By the picture itself: phase correlation against all of them, the `top` highest are tried (and the two newest as they lie).
   On the lamp the joints say it first: a radian of `base_yaw` or `head_roll` moves the picture by 0.46 of its width, of `shoulder` by -0.52, `elbow` 0.58, `head_pitch` -0.57 of its height
   (3,051 pairs of its own pictures; what's left over is 0.002 and 0.005). So only views that can reach this one need trying.
2. A view counts only where it lies right: more than `trust` of what both show must be alike. A wide lens, and an arm that lifts, move near things against far ones, so each spot may lie
   up to `off` pixels aside.
3. Alike is structure and contrast (the second part of SSIM, windows of an eighth of the height), never brightness: a lamp turned up is no news.
4. A spot is known if ANY view that lies right shows it so. What none shows is new. What lies past every view is new as well (`past`): the strip its head has never been at.
5. New counts only once it has been still for `rest` seconds: a hand that moves isn't a thing, the cup it leaves behind is. Then the view is remembered.

What it remembers, since Mirror PM's `what_it_loses.py` (8262080289, 1 January; Look-up):
- A view vouches only for what was known and for the spot that was asked about, whole. What was unlike beside it, a second thing put down a moment later, it doesn't: that stays new.
- A spot keeps its states, each by the views that show it so: as it was before anything came, with the cup, without. Whenever it is in another than last that is told, however often. Which one it is in
  the points say in which the two differ; the most of a spot is what lies around the thing and is the same in both.
- A view lies in one place, where it fits best. What it shows of a spot it shows with all that lies around it in the window: cut off at its own edge the same table looked another, and the rim of each turn
  was a "thing" that came and went.

It keeps no words and knows no people. A spot that shows somebody is not to be remembered as the room: on the lamp the eyes' boxes are cut out before (Look-up, 8261338524).
Not in it: the model's answer. On the lamp a spot is understood only once its look has an answer.   Needs numpy and opencv."""
import cv2
import numpy as np

FLAT = 60.0                                                            # so that two empty spots are alike, whatever their grain


class View:
    def __init__(self, grey, at, box, window):
        self.at, self.shows, self.states = at, None, {}                # which points it vouches for; {spot: (its points here, which state)}
        self.grey = cv2.GaussianBlur(grey.astype(np.float32), (3, 3), 0)
        plain = (self.grey - self.grey.mean()) / (self.grey.std() + 4)
        self.waves = np.fft.rfft2(plain * window).astype(np.complex64)
        self.mean = cv2.boxFilter(self.grey, -1, (box, box))
        self.spread = np.maximum(cv2.boxFilter(self.grey * self.grey, -1, (box, box)) - self.mean ** 2, 0)

    def with_margin(self, y, x):                                       # then a shift is a cut and costs nothing
        edge = lambda a, v: cv2.copyMakeBorder(a, y, y, x, x, cv2.BORDER_CONSTANT, value=v)
        self.wide = edge(self.grey, 0), edge(self.mean, -1), edge(self.spread, 0)
        return self


class Room:
    def __init__(self, high, wide, like=.45, area=.003, rest=1.0, keep=150, top=6, off=2, trust=.6, still=.6):
        self.high, self.wide, self.like, self.area, self.rest, self.keep, self.top, self.trust, self.still = high, wide, like, area, rest, keep, top, trust, still
        self.box = max(5, (high // 8) | 1)
        self.rim = (self.box // 2) | 1                                 # what is narrower lies along a thing and is none
        self.window = np.outer(np.hanning(high), np.hanning(wide)).astype(np.float32)
        self.asides = [(y, x) for y in range(-off, off + 1, 2) for x in range(-off, off + 1, 2)]
        self.y, self.x = int(high * .6) + off + 1, int(wide * .6) + off + 1
        self.views, self.waves, self.before = [], None, None
        self.spots = {}                                                # {spot: [the state it's in, how many it has had, since when it's known, how long it has looked like another]}

    def remember(self, view):
        self.views.append(view.with_margin(self.y, self.x))
        self.waves = view.waves[None] if self.waves is None else np.concatenate([self.waves, view.waves[None]])
        self.views, self.waves = self.views[-self.keep:], self.waves[-self.keep:]

    def lies(self, view, waves, top):
        """[(which view, rows, columns)]: how far each of the best lies aside"""
        both = waves * np.conj(view.waves)
        peaks = np.fft.irfft2(both / (np.abs(both) + 1e-6), s=(self.high, self.wide)).reshape(len(waves), -1)
        found = []
        for which in np.argsort(-peaks.max(1))[:top]:
            y, x = divmod(int(peaks[which].argmax()), self.wide)
            found.append((int(which), y - self.high if y > self.high // 2 else y, x - self.wide if x > self.wide // 2 else x))
        return found

    def alike(self, view, other, y, x):
        """for each spot, how much of `other`, so far aside, is in `view`: 1 the same, 0 nothing, -1 it doesn't reach there"""
        cut = np.s_[self.y + y:self.y + y + self.high, self.x + x:self.x + x + self.wide]
        grey, mean, spread = (a[cut] for a in other.wide)
        together = cv2.boxFilter(view.grey * grey, -1, (self.box, self.box)) - view.mean * mean
        out = (2 * together + FLAT) / (view.spread + spread + FLAT)
        if y or x:                                                     # only what it shows with all that lies around it in the window
            out[cv2.dilate((mean < 0).astype(np.uint8), np.ones((self.box, self.box), np.uint8)) > 0] = -1
        return out

    def best(self, view, other, y, x):
        near = [(y + a, x + b) for a, b in self.asides if abs(y + a) < self.y and abs(x + b) < self.x]
        return np.maximum.reduce([self.alike(view, other, *aside) for aside in near])

    def moved(self, a, y, x):
        return cv2.warpAffine(a, np.float32([[1, 0, -x], [0, 1, -y]]), (self.wide, self.high), flags=cv2.INTER_NEAREST) if y or x else a

    def see(self, grey, at):
        view, size = View(grey, at, self.box, self.window), (self.high, self.wide)
        if not self.views:
            self.remember(view)
            self.before, self.new = view, np.zeros(size, np.float32)
            return "new", 1., 1., None
        many = len(self.views)
        shown, lie = {}, {}
        for which, y, x in self.lies(view, self.waves, self.top) + [(w, 0, 0) for w in range(max(0, many - 2), many)]:
            if abs(y) > self.high * .6 or abs(x) > self.wide * .6:
                continue
            likeness = self.best(view, self.views[which], y, x)
            reached = likeness >= 0
            right = float((likeness[reached] > self.like).mean()) if reached.mean() >= .15 else 0
            if right < self.trust:
                continue
            if self.views[which].shows is not None:
                likeness = np.where(self.moved(self.views[which].shows, y, x) > 0, likeness, -1)
            if which not in lie or right > lie[which][2]:
                lie[which], shown[which] = (y, x, right), likeness         # a view lies in one place only, where it fits best
        known = np.maximum.reduce([np.full(size, -1, np.float32), *shown.values()])
        if not hasattr(self.before, "wide"):
            self.before.with_margin(self.y, self.x)
        (_, y, x), = self.lies(view, self.before.waves[None], 1)
        follows = abs(y) < self.y - 3 and abs(x) < self.x - 3
        same = self.alike(view, self.before, 0, 0)
        if follows and (y or x):
            same = np.maximum(same, self.alike(view, self.before, y, x))
        since, self.before = max(0., at - self.before.at), view
        older = lambda a: self.moved(a, y, x) if follows else 0
        still, unlike = same > self.still, known < self.like
        self.new = np.where(unlike & still, older(self.new) + since, 0).astype(np.float32)
        here = self.where(shown, lie)
        inner = np.s_[self.box // 2:-(self.box // 2), self.box // 2:-(self.box // 2)]
        ripe = np.zeros(size, np.uint8)
        ripe[inner] = cv2.morphologyEx((self.new[inner] >= self.rest).astype(np.uint8), cv2.MORPH_OPEN, np.ones((3, 3), np.uint8))
        strip = (ripe > 0) & (known < 0)                               # past all it remembers: a place it has never been at, once it's wider than the window
        wide = cv2.morphologyEx(strip.astype(np.uint8), cv2.MORPH_OPEN, np.ones((self.box, self.box), np.uint8))
        ripe[strip & (wide == 0)] = 0
        share, past = float(ripe[inner].mean()), float((ripe[inner] & (known[inner] < 0)).mean())
        if share >= self.area:                                         # NEW: one look, for all that is still there and unlike in one piece with it
            _, piece = cv2.connectedComponents((unlike & still).astype(np.uint8))
            whole = np.isin(piece, np.unique(piece[ripe > 0])) & (piece > 0) | (cv2.dilate(ripe, np.ones((self.box, self.box), np.uint8)) > 0)
            view.shows = self.vouches(unlike & ~whole)
            if past < .5 * share:
                spot = cv2.dilate(ripe, np.ones((5, 5), np.uint8))
                of = next((one for one, (points, _) in here.items() if (points & spot).sum() > .3 * min(points.sum(), spot.sum())), None)
                if of is None:
                    of = max(self.spots, default=0) + 1
                    self.spots[of] = [0, 1, at, 0.]
                    for which, (a, b, _) in lie.items():
                        self.belongs(which, of, spot, a, b, 0)
                state = self.spots[of]
                state[0], state[1], state[3] = state[1], state[1] + 1, 0.
                here[of] = spot, {}
            self.settle(view, here, of if past < .5 * share else None)
            self.new[:] = 0
            return "new", share, past, ripe
        for of, (points, like) in here.items():                        # BACK: a spot is in another of its states
            now, many, _, waited = state = self.spots[of]
            other, best = self.other(points > 0, now, like) if still[points > 0].mean() > .6 else (False, now)
            state[3] = waited + since if other else 0.
            if state[3] >= self.rest:
                state[0], state[3] = best, 0.
                view.shows = self.vouches(unlike)
                self.settle(view, here, of)
                return "back", float(points.mean()), 0., points
        return None

    def vouches(self, open_):
        """all but what is unlike and wasn't asked about, where that is as large as a thing: a rim a few points wide is none"""
        thing = cv2.morphologyEx(open_.astype(np.uint8), cv2.MORPH_OPEN, np.ones((self.rim, self.rim), np.uint8))
        return (cv2.dilate(thing, np.ones((3, 3), np.uint8)) == 0).astype(np.uint8)

    def other(self, points, now, like):
        """whether the spot is in another state than last, and in which: by the points where the two differ, as most of a spot is what lies around the thing"""
        best = max(like, key=lambda state: (like[state][points] >= self.like).mean(), default=now)
        if best == now:
            return False, now
        shows = like[best][points] >= self.like
        if now not in like:
            return shows.mean() >= .9, best
        did = like[now][points] >= self.like
        return (shows & ~did).mean() >= .25 and (did & ~shows).mean() <= .05, best

    def belongs(self, which, of, points, y, x, state):
        """that `points` of this picture, so far aside in that view, are a spot there, in that state"""
        there = self.moved(points, -y, -x)
        if there.sum() > .6 * points.sum():
            self.views[which].states[of] = there, state

    def settle(self, view, here, told):
        """remembers it, with the spots it shows as they are now"""
        for of, (points, like) in here.items():                        # another may be about to be told: this picture shows how it is, and not how it was told last
            now = self.spots[of][0]
            other, best = self.other(points > 0, now, like)
            if of == told or other or now in like and (like[now][points > 0] >= self.like).mean() >= .9:
                view.states[of] = points, best if other and of != told else now
        self.remember(view)

    def where(self, shown, lie):
        """{spot: (its points in this picture, {state: how well each point is like that})}, for those that can be seen whole"""
        points = {}
        for which in sorted(shown):
            for of, (there, _) in self.views[which].states.items():
                here = self.moved(there, *lie[which][:2])
                if here.sum() > .6 * there.sum():
                    points[of] = here
        out = {}
        for of, here in points.items():
            like = {}
            for which, likeness in shown.items():
                view = self.views[which]
                if of not in view.states and view.at < self.spots[of][2]:          # as it was before anything came there
                    self.belongs(which, of, here, *lie[which][:2], 0)
                if of in view.states:
                    if (likeness[here > 0] >= 0).mean() > .6:
                        state = view.states[of][1]
                        whole = lambda one: float((one[here > 0] >= self.like).mean())
                        if state not in like or whole(likeness) > whole(like[state]):      # one view by itself: of several each point finds one it's like
                            like[state] = likeness
            out[of] = here, like
        return out


def test():
    noise = np.random.default_rng(1)
    room = cv2.GaussianBlur(noise.uniform(0, 255, (200, 300)).astype(np.float32), (0, 0), 4)
    room = np.clip((room - room.mean()) * 6 + 128, 0, 255)
    cup = room.copy()
    cup[95:113, 150:164] = 235
    cup[95:113, 150:156] = 20
    look = lambda place, y, x: place[y:y + 96, x:x + 128].astype(np.uint8)
    lamp, at, asked = Room(96, 128), 0., []
    turns = [(50, 80), (50, 88), (56, 70), (46, 95), (50, 80)]
    for place, name in ((room, "empty"), (room, "again"), (cup, "cup"), (cup, "cup again"), (room, "gone"), (room, "gone again")):
        for y, x in turns:
            for _ in range(5):
                at += .5
                told = lamp.see(look(place, y, x), at)
                if told:
                    asked.append((name, told[0]))
    assert [a for a in asked if a[0] == "again"] == [], asked                       # a known room, its head turning: nothing
    assert asked.count(("cup", "new")) == 1, asked                                  # the cup: one look
    assert [a for a in asked if a[0] == "cup again"] == [], asked
    assert ("gone", "back") in asked and ("gone", "new") not in asked, asked        # gone: told, and no look
    assert [a for a in asked if a[0] == "gone again"] == [], asked
    dark = lamp.see((look(room, 50, 80) * .6).astype(np.uint8), at + .5), lamp.see((look(room, 50, 80) * .6).astype(np.uint8), at + 2)
    assert dark == (None, None), dark                                               # its light goes down: nothing
    print("test: green")


if __name__ == "__main__":
    test()
