"""One row per played part, including the ones that got no answer. No grades.

    python3 -I acts_and_next.py [--scripted] RUN_FOLDER ...
    python3 -I acts_and_next.py --test

--audit also shows unmatched spans by their own clocks (never assigned
to the nearest request), terminal effects and, for a cut reply, only the
completed phrases covered by speaker/played for that same ask. A gap
in the speaker record leaves that phrase out.

Only for night-run's controlled lists, never the day's conversations. --scripted
adds the test prompt from cases.jsonl and the lamp's linked replies. Never print
the microphone transcript. Do not post the words on the issue. Identify requests
by the test prompts, even when neither a call nor an action was recorded.

With no playback interval (from == to), match only a unique word-bearing
line without a sound duration whose packet ends at exactly that millisecond.
No nearest-time guesses. These rows carry the label "point".

Use call/verdict kind=stop as an anchor only. Inspect the very next played part,
including misses. L numbers name heard spans within one run. A split has several
numbers and a span crossing two parts repeats its number. Count each once.
Q is a request. A is act/progress (the RobotOutcome wire). Same ask number
joins the two. A request or a start alone does not establish success.
"""
import argparse
import datetime
import gzip
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ('hearing/line', 'call/verdict', 'mind/decision', 'act/request', 'act/progress', 'voice/line', 'voice/saying', 'speaker/played')


def rows(folder, name):
    path = folder / (name + '.jsonl')
    if not path.exists():
        path = path.with_suffix('.jsonl.gz')
    with (gzip.open if path.suffix == '.gz' else open)(path, 'rt') as f:
        for line in f:
            if line.strip():
                yield json.loads(line)


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime('%d/%H:%M:%S.%f')[:-3]


def code(value):
    return value if isinstance(value, str) and re.fullmatch(r'[a-z0-9_.-]+', value) else '?'


def prompt(case, index, part):
    say = case.get('say') or []
    if isinstance(say, list) and len(say) == len(case['said']):
        entry = say[index]
        if isinstance(entry, list) and len(entry) > 1 and isinstance(entry[1], str):
            return entry[1]
    for key in ('text', 'words', 'say', 'said'):
        if isinstance(part.get(key), str):
            return part[key]
    return '?'


def audible(phrases, segments):
    # Later copies at the same character offset replace a phrase restarted
    # after an interruption. Do not credit a gap or a phrase in flight.
    spans = []
    for start, end in sorted(segments):
        if spans and spans[-1][1] >= start:
            spans[-1][1] = max(spans[-1][1], end)
        else:
            spans.append([start, end])
    for _, phrase in sorted(phrases.items()):
        a, b = phrase.get('from'), phrase.get('to')
        if a is not None and b is not None and b > a and any(x <= a and b <= y for x, y in spans):
            yield phrase.get('words') or '?'


def link(cases, bus, scripted=False, audit=False):
    phrases, played = defaultdict(dict), defaultdict(list)
    private, signals = set(), []
    counts, heard, stops = Counter(), {}, []
    requests, answers, progress = {}, defaultdict(list), defaultdict(list)
    notes, blocked, offsets = defaultdict(list), set(), []
    for row in bus:
        t = row.get('t')
        if t not in TOPICS:
            continue
        counts[t] += 1
        at, b = row['at'], row.get('b') or {}
        if isinstance(b, str):
            b = json.loads(b)
        key = b.get('line')
        if audit and t in ('act/progress', 'call/verdict') and b.get('at_us'):
            signals.append(at - b['at_us']/1000)
        if audit and t == 'speaker/played' and b.get('of') and b['from'] < b['to']:
            played[b['of']].append((b['from'], b['to']))
        elif audit and t == 'voice/saying' and b.get('of'):
            if b.get('private_read'):
                private.add(b['of'])
            phrases[b['of']][b['at']] = b
        elif t == 'hearing/line' and key:
            start = b['start_us'] / 1000
            offsets.append(at - start)
            h = heard.setdefault(key, [start, None, at, False])
            h[1] = (b.get('sound') or {}).get('for_ms') or h[1]
            h[2] = max(at, h[2])
            h[3] |= bool(b.get('words'))
            if b.get('withheld') or b.get('private_read'):
                blocked.add(key)
        elif t == 'call/verdict':
            if b.get('kind') == 'stop':
                stops.append((at, key))
            if key and b.get('settled'):
                notes[key].append('D+' if (b.get('called') or {}).get('open') else 'D-')
        elif t == 'mind/decision':
            if b.get('withheld'):
                blocked.update([b.get('cause_id'), *(b.get('also') or [])])
            for ref in [b.get('cause_id'), *(b.get('also') or [])]:
                if ref:
                    notes[ref].append('M' + ('+' if b.get('said') else '-'))
        elif t == 'act/request' and b.get('id'):
            action = b.get('action') or {}
            ref = b.get('asked_by') or action.get('answers') or b.get('cause')
            if ref and action.get('kind') != 'talk':
                requests[b['id']] = (ref, code(action.get('kind')))
        elif t == 'act/progress' and b.get('id'):
            progress[b['id']].append((at, b))
        elif t == 'voice/line' and b.get('answers'):
            answers[b['answers']].append((at, b))

    offset = min(signals or offsets, default=0) if audit else min(offsets, default=0)
    labels = {key: n for n, key in enumerate(heard, 1)}
    spans = {}
    for key, (start, duration, last, words) in heard.items():
        start += offset
        spans[key] = (start, start + duration if duration else last, words, duration)
    yield 'topics ' + ' '.join('%s=%d' % (t, counts[t]) for t in TOPICS)
    if audit and signals and offsets:
        yield 'first hearing lag relative to the earliest bus event (ms): %d' % (min(offsets)-min(signals))
    for at, key in stops:
        yield 'stop ' + clock(at) + ' L' + str(labels.get(key, '?'))
    for n, ask in enumerate(dict.fromkeys([*requests, *progress]), 1):
        updates = progress[ask]
        refs = {b['asked_by'] for _, b in updates if b.get('asked_by')}
        if ask in requests:
            ref, kind = requests[ask]
            refs.add(ref)
            notes[ref].append('Q%d:%s' % (n, kind))
        if not refs:
            refs = {b.get('cause') for _, b in updates if b.get('cause')}
        for ref in refs:
            if len(refs) > 1:
                notes[ref].append('conflicting-links')
                continue
            for at, b in updates:
                if b.get('kind') != 'speech':
                    notes[ref].append('A%d:%s:%s@%s' % (n, code(b.get('what')), code(b.get('status')), clock(at)))
                    if audit and b.get('effect'):
                        notes[ref].append('effect=' + code(b['effect']))

    def trace(key):
        start, end, words, duration = spans[key]
        row = ['L%d%s%s' % (labels[key], 'w' if words else '-', '' if duration else '~')]
        if audit:
            row.extend([clock(start), clock(end)])
        row.extend(notes[key])
        for at, b in answers[key]:
            mark = 'cut' if b.get('cut') else 'line'
            row.append('R:%s@%s' % (mark, clock(at)))
            if not scripted or key in blocked or any(b.get(k) for k in ('private_read', 'withheld', 'scope')):
                continue
            ask = b.get('ask')
            if ask in private:
                continue
            if not b.get('cut'):
                row.append(json.dumps(b.get('text') or '?', ensure_ascii=False))
            elif audit and ask:
                for part in audible(phrases[ask], played[ask]):
                    row.append('played=' + json.dumps(part, ensure_ascii=False))
        return row

    matched = set()
    for n, case in enumerate(cases, 1):
        if not case.get('said'):
            yield 'case %d no played parts' % n
        for i, part in enumerate(case.get('said') or []):
            lo, hi = part['from'], part['to']
            row = [clock(lo), '%d.%d' % (n, i+1)]
            if audit:
                row.append('end=' + clock(hi))
            if scripted:
                row.append(code(case.get('id')))
                row.append(json.dumps(prompt(case, i, part), ensure_ascii=False))
            if lo == hi:
                row.append('point')
                hits = [key for key, (_, end, words, duration) in spans.items()
                        if not duration and words and end == lo]
                if len(hits) > 1:
                    row.append('ambiguous')
                    hits = []
            else:
                hits = [key for key, (start, end, _, _) in spans.items() if start < hi and end > lo]
            if not hits:
                row.append('no-span')
            for key in hits:
                matched.add(key)
                row.extend(trace(key))
            yield ' '.join(row)
    if audit:
        for key in heard:
            if key not in matched:
                yield 'unlinked ' + ' '.join(trace(key))
    yield 'unmatched heard spans %d of %d' % (len(heard) - len(matched), len(heard))


def test():
    cases = [dict(said=[{'from': a, 'to': a + 400, 'text': 'test prompt'}]) for a in (1000, 2000, 3000)]
    bus = []

    def put(t, when, **b):
        bus.append(dict(t=t, at=when, b=b))

    for key, at in [('s', 1000), ('a', 2000), ('b', 2200)]:
        put('hearing/line', at, line=key, start_us=at*1000, words='private', sound={'for_ms': 180})
    put('call/verdict', 1300, line='s', kind='stop')
    put('act/request', 2450, id='one', asked_by='a', action={'kind': 'body'})
    put('act/progress', 2500, id='one', what='move.nod', status='started', asked_by='a')
    put('act/progress', 2600, id='two', what='move.unrelated', status='done', cause='other')
    put('act/progress', 3400, id='one', what='move.nod', status='done')
    put('voice/line', 3500, answers='a', text='linked')
    put('voice/line', 3600, answers='a', text='hidden', cut=True)
    put('voice/line', 3610, answers='a', text='hidden', private_read=True)
    put('voice/line', 3700, answers='b', text='hidden')
    put('mind/decision', 3800, cause_id='b', withheld='yes')
    safe = ' '.join(link(cases, bus))
    assert all(s not in safe for s in ('private', 'hidden', 'test prompt', 'linked', 'unrelated'))
    lines = list(link(cases, bus, True))
    assert 'stop ' in lines[1] and ' L1' in lines[1]
    assert 'L2w Q1:body A1:move.nod:started' in lines[3] and 'A1:move.nod:done' in lines[3]
    assert 'L3w' in lines[3] and 'linked' in lines[3] and 'test prompt' in lines[3]
    assert 'no-span' in lines[4] and not any('hidden' in s or 'private' in s for s in lines)
    assert 'no-span' in list(link(cases, []))[1]
    put('voice/line', 3900, answers='a', cut=True, ask='as', text='never show')
    put('voice/saying', 3550, of='as', at=0, words='first', **{'from':0,'to':30})
    put('voice/saying', 3600, of='as', at=6, words='missing', **{'from':30,'to':60})
    for lo, hi in ((0,15),(15,38),(40,60)):
        put('speaker/played', 3650, of='as', **{'from':lo,'to':hi})
    put('hearing/line', 5000, line='loose', start_us=4900000, words='private')
    put('act/progress', 5100, id='light', cause='loose', what='light.green', effect='changed', status='done', at_us=5100000)
    extra = ' '.join(link(cases, bus, True, True))
    assert 'played="first"' in extra and 'missing' not in extra and 'never show' not in extra
    assert 'unlinked L4w' in extra and 'effect=changed' in extra and 'private' not in extra
    put('voice/saying', 4000, of='as', at=0, words='first', private_read=True)
    assert 'played="' not in ' '.join(link(cases, bus, True, True))
    point = [dict(said=[{'from': 5000, 'to': 5000}])]
    assert 'point L4w~' in ' '.join(link(point, bus))
    nearby = [dict(said=[{'from': 5001, 'to': 5001}])]
    assert 'point no-span' in ' '.join(link(nearby, bus))
    put('hearing/line', 5000, line='other', start_us=4999000, words='hidden')
    assert 'point ambiguous no-span' in ' '.join(link(point, bus))
    print('OK')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--audit', action='store_true')
    parser.add_argument('--test', action='store_true')
    parser.add_argument('--scripted', action='store_true', help='approved synthetic test lists only')
    parser.add_argument('folders', type=Path, nargs='*')
    args = parser.parse_args()
    if args.test:
        test()
    elif not args.folders:
        parser.error('supply a list folder')
    for index, folder in enumerate(args.folders, 1):
        print('list', index)
        try:
            for item in link(rows(folder, 'cases'), rows(folder, 'bus'), args.scripted, args.audit):
                print(item)
        except (OSError, ValueError, TypeError, KeyError) as error:
            print('NO RESULT', type(error).__name__)
