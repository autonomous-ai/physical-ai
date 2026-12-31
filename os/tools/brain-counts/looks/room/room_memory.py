#!/usr/bin/env python3
"""Does the lamp know its own room, and how each person has been sitting? Each picture is held against EVERY view it remembers, not against the last one of the same stand of the arm
(the PM, 1 January, #13392, L).

    Room.see(picture, seconds, people) -> None                  nothing to ask, nothing to tell
                             ("new", share, past, spot)        something none of its views shows, and it has been still for `rest`: ONE look, at this spot
                             ("back", share, past, spot)       a thing it had found is gone, the spot is as it was before: told, no model asked
    Person.see(picture, box, seconds) -> "first" | "new" | None  somebody as they have not been seen since they came: ONE look, at them

How, on a small grey picture (the lamp's glimpses, 160x120; here 128x96):
1. Where do the remembered views lie under this one? By the picture itself: phase correlation against all of them, the `top` highest are tried (and the two newest as they lie).
   On the lamp the joints say it first: a radian of `base_yaw` or `head_roll` moves the picture by 0.46 of its width, of `shoulder` by -0.52, `elbow` 0.58, `head_pitch` -0.57 of its height
   (3,051 pairs of its own pictures; what's left over is 0.002 and 0.005). So only views that can reach this one need trying.
2. A view counts only where it lies right: more than `trust` of what both show must be alike. A wide lens, and an arm that lifts, move near things against far ones, so each spot may lie
   up to `off` pixels aside.
3. Alike is structure and contrast (the second part of SSIM, windows of an eighth of the height), never brightness: a lamp turned up is no news.
4. A spot is known if ANY view that lies right shows it so. What none shows is new. What lies past every view is new as well (`past`), and what lies on the `rim`, where a wide lens is
   bent and a thing is cut: both only once they are `edge` of the picture. Until then they STAY new, nothing is taken as known without a look.
   A bare wall or table where something was (`plain`: no contrast in it) is remembered and not asked: nothing is there to look at.
5. New counts only once it has been still for `rest` seconds: a hand that moves isn't a thing, the cup it leaves behind is. Then the view is remembered, with the spot. Only there can something be gone.
6. `people` are the eyes' boxes. What lies in them is watched, as things are put down before somebody, but it has to be still for `beside` seconds, and it is never the room: it says nothing of where
   a view lies, and nothing of the spot once they have moved. ON THE LAMP those spots of a view are wiped as whoever is in them goes. (Cutting the boxes out altogether lost 7 of 59 things.)

It keeps no words and knows nobody. Not in it: the model's answer. On the lamp a spot is understood only once its look has an answer. Needs numpy and opencv."""
import cv2
import numpy as np

FLAT = 60.0                                                            # so that two empty spots are alike, whatever their grain


class View:
    def __init__(self, grey, at, box, window, people=()):
        self.at, self.spot = at, None
        self.grey = cv2.GaussianBlur(grey.astype(np.float32), (3, 3), 0)
        self.somebody = np.zeros(grey.shape, bool)
        high, wide = grey.shape
        for x, y, w, h in people:                                      # half a window more on each side: what is compared there has some of them in it
            more = box // 2 + 1
            self.somebody[max(0, int(y * high) - more):int((y + h) * high) + more + 1, max(0, int(x * wide) - more):int((x + w) * wide) + more + 1] = True
        plain = (self.grey - self.grey.mean()) / (self.grey.std() + 4)
        self.waves = np.fft.rfft2(plain * window).astype(np.complex64)
        self.mean = cv2.boxFilter(self.grey, -1, (box, box))
        self.spread = np.maximum(cv2.boxFilter(self.grey * self.grey, -1, (box, box)) - self.mean ** 2, 0)

    def with_margin(self, y, x, half):                                 # then a shift is a cut and costs nothing
        edge = lambda a, v: cv2.copyMakeBorder(a, y, y, x, x, cv2.BORDER_CONSTANT, value=v)
        whole = np.full(self.mean.shape, -1, np.float32)               # half a window from its edge a view knows nothing: the window reaches past it
        whole[half:-half, half:-half] = self.mean[half:-half, half:-half]
        self.wide = edge(self.grey, 0), edge(whole, -1), edge(self.spread, 0)
        return self


class Room:
    def __init__(self, high, wide, like=.45, area=.003, rest=1.0, keep=150, top=6, off=2, trust=.5, still=.6, edge=.03, beside=2.5, rim=.15, plain=40.):
        self.high, self.wide, self.like, self.area, self.rest, self.keep, self.top, self.trust, self.still, self.edge, self.beside, self.plain = high, wide, like, area, rest, keep, top, trust, still, edge, beside, plain
        self.middle = np.zeros((high, wide), bool)                     # the rim of a wide lens is bent, and a thing there is cut
        self.middle[int(high * rim):high - int(high * rim), int(wide * rim):wide - int(wide * rim)] = True
        self.box = max(5, (high // 8) | 1)
        self.window = np.outer(np.hanning(high), np.hanning(wide)).astype(np.float32)
        self.asides = [(y, x) for y in range(-off, off + 1, 2) for x in range(-off, off + 1, 2)]
        self.y, self.x = int(high * .6) + off + 1, int(wide * .6) + off + 1
        self.views, self.waves, self.before = [], None, None

    def remember(self, view, spot=None):
        view.spot = spot
        self.views.append(view.with_margin(self.y, self.x, self.box // 2))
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
        out[mean < 0] = -1
        return out

    def best(self, view, other, y, x):
        near = [(y + a, x + b) for a, b in self.asides if abs(y + a) < self.y and abs(x + b) < self.x]
        return np.maximum.reduce([self.alike(view, other, *aside) for aside in near])

    def moved(self, a, y, x):
        return cv2.warpAffine(a, np.float32([[1, 0, -x], [0, 1, -y]]), (self.wide, self.high), flags=cv2.INTER_NEAREST) if y or x else a

    def see(self, grey, at, people=()):
        view, size = View(grey, at, self.box, self.window, people), (self.high, self.wide)
        room = ~view.somebody
        if not self.views:
            self.remember(view)
            self.before, self.new, self.gone = view, np.zeros(size, np.float32), np.zeros(size, np.float32)
            return "new", 1., 1., None
        many = len(self.views)
        shown, lie = {}, {}
        for which, y, x in self.lies(view, self.waves, self.top) + [(w, 0, 0) for w in range(max(0, many - 2), many)]:
            if abs(y) > self.high * .6 or abs(x) > self.wide * .6:
                continue
            likeness = self.best(view, self.views[which], y, x)
            theirs = self.moved(self.views[which].somebody.astype(np.uint8), y, x) > 0
            reached = (likeness >= 0) & room & ~theirs                 # where it lies, the room says and nobody in it
            right = float((likeness[reached] > self.like).mean()) if reached.mean() >= .15 else 0
            likeness = np.where(theirs & room, -1, likeness)           # what lay under somebody is no knowledge of the room; under them again it is
            if right < self.trust:
                continue
            if which not in lie or right > lie[which][2]:
                lie[which] = y, x, right
            shown[which] = np.maximum(shown[which], likeness) if which in shown else likeness
        if not lie and room.mean() < .3:                               # somebody fills the picture: too little of the room to say where it lies
            self.before, self.new, self.gone = view, np.zeros(size, np.float32), np.zeros(size, np.float32)
            return None
        known, gone = np.full(size, -1, np.float32), np.zeros(size, bool)
        for which in sorted(shown):                                    # old to new: a newer view has the last word on what is gone
            spot = self.views[which].spot
            if spot is not None:
                here = self.moved(spot, *lie[which][:2]) > 0
                gone |= here & (shown[which] < self.like) & (shown[which] >= 0) & (known >= self.like)
                gone &= ~(here & (shown[which] >= self.like))
            known = np.maximum(known, shown[which])
        if not hasattr(self.before, "wide"):
            self.before.with_margin(self.y, self.x, self.box // 2)
        (_, y, x), = self.lies(view, self.before.waves[None], 1)
        follows = abs(y) < self.y - 3 and abs(x) < self.x - 3
        same = self.alike(view, self.before, 0, 0)
        if follows and (y or x):
            same = np.maximum(same, self.alike(view, self.before, y, x))
        since, self.before = max(0., at - self.before.at), view
        older = lambda a: self.moved(a, y, x) if follows else 0
        self.new = np.where((known < self.like) & (same > self.still), older(self.new) + since, 0).astype(np.float32)
        self.gone = np.where(gone & (same > self.still) & room, older(self.gone) + since, 0).astype(np.float32)
        inner = np.s_[self.box // 2:-(self.box // 2), self.box // 2:-(self.box // 2)]
        need = np.where(room, self.rest, self.beside)                  # beside somebody, or before them, it has to lie still for longer: they move all the time
        for kind, ages in (("new", self.new), ("back", self.gone)):
            ripe = cv2.morphologyEx((ages[inner] >= need[inner]).astype(np.uint8), cv2.MORPH_OPEN, np.ones((3, 3), np.uint8))
            share, past = float(ripe.mean()), float((ripe & (known[inner] < 0)).mean())
            seen = float((ripe & (known[inner] >= 0) & self.middle[inner]).mean())
            if seen < self.area and share - seen < self.edge:
                continue
            spot = np.zeros(size, np.uint8)
            spot[inner] = ripe
            if kind == "new" and float(((view.spread > self.plain) & (spot > 0)).mean()) < self.area:       # a bare wall, a bare table: nothing is there to look at. Remembered, not asked
                self.remember(view)
                self.new[:], self.gone[:] = 0, 0
                return None
            if kind == "back":                                         # told once
                for which, (a, b, _) in lie.items():
                    old = self.views[which]
                    if old.spot is not None and (self.moved(old.spot, a, b) & spot).any():
                        old.spot = None
            self.remember(view, cv2.dilate(spot, np.ones((5, 5), np.uint8)) if kind == "new" and past < .5 * share else None)
            self.new[:], self.gone[:] = 0, 0
            return kind, share, past, spot
        return None


class Person:
    """One person's own picture, 48 wide and 64 high, held against every way they have been seen since they came: typing, leaning back, drinking, on the phone."""
    HIGH, WIDE = 64, 48

    def __init__(self, like=.35, much=.2, rest=2.5, keep=40, off=4, shape=.35):
        self.like, self.much, self.rest, self.keep, self.off, self.shape = like, much, rest, keep, off, shape
        self.box = max(5, (self.HIGH // 8) | 1)
        self.around = off + self.box // 2
        self.window = np.ones((self.HIGH + 2 * self.around, self.WIDE + 2 * self.around), np.float32)
        self.ways, self.since, self.at = [], 0., None

    def cut(self, grey, box):                                          # with what lies around it, so that a shift and a window never reach past the edge
        high, wide = grey.shape
        x, y, w, h = box
        w, h = max(w, .05) * wide / self.WIDE, max(h, .05) * high / self.HIGH
        turn = np.float32([[w, 0, x * wide - w * self.around], [0, h, y * high - h * self.around]])
        size = self.WIDE + 2 * self.around, self.HIGH + 2 * self.around
        return cv2.warpAffine(grey, turn, size, flags=cv2.INTER_AREA | cv2.WARP_INVERSE_MAP, borderMode=cv2.BORDER_REPLICATE)

    def alike(self, view, other):
        half, best = self.box // 2, None
        part = lambda a, y, x, m: a[self.around + y - m:self.around + y + self.HIGH + m, self.around + x - m:self.around + x + self.WIDE + m]
        for y in range(-self.off, self.off + 1, 2):
            for x in range(-self.off, self.off + 1, 2):
                both = cv2.boxFilter(part(view.grey, 0, 0, half) * part(other.grey, y, x, half), -1, (self.box, self.box))[half:-half, half:-half]
                together = both - part(view.mean, 0, 0, 0) * part(other.mean, y, x, 0)
                out = (2 * together + FLAT) / (part(view.spread, 0, 0, 0) + part(other.spread, y, x, 0) + FLAT)
                best = out if best is None else np.maximum(best, out)
        return best

    def remember(self, view):
        self.ways = (self.ways + [view])[-self.keep:]

    def see(self, grey, box, at):
        view = View(self.cut(grey, box), at, self.box, self.window)
        view.shape = np.log(box[3] / box[2])
        passed, self.at = 0. if self.at is None else at - self.at, at
        if not self.ways:
            self.remember(view)
            return "first"
        known = [self.alike(view, way) for way in self.ways if abs(way.shape - view.shape) <= self.shape]      # who has stood up is another shape
        unlike = float((np.maximum.reduce(known) < self.like).mean()) if known else 1.
        self.since = self.since + passed if unlike >= self.much else 0.
        if self.since < self.rest:
            return None
        self.since = 0.
        self.remember(view)
        return "new"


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
    nobody = [lamp.see(look(room, 50, 80), at + n / 2, [(.4, .3, .3, .7)]) for n in range(1, 5)]
    at += 3
    assert nobody == [None] * 4, nobody                                             # a box over a known room: nothing
    dark = lamp.see((look(room, 50, 80) * .6).astype(np.uint8), at + .5), lamp.see((look(room, 50, 80) * .6).astype(np.uint8), at + 2)
    assert dark == (None, None), dark                                               # its light goes down: nothing
    one, two = (np.clip((cv2.GaussianBlur(noise.uniform(0, 255, (96, 128)).astype(np.float32), (0, 0), 8) - 127) * 12 + 127, 0, 255).astype(np.uint8) for _ in range(2))
    them, box = Person(), (.25, .2, .5, .8)
    said = [them.see(p, box, n / 2) for n, p in enumerate([one] * 8 + [two] * 8 + [one] * 8 + [two] * 8)]
    assert said[0] == "first" and said.count("new") == 1, said                      # one new way of sitting, then both are known
    print("test: green")


if __name__ == "__main__":
    test()
