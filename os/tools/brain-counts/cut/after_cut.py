"""Find the short interrupted replies that need reading to the end of a played list.

    python3 -IB after_cut.py LIST...   # one folder per scripted play, in order
    python3 -IB after_cut.py --test

For #13270, 8238566823 §5. The 25 characters and 20 s reproduce the
sample, never decide whether something was lost. Use only played lists.
Case and play numbers start at 1. A case by time is only a locator.
The gap is between voice/line reports. A reply is reported at its END.
sound is when the next non-silent block was logged, same the next reply
to a shared question with positive heard. All offsets are ms from the cut.
Review the audible prefix and every later line locally, including replies
to a different line. A short tail or a missing link proves no loss.
Never print a path, identifier, sentence or hearing transcript.
"""
import base64
import collections
import gzip
import json
import lzma
from pathlib import Path
import re
import sys

TOPICS = ('voice/line', 'act/progress', 'speaker/played', 'hearing/line', 'mind/decision')


def source(path):
    for suffix, reader in [('', open), ('.gz', gzip.open), ('.xz', lzma.open)]:
        file = Path(str(path) + suffix)
        if file.is_file():
            return reader(file, 'rt', encoding='utf8')
    return None


def events(stream, default=None):
    with stream:
        for line in stream:
            if not line.strip():
                continue
            row = json.loads(line)
            header = row.get('header') or {}
            topic = row.get('t') or row.get('topic') or header.get('topic') or default
            at = row.get('at', header.get('at_unix_ms'))
            if not isinstance(at, (int, float)):
                raise ValueError
            body = {}
            if topic in TOPICS:
                body = row.get('b', row.get('body'))
                if 'payload_b64' in row:
                    body = json.loads(base64.b64decode(row['payload_b64']))
                if isinstance(body, str):
                    body = json.loads(body)
                if not isinstance(body, dict):
                    raise ValueError
            yield at, topic, body


def recording(folder):
    bus = source(folder / 'bus.jsonl') if folder.is_dir() else source(folder)
    if bus:
        yield from events(bus)
        return
    for topic in TOPICS:
        stream = source(folder / 'lamp' / (topic.replace('/', '_') + '.jsonl'))
        if stream:
            yield from events(stream, topic)


def cases(folder):
    if folder.is_file():
        folder = folder.parent
    stream = source(folder / 'cases.jsonl')
    if stream:
        with stream:
            for number, row in enumerate(stream, 1):
                if not row.strip():
                    continue
                for j, part in enumerate(json.loads(row).get('said') or [], 1):
                    if isinstance(part, dict) and isinstance(part.get('from'), (int, float)):
                        yield part['from'], f'{number}.{j}'


def read(rows, parts):
    voices, ends, starts, lines, decisions = {}, {}, {}, {}, {}
    private, conflict = set(), set()
    last = 0
    for at, topic, b in rows:
        last = max(last, at)
        if any(b.get(field) for field in ('scope', 'private_read', 'care', 'withheld')):
            private.update(x for x in [b.get('line'), b.get('ask'), b.get('id'), b.get('answers')] if x)
        if topic == 'voice/line' and b.get('by') == 'lamp' and b.get('ask'):
            key = b['ask']
            if key in voices and voices[key][1] != b:
                conflict.add(key)
            if key not in voices or at < voices[key][0]:
                voices[key] = (at, b)
        elif topic == 'act/progress' and b.get('kind') == 'speech':
            key = b['id']
            if b.get('status') in ('stopped', 'done', 'failed'):
                end = (b.get('heard'), b.get('why'), b.get('by'))
                if key in ends and ends[key] != end:
                    conflict.add(key)
                ends[key] = end
        elif topic == 'speaker/played' and b.get('of') and (b.get('level') or 0) > 0 and b['to'] > b['from']:
            key = b['of']
            starts[key] = min(starts.get(key, at), at)
        elif topic == 'hearing/line' and b.get('line'):
            key = b['line']
            lines[key] = min(lines.get(key, at), at)
        elif topic == 'mind/decision' and b.get('cause') == 'line':
            decisions.setdefault(b['id'], set()).update(x for x in [b.get('cause_id'), *(b.get('also') or [])] if x)
    if not voices or not ends:
        raise ValueError
    return summarize(voices, ends, starts, lines, decisions, private, conflict, last, sorted(parts))


def summarize(voices, ends, starts, lines, decisions, private, conflict, last, parts):
    counts, found = collections.Counter(), []
    ordered = sorted(voices, key=lambda k: voices[k][0])

    def refs(key):
        ids = [key, re.sub(r'-s\d+$', '', key), re.sub(r'(-p\d+)?(-s\d+)?$', '', key)]
        direct = voices[key][1].get('answers')
        linked = next((decisions[k] for k in ids if k in decisions), set())
        return linked | ({direct} if direct else set())

    links = {key: refs(key) for key in ordered}
    for i, key in enumerate(ordered):
        at, b = voices[key]
        if not b.get('cut'):
            continue
        counts['cut'] += 1
        heard, why, by = ends.get(key, (None, None, None))
        if key in private or links[key] & private:
            counts['withheld'] += 1
        elif key in conflict or type(heard) is not int or heard < 0:
            counts['unknown'] += 1
        elif heard > 25:
            counts['longer'] += 1
        elif why != 'user_interrupted':
            counts['other-person' if by == 'person' else 'other'] += 1
        else:
            later = ordered[i+1:]
            next_ms = voices[later[0]][0] - at if later else None
            if next_ms is not None and next_ms <= 20000:
                counts['within'] += 1
                if any(k not in conflict and (ends.get(k, (0,))[0] or 0) > 0
                       for k in later if voices[k][0] - at <= 20000):
                    continue
                counts['within-unconfirmed'] += 1
            else:
                counts['short-tail' if last - at < 20000 else 'outside'] += 1
            times = sorted(lines[x] for x in links[key] if x in lines)
            where = [max((part for part in parts if part[0] <= t), default=(0, '?'))[1] for t in times]
            case = ','.join(where) or '?'
            next_sound = min((starts[k]-at for k in later if k in starts), default=None)
            same = [k for k in later if links[k] & links[key] and k not in conflict and
                    k not in private and not links[k] & private and (ends.get(k, (0,))[0] or 0) > 0]
            linked = voices[same[0]][0]-at if same else None
            found.append(f'voice={i+1} case~{case} heard={heard} tail={last-at} next={next_ms} '
                         f'sound={next_sound} same={linked} later={len(later)}')
    return counts, found


def test():
    def line(ask, cut, link):
        return {'by': 'lamp', 'ask': ask, 'answers': link, 'cut': cut, 'text': 'private line'}
    def end(ask, n, why):
        return {'id': ask, 'kind': 'speech', 'status': 'stopped' if why else 'done', 'heard': n, 'why': why}
    first = [(11, 'hearing/line', {'line': 'a'}),
             (200, 'voice/line', line('one', True, 'a')),
             (201, 'act/progress', end('one', 25, 'user_interrupted'))]
    later = [(20150, 'speaker/played', {'of': 'other', 'from': 3, 'to': 7, 'level': 1}),
             (20201, 'voice/line', line('other', False, 'b')),
             (29000, 'mind/decision', {'id': 'two', 'cause': 'line', 'cause_id': 'b', 'also': ['a']}),
             (31001, 'act/progress', end('two-p2-s1', 5, None)),
             (31000, 'voice/line', line('two-p2-s1', False, 'b'))]
    result = lambda rows: read(rows, [(0, '1.1'), (15, '2.1')])
    counts, found = result(reversed(first + first + later))
    assert counts == {'cut': 1, 'outside': 1}
    assert found == ['voice=1 case~1.1 heard=25 tail=30801 next=20001 sound=19950 same=30800 later=2']
    on_edge = first + [(20200, 'voice/line', line('next', False, 'c'))]
    assert result(on_edge)[0]['within-unconfirmed'] == 1
    assert result(on_edge + [(20201, 'act/progress', end('next', 1, None))]) == ({'cut': 1, 'within': 1}, [])
    assert result(first + [(30000, 'end', {})])[0]['outside'] == 1
    assert result(first)[0]['short-tail'] == 1
    assert result(first + [(999, 'hearing/line', {'line': 'a', 'care': True})])[0]['withheld'] == 1
    assert result(first + [(201, 'act/progress', end('one', 4, 'user_interrupted'))])[0]['unknown'] == 1
    for n, why, bucket in [(0, 'user_interrupted', 'short-tail'), (26, 'user_interrupted', 'longer'),
                           (8, 'cancelled', 'other'), (None, 'user_interrupted', 'unknown')]:
        assert result(first[:2] + [(201, 'act/progress', end('one', n, why))])[0][bucket] == 1
    print('OK')


def main(args):
    if args == ['--test']:
        return test()
    if not args:
        sys.exit(__doc__)
    total, failed = collections.Counter(), 0
    for i, folder in enumerate(map(Path, args), 1):
        try:
            counts, found = read(recording(folder), cases(folder))
        except (ValueError, OSError, TypeError, AttributeError, KeyError, EOFError, lzma.LZMAError):
            failed += 1
            print(i, 'unreadable or missing topics')
            continue
        total.update(counts)
        for row in found:
            print(i, row)
    print('plays', len(args), 'unreadable', failed, dict(total))


if __name__ == '__main__':
    main(sys.argv[1:])
