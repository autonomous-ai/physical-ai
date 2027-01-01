"""The reviewer's tables on #13230: a stop while it looks a song up, and whether a song is free to sing.

Run from the repository root: python3 -I -m unittest discover -s sdk/apps/sing/tests
No network: the look-up, the server and the lamp are stand-ins. The song here is made-up notes, no real song."""

import asyncio
import io
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))

from sing import app, names, wiki  # noqa: E402

FOUND = "Found it! Let me take a breath."
# What it says while it looks "made up tune" up (`slow_look_up` tells both stages), then once found.
TOLD = ["Looking through my old songbooks for made up tune.", "Not there... still looking.", FOUND]
LOOKUP_S = 0.6
STOP_AT_S = 0.2
# One made-up line of two half-beat notes at 120 bpm: 0.5 s.
SONG = {"title": "Made Up Tune", "bpm": 120,
        "lines": [{"notes": [{"word": "la", "pitch": "C4", "beats": 0.5}, {"word": "lo", "pitch": "D4", "beats": 0.5}]},
                  {"notes": [{"word": "la", "pitch": "E4", "beats": 0.5}, {"word": "lo", "pitch": "C4", "beats": 0.5}]}]}


class StandInLamp:
    """What the app asks of the lamp, written down; a `done` for each sound is sent by the test."""

    def __init__(self):
        self.said, self.played, self.uploaded, self.stopped = [], [], [], 0
        self.next_id = 1

    async def say(self, text):
        self.said.append(text)

    async def upload_sound(self, name, wav):
        self.uploaded.append(name)

    async def request(self, op, *, on_id=None, **fields):
        id_ = self.next_id
        self.next_id += 1
        if on_id:
            on_id(id_)
        self.played.append((id_, fields.get("name")))
        return {"ok": True}

    async def stop(self):
        self.stopped += 1


def stream(*_args, **_kwargs):
    """The server's stream of the song: a WAV head, then silence long enough for every line."""
    return io.BytesIO(b"RIFF....WAVEfmt " + b"data" + b"\0" * 4 + b"\0" * (app.RATE * 2 * 2))


def slow_look_up(wanted, tell=None):
    import time
    time.sleep(0.3)  # after STOP_AT_S: a stop comes before any stage is told
    if tell:
        tell("sources", wanted)  # the free sources asked
    time.sleep(0.15)
    if tell:
        tell("empty", None)  # one came back without it
    time.sleep(LOOKUP_S - 0.45)
    return dict(SONG), "found", None


class StopWhileLookingUp(unittest.TestCase):
    def setUp(self):
        patches = [mock.patch.multiple(app, API="http://stand-in", KEY="k", VOICE="v", FOUND={}),
                   mock.patch.object(app, "look_up", slow_look_up),
                   mock.patch.object(app, "cache_dir", lambda: None),
                   # one song of its own, of another name: the one asked is looked up
                   mock.patch.object(app, "catalog", lambda: {"other": dict(SONG, title="Another Tune")}),
                   mock.patch.object(app, "request", stream)]
        self.queued, self.cancelled, self.queue_s = [], [], 0.0

        def queue(score):
            import time
            time.sleep(self.queue_s)
            self.queued.append(score)
            return {"id": f"s{len(self.queued)}", "stream": "/s"}

        patches.append(mock.patch.object(app, "queue", queue))
        patches.append(mock.patch.object(app, "cancel", self.cancelled.append))
        for p in patches:
            p.start()
            self.addCleanup(p.stop)

    def run_case(self, stop):
        """Ask for a song it hasn't, `stop` it (or not) 0.2 s into the 0.6 s look-up, and wait for it all."""
        lamp = StandInLamp()

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            answer = await sing.answer_of("sing", {"song": "made up tune"})
            self.assertIn("looking_up", answer["result"])
            await asyncio.sleep(STOP_AT_S)
            if stop == "stop_singing":
                self.assertEqual(await sing.answer_of("stop_singing", {}), {"result": {"stopped": True}})
            elif stop == "touch":
                await sing.on_touch({"kind": "pet"})
            await asyncio.sleep(LOOKUP_S + 0.3)
            for id_, _ in list(lamp.played):  # each line plays to its end
                sing.singer.on_done({"re": id_, "how": "finished"})
            await asyncio.sleep(1.2)
            return sing

        asyncio.run(case())
        return lamp

    def test_stop_singing_while_looking_up_sings_nothing(self):
        lamp = self.run_case("stop_singing")
        self.assertEqual((self.queued, lamp.played, lamp.said), ([], [], []))

    def test_touch_while_looking_up_sings_nothing(self):
        lamp = self.run_case("touch")
        self.assertEqual((self.queued, lamp.played, lamp.said), ([], [], []))

    def test_nothing_said_sings(self):
        lamp = self.run_case(None)
        self.assertEqual(len(self.queued), 1)
        self.assertTrue(lamp.played)
        self.assertEqual(lamp.said, TOLD)  # it says where it is while it looks, so the wait isn't a silence

    def test_a_found_song_is_told_at_once_while_the_server_readies_it(self):
        self.queue_s = 0.9
        lamp = StandInLamp()
        order = []
        told = lamp.say

        async def say(text):  # a line takes 0.5 s to say; the queue is asked before it ends
            order.append(("say", len(self.queued)))
            await asyncio.sleep(0.5)
            await told(text)

        lamp.say = say

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            await sing.answer_of("sing", {"song": "made up tune"})
            await asyncio.sleep(LOOKUP_S + 0.3)  # found 0.3 s ago, being told and queued at once
            self.assertEqual((order, self.queued, lamp.played), ([("say", 0)] * 3, [], []))  # told, queue asked
            await asyncio.sleep(1.0)
            sing.singer.stop("end of test")
            await asyncio.sleep(0.05)

        asyncio.run(case())
        self.assertEqual(lamp.said, TOLD)
        self.assertEqual(len(self.queued), 1)
        self.assertTrue(lamp.played)

    def test_a_cut_line_ends_the_song(self):
        lamp = StandInLamp()

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            sing.singer.start(sing.singer.sing(real_score(SONG)[0], {"id": "s1", "stream": "/s"}))
            while not lamp.played:
                await asyncio.sleep(0.01)
            sing.singer.on_done({"re": lamp.played[0][0], "how": "cut_short", "why": "stop"})
            await asyncio.sleep(1.5)
            self.assertIsNone(sing.singer.task)

        asyncio.run(case())
        self.assertEqual(len(lamp.played), 1)  # the second line never began


    def test_a_second_song_asked_while_looking_up_is_the_one_sung(self):
        lamp = StandInLamp()

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            await sing.answer_of("sing", {"song": "made up tune"})
            await asyncio.sleep(STOP_AT_S)
            answer = await sing.answer_of("sing", {"song": "another tune"})
            self.assertEqual(answer["result"]["singing"], "Another Tune")
            await asyncio.sleep(LOOKUP_S + 0.3)

        asyncio.run(case())
        self.assertEqual([score["title"] for score in self.queued], ["Another Tune"])
        self.assertEqual(lamp.said, [])

    def test_a_stop_while_the_found_song_is_queued_cancels_it_there(self):
        self.queue_s = 0.5
        lamp = StandInLamp()

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            await sing.answer_of("sing", {"song": "made up tune"})
            await asyncio.sleep(LOOKUP_S + 0.2)  # looked up, now being queued
            self.assertEqual(await sing.answer_of("stop_singing", {}), {"result": {"stopped": True}})
            await asyncio.sleep(0.6)

        asyncio.run(case())
        self.assertEqual((len(self.queued), self.cancelled, lamp.played), (1, ["s1"], []))

    def test_a_stop_while_a_call_queues_answers_true_and_sings_nothing(self):
        self.queue_s = 0.5
        lamp = StandInLamp()

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            call = asyncio.ensure_future(sing.answer_of("sing", {"song": "another tune"}))
            await asyncio.sleep(STOP_AT_S)
            self.assertEqual(await sing.answer_of("stop_singing", {}), {"result": {"stopped": True}})
            self.assertTrue((await call)["result"]["stopped"])
            await asyncio.sleep(0.3)

        asyncio.run(case())
        self.assertEqual((self.cancelled, lamp.played), (["s1"], []))

    def test_two_songs_asked_one_behind_the_other_sing_the_later(self):
        self.queue_s = 0.5
        lamp = StandInLamp()

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            first = asyncio.ensure_future(sing.answer_of("sing", {"song": "another tune"}))
            await asyncio.sleep(STOP_AT_S)  # the first still queueing
            second = asyncio.ensure_future(sing.answer_of("sing", {"song": "another tune", "part": "whole"}))
            self.assertTrue((await first)["result"]["replaced"])
            self.assertIn("singing", (await second)["result"])
            while not lamp.played:
                await asyncio.sleep(0.01)
            self.assertEqual(self.cancelled, ["s1"])  # the first cancelled at the server; the second sings
            sing.singer.stop("end of test")
            await asyncio.sleep(0.05)

        asyncio.run(case())
        self.assertEqual(len(self.queued), 2)

    def test_a_direct_song_asked_while_one_is_looked_up_and_queued_is_the_one_sung(self):
        self.queue_s = 0.5
        lamp = StandInLamp()

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            await sing.answer_of("sing", {"song": "made up tune"})  # looked up 0.6 s, then queued 0.5 s
            await asyncio.sleep(LOOKUP_S + 0.1)  # the found song is being queued
            later = asyncio.ensure_future(sing.answer_of("sing", {"song": "another tune"}))
            await asyncio.sleep(0.45)  # the found song's queue answers first
            self.assertEqual(lamp.played, [])  # and it is not sung
            self.assertIn("singing", (await later)["result"])
            sing.singer.stop("end of test")
            await asyncio.sleep(0.05)

        asyncio.run(case())
        self.assertEqual([score["title"] for score in self.queued], ["Made Up Tune", "Another Tune"])
        self.assertEqual(self.cancelled[0], "s1")
        self.assertEqual(lamp.said, TOLD)  # found before the later ask came; then not sung

    def test_a_look_up_asked_while_a_direct_song_queues_is_the_one_sung(self):
        self.queue_s = 0.5
        lamp = StandInLamp()

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            first = asyncio.ensure_future(sing.answer_of("sing", {"song": "another tune"}))
            await asyncio.sleep(STOP_AT_S)
            self.assertIn("looking_up", (await sing.answer_of("sing", {"song": "made up tune"}))["result"])
            self.assertTrue((await first)["result"]["replaced"])
            await asyncio.sleep(LOOKUP_S + 0.6)
            sing.singer.stop("end of test")
            await asyncio.sleep(0.05)

        asyncio.run(case())
        self.assertEqual([score["title"] for score in self.queued], ["Another Tune", "Made Up Tune"])
        self.assertEqual(self.cancelled[0], "s1")
        self.assertTrue(lamp.played)

    def test_a_stop_after_the_found_song_was_queued_cancels_it_there(self):
        self.queue_s = 0.1
        lamp = StandInLamp()
        told = lamp.say

        async def say(text):  # the line outlasts the queue: queued already when the stop comes
            await asyncio.sleep(0.5 if text == FOUND else 0)
            await told(text)

        lamp.say = say

        async def case():
            sing = app.App(lamp)
            sing.singer.hears_done = True
            await sing.answer_of("sing", {"song": "made up tune"})
            await asyncio.sleep(LOOKUP_S + 0.3)  # found, queued, "Found it" still being said
            self.assertEqual(len(self.queued), 1)
            self.assertEqual(await sing.answer_of("stop_singing", {}), {"result": {"stopped": True}})
            await asyncio.sleep(0.3)

        asyncio.run(case())
        self.assertEqual((self.cancelled, lamp.played), (["s1"], []))

    def test_a_stop_after_the_last_line_was_sent_silences_it(self):
        lamp = StandInLamp()

        async def case():
            singer = app.Singer(lamp)
            singer.hears_done = True
            singer.start(singer.sing(real_score(SONG)[0], {"id": "s1", "stream": "/s"}))
            while not singer.task.done():  # every line sent; no `done` came yet: they still wait or play
                await asyncio.sleep(0.01)
            self.assertTrue(singer.stop("asked"))
            await asyncio.sleep(0.05)
            self.assertFalse(singer.stop("asked"))  # nothing left

        asyncio.run(case())
        self.assertEqual((len(lamp.played), lamp.stopped), (2, 1))


    def sing_unanswered(self, hears_done):
        """A song sung whole whose lines get no `done`; then a stop. Returns (what the stop said, the lamp)."""
        lamp = StandInLamp()
        out = []

        async def case():
            singer = app.Singer(lamp)
            singer.hears_done = hears_done
            singer.start(singer.sing(real_score(SONG)[0], {"id": "s1", "stream": "/s"}))
            while not singer.task.done():
                await asyncio.sleep(0.01)
            out.append(singer.stop("asked"))
            out.append(singer.stop("asked again"))
            await asyncio.sleep(0.05)

        asyncio.run(case())
        return out, lamp

    def test_with_no_done_subscription_a_later_stop_sends_nothing(self):
        stopped, lamp = self.sing_unanswered(hears_done=False)
        self.assertEqual((stopped, lamp.stopped), ([False, False], 0))

    def test_a_done_that_never_comes_costs_one_stop_at_most(self):
        stopped, lamp = self.sing_unanswered(hears_done=True)
        self.assertEqual((stopped, lamp.stopped), ([True, False], 1))

    def test_a_new_song_clears_the_last_ones_lines(self):
        lamp = StandInLamp()

        async def case():
            singer = app.Singer(lamp)
            singer.hears_done = True
            singer.start(singer.sing(real_score(SONG)[0], {"id": "s1", "stream": "/s"}))
            while not lamp.played:
                await asyncio.sleep(0.01)
            first = lamp.played[0][0]
            singer.start(asyncio.sleep(0))
            self.assertNotIn(first, singer.lines)
            await asyncio.sleep(0.05)

        asyncio.run(case())


def real_score(song):
    title = song["title"]
    lines, bpm = app.fitted(song["lines"], song["bpm"])
    return {"title": title, "bpm": bpm, "lines": [{"notes": line["notes"]} for line in lines]}, title


class FreeOrNot(unittest.TestCase):
    def test_a_1985_song_about_loneliness_is_not_free(self):
        self.assertFalse(wiki.free("{{Infobox song\n| released = 1985\n}}", ["Songs about loneliness"]))

    def test_the_same_without_that_category_is_not_free(self):
        self.assertFalse(wiki.free("{{Infobox song\n| released = 1985\n}}", []))

    def test_a_page_year_after_1930_outweighs_musicbrainz(self):
        self.assertFalse(wiki.free("{{Infobox song\n| released = 1985\n}}", [], known_free=True))

    def test_a_traditional_song_with_no_year_is_free(self):
        self.assertTrue(wiki.free("", ["Traditional ballads"]))

    def test_a_genre_with_traditional_in_its_name_is_no_sign_of_age(self):
        self.assertFalse(wiki.free("", ["Traditional pop songs"]))
        self.assertFalse(wiki.free("", ["Folk rock songs"]))
        self.assertTrue(wiki.free("", ["Traditional folk songs"]))

    def test_folk_songs_of_a_people_with_no_year_are_not_free_alone(self):
        for category in ("American folk songs", "English folk songs", "Scottish folk songs", "Folk songs",
                         "Volkslied", "Volkslieder", "Kinderlied"):
            self.assertFalse(wiki.free("", [category]), category)
        self.assertTrue(wiki.free("", ["American folk songs"], known_free=True))
        self.assertTrue(wiki.free("", ["Scottish folk songs", "Child Ballads"]))
        self.assertFalse(wiki.free("{{Infobox song\n| written = 1961\n}}", ["American folk songs"]))

    def test_old_song_categories_are_signs_of_age(self):
        for category in ("Child Ballads", "Traditional children's songs", "Sea shanties", "African-American spirituals",
                         "Songs in the public domain",
                         "Public domain music"):
            self.assertTrue(wiki.free("", [category]), category)

    def test_housekeeping_and_modern_folk_categories_are_not(self):
        for category in ("Articles incorporating text from public domain works", "Contemporary folk songs",
                         "Modern folk songs", "Protest folk songs", "Contemporary sea shanties"):
            self.assertFalse(wiki.free("", [category]), category)

    def test_a_covers_infobox_below_the_songs_own_gives_no_year(self):
        page = ("{{Infobox song\n| name = Made Up Tune\n| published = 1884\n}}\nText.\n"
                "{{Infobox single\n| name = Made Up Tune\n| date = 1957\n}}\n")
        self.assertEqual(wiki.years_of(page, []), [1884])
        self.assertTrue(wiki.free(page, ["19th-century songs"]))
        self.assertFalse(wiki.free(page.replace("1884", "1931"), []))  # its own year after 1930: not free

    def test_a_singles_year_is_a_recording_unless_nothing_dates_the_song(self):
        self.assertEqual(wiki.years_of("", ["1772 songs", "1970 singles", "2007 singles"]), [1772])
        self.assertTrue(wiki.free("", ["1772 songs", "1970 singles"]))
        self.assertEqual(wiki.years_of("", ["1985 singles"]), [1985])  # nothing else dates it: the single does
        self.assertFalse(wiki.free("", ["1985 singles", "Traditional ballads"]))
        self.assertFalse(wiki.free("", ["1969 songs", "1970 singles"]))

    def test_a_single_counts_without_the_songs_own_infobox_and_comments_are_no_infobox(self):
        single = "{{Infobox poem\n| published = 1927\n}}\n{{Infobox single\n| released = 1971\n}}\n"
        self.assertFalse(wiki.free(single, []))  # no song's own infobox: the single's year counts
        undated = "{{Infobox song\n| name = Made Up Tune\n}}\n{{Infobox single\n| released = 1958\n}}\n"
        self.assertFalse(wiki.free(undated, ["Traditional ballads"]))  # the song's box has no year: the single's counts
        hidden = "<!-- {{Infobox song\n| published = 1884\n}} -->\n{{Infobox song\n| released = 1985\n}}\n"
        self.assertEqual(wiki.years_of(hidden, []), [1985])
        self.assertFalse(wiki.free("{{Infobox song\n| published = 1884\n| released = 1985\n", []))  # unclosed

    def test_only_a_songs_year_puts_a_singles_year_aside(self):
        self.assertFalse(wiki.free("", ["1927 poems", "1971 singles"]))
        self.assertFalse(wiki.free("", ["1880 hymns", "1965 singles"]))

    def test_the_latest_of_the_writers_years_decides(self):
        work = {"relations": [{"type": "composer", "begin": "1893"}, {"type": "lyricist", "begin": "1955"}]}
        self.assertEqual(names._year(work), 1955)
        self.assertFalse(wiki.free("| composed = 1893\n| written = 1955\n", []))

    def test_old_tune_and_old_words_are_free(self):
        work = {"relations": [{"type": "composer", "begin": "1893"}, {"type": "lyricist", "begin": "1901"}]}
        self.assertEqual(names._year(work), 1901)


if __name__ == "__main__":
    unittest.main()
