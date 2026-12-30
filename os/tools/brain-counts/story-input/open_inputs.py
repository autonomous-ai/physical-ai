"""Aggregate evidence for the requests corrections.py left open.

A decision that also answers an earlier line does not make that earlier line
the current input. A recorded request can exist without a decision on the bus.
Neither absence proves what happened outside the recording.
"""
from collections import Counter, defaultdict
import json

from story_input import hidden


class Trace:
    def __init__(self, corrections):
        self.corrections = corrections
        self.coverage = Counter()
        self.verdicts = defaultdict(set)
        self.decisions = defaultdict(list)
        self.also = set()
        self.reused = set()
        self.ids = defaultdict(list)
        self.groups = Counter()

    def observe(self, events):
        present = set()
        for event in events:
            topic = event.get("t", event.get("topic"))
            if topic in ("call/verdict", "mind/decision"):
                body = event.get("b", event.get("body"))
                if isinstance(body, str):
                    body = json.loads(body)
                if isinstance(body, dict):
                    present.add(topic)
                    self.observe_body(topic, body)
            yield event
        self.coverage.update(present)

    def observe_body(self, topic, body):
        if topic == "call/verdict":
            opened = (body.get("called") or {}).get("open")
            if body.get("settled") and isinstance(opened, bool):
                self.verdicts[body.get("line")].add(opened)
        elif body.get("cause") == "line":
            self.also.update(body.get("also") or [])
            state = "said" if body.get("said") else "quiet"
            if hidden(body):
                state = "withheld"
            self.decisions[body.get("cause_id")].append((body.get("id"), state))

    def __call__(self, key, script, versions, asks):
        if key in self.reused:
            self.groups[("reused_line",)] += 1
            return
        seen = self.verdicts[key]
        call = {frozenset(): "no_settled", frozenset([True]): "open",
                frozenset([False]): "closed"}.get(frozenset(seen), "conflicting")
        decisions = self.decisions[key]
        state = "no_decision" if not decisions else "multiple_decisions"
        if len(decisions) == 1:
            state = decisions[0][1]
        linked = "also" if key in self.also else "not_also"
        ids = self.ids[key]
        if not asks:
            request = "no_round_one"
        elif len(asks) > 1:
            request = ("multiple_unknown_id" if not all(ids) else
                       "same_id_repeated" if len(set(ids)) == 1 else "different_ids")
        elif not ids[0] or not decisions or not all(i for i, _ in decisions):
            request = "one_unverified"
        else:
            request = "one_linked" if ids[0] in {i for i, _ in decisions} else "id_mismatch"
        if any(s == "withheld" for _, s in decisions) or any(a is None for a in asks):
            detail = "withheld"
        elif len(asks) != 1 or not asks[0]:
            detail = "no_unique_text"
        else:
            detail = self.contrast(script, versions, asks[0])
        self.groups[call, state, linked, request, detail] += 1

    def contrast(self, script, versions, words):
        # Token presence alone cannot promote an unmatched input to a pass.
        final = versions[-1][1]
        pairs = {p for _, live in versions[:-1] for p in self.corrections(script, live, final)}
        if pairs and all(new in words and old not in words for old, new in pairs):
            return "new_only"
        if pairs and all(old in words and new not in words for old, new in pairs):
            return "old_only"
        if all(old not in words and new not in words for old, new in pairs):
            return "neither"
        return "mixed"
