#!/usr/bin/env python3
"""Does the lamp know its own room? Each picture is held against EVERY view it remembers, not against the last one of the same stand of the arm (the PM, 1 January, #13392, L).

    see(picture, seconds) -> None                              nothing to ask, nothing to tell
                             ("new", share, past, spot)        something none of its views shows, and it has been still for `rest`: ONE look, at this spot
                             ("back", share, past, spot)       a thing it had found is gone, the spot is as it was before: told, no model asked

How, in five steps, on a small grey picture (the lamp's glimpses, 160x120; here 128x96):
1. Where do the remembered views lie under this one? By the picture itself: phase correlation against all of them, the `top` highest are tried (and the two newest as they lie).
   On the lamp the joints say it first: a radian of `base_yaw` or `head_roll` moves the picture by 0.46 of its width, of `shoulder` by -0.52, `elbow` 0.58, `head_pitch` -0.57 of its height
   (3,051 pairs of its own pictures; what's left over is 0.002 and 0.005). So only views that can reach this one need trying.
2. A view counts only where it lies right: more than `trust` of what both show must be alike. A wide lens, and an arm that lifts, move near things against far ones, so each spot may lie
   up to `off` pixels aside.
3. Alike is structure and contrast (the second part of SSIM, windows of an eighth of the height), never brightness: a lamp turned up is no news.
4. A spot is known if ANY view that lies right shows it so. What none shows is new. What lies past every view is new as well (`past`): the strip its head has never been at.
5. New counts only once it has been still for `rest` seconds: a hand that moves isn't a thing, the cup it leaves behind is. Then the view is remembered, with the spot. Only there can something be gone.

It keeps no words and knows no people. A spot that shows somebody is not to be remembered as the room: on the lamp the eyes' boxes are cut out before (Look-up, 8261338524).
Not in it: the model's answer. On the lamp a spot is understood only once its look has an answer.   Needs numpy and opencv."""
import cv2
import numpy as np

FLAT = 60.0                                                            # so that two empty spots are alike, whatever their grain


class View:
    def __init__(self, grey, at, box, window):
        self.at, self.spot = at, None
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
    def __init__(self, high, wide, like=.45, area=.003, rest=1.0, keep=150, top=6, off=2, trust=.5, still=.6):
        self.high, self.wide, self.like, self.area, self.rest, self.keep, self.top, self.trust, self.still = high, wide, like, area, rest, keep, top, trust, still
        self.box = max(5, (high // 8) | 1)
        self.window = np.outer(np.hanning(high), np.hanning(wide)).astype(np.float32)
        self.asides = [(y, x) for y in range(-off, off + 1, 2) for x in range(-off, off + 1, 2)]
        self.y, self.x = int(high * .6) + off + 1, int(wide * .6) + off + 1
        self.views, self.waves, self.before = [], None, None

    def remember(self, view, spot=None):
        view.spot = spot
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
        out[mean < 0] = -1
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
            self.before, self.new, self.gone = view, np.zeros(size, np.float32), np.zeros(size, np.float32)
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
            if which not in lie or right > lie[which][2]:
                lie[which] = y, x, right
            shown[which] = np.maximum(shown[which], likeness) if which in shown else likeness
        known, gone = np.full(size, -1, np.float32), np.zeros(size, bool)
        for which in sorted(shown):                                    # old to new: a newer view has the last word on what is gone
            spot = self.views[which].spot
            if spot is not None:
                here = self.moved(spot, *lie[which][:2]) > 0
                gone |= here & (shown[which] < self.like) & (shown[which] >= 0) & (known >= self.like)
                gone &= ~(here & (shown[which] >= self.like))
            known = np.maximum(known, shown[which])
        if not hasattr(self.before, "wide"):
            self.before.with_margin(self.y, self.x)
        (_, y, x), = self.lies(view, self.before.waves[None], 1)
        follows = abs(y) < self.y - 3 and abs(x) < self.x - 3
        same = self.alike(view, self.before, 0, 0)
        if follows and (y or x):
            same = np.maximum(same, self.alike(view, self.before, y, x))
        since, self.before = max(0., at - self.before.at), view
        older = lambda a: self.moved(a, y, x) if follows else 0
        self.new = np.where((known < self.like) & (same > self.still), older(self.new) + since, 0).astype(np.float32)
        self.gone = np.where(gone & (same > self.still), older(self.gone) + since, 0).astype(np.float32)
        inner = np.s_[self.box // 2:-(self.box // 2), self.box // 2:-(self.box // 2)]
        for kind, ages in (("new", self.new), ("back", self.gone)):
            ripe = cv2.morphologyEx((ages[inner] >= self.rest).astype(np.uint8), cv2.MORPH_OPEN, np.ones((3, 3), np.uint8))
            share = float(ripe.mean())
            if share < self.area:
                continue
            spot, past = np.zeros(size, np.uint8), float((ripe & (known[inner] < 0)).mean())
            spot[inner] = ripe
            if kind == "back":                                         # told once
                for which, (a, b, _) in lie.items():
                    old = self.views[which]
                    if old.spot is not None and (self.moved(old.spot, a, b) & spot).any():
                        old.spot = None
            self.remember(view, cv2.dilate(spot, np.ones((5, 5), np.uint8)) if kind == "new" and past < .5 * share else None)
            self.new[:], self.gone[:] = 0, 0
            return kind, share, past, spot
        return None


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
