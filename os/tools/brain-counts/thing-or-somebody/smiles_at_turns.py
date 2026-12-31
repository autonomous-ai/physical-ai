#!/usr/bin/env python3
"""When must a face be asked about, so that no smile at the lamp is lost? By eye, over 1.26 hours of films, no model asked: at the turn alone · or at the turn and every ten seconds while they stay turned. As it was until 31 December, every ten seconds whether turned or not, asks at the very same moments within a turn, as each turn begins the ten seconds anew (`face.rs`, `began_us`): so it finds the same there, and all it asks besides is of faces turned elsewhere.

    python3 -B smiles_at_turns.py          `smiles_at_turns.json` says what is marked, and how

**Bar, the PM's (8246952962 on #13331), set before:** of the stretches with a smile to the camera the turn finds as many as every ten seconds does, or at most one fewer.
A question finds a smile where one is marked within a second of it. It can't say whether our Qwen reads it (40 of 40, print 4548), nor how often the lamp's own eyes see the turn."""
import json
import pathlib

EVERY = 10
films = {name: film for name, film in json.loads(pathlib.Path(__file__).with_suffix(".json").read_text(encoding="utf-8")).items() if isinstance(film, dict)}


def finds(stretch, times):
    since, _, smiles = stretch
    return any(abs(at - (since + 1 + 2 * n)) <= 1 for at in times for n in smiles)


def count():
    """(questions, found) at the turn alone, the same with every ten seconds while turned, and how many stretches have a smile"""
    turn, stay, smiling = [0, 0], [0, 0], 0
    for film in films.values():
        for one in film["turned"]:
            since, until, smiles = one
            first = since + 1
            staying = [first + EVERY * n for n in range(int((until - first) // EVERY) + 1)] or [first]
            for way, times in ((turn, [first]), (stay, staying)):
                way[0] += len(times)
                way[1] += finds(one, times)
            smiling += bool(smiles)
    return turn, stay, smiling


if __name__ == "__main__":
    turn, stay, smiling = count()
    print(f"{smiling} stretches with a smile to the camera\n\n| asked | questions | smiles found |\n|---|---:|---:|")
    print(f"| at the turn alone | {turn[0]} | {turn[1]} |\n| and every ten seconds while they stay turned; as before within a turn | {stay[0]} | {stay[1]} |")
    print(f"\nat the turn alone: {'held' if turn[1] >= stay[1] - 1 else 'MISSED'}")
