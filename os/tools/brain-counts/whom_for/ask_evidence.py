"""For Builder 4's controlled asks-12 only. Run beside acts_and_next.py --audit.

    python3 -I ask_evidence.py RUN_FOLDER
    python3 -I ask_evidence.py --test
    python3 -I ask_evidence.py --audit-first SAVED_RUN_FOLDER ...

No grades, dialogue, raw IDs or microphone data. Times in ms from the start of
each scripted request on the recorder clock, including the body. Each L is the
same first-seen hearing line number as in acts_and_next. A line can cross a case
boundary. Keep the IDs when reading late answers. The grouping by clock alone
does not assign a reply or movement to anyone.

First sound = the first nonzero speaker block inside the first phrase, a proxy
for the first word. Report its receipt time. Lag bounds use the lamp clock
alone (act/progress.at_us minus speaker/played.end_us and start_us). For
a light with only a completion, done-by-us is an upper bound on start lag
only after the change itself is confirmed. A large bound cannot prove lateness.
"""
import argparse
from collections import defaultdict, Counter
import gzip
import json
import math
from pathlib import Path
import re

TOPICS = ('hearing/line', 'act/request', 'act/progress', 'body/posture',
          'body/joint_states', 'world/state', 'voice/line', 'voice/saying', 'speaker/played')


def read(folder, name):
    path = folder / (name + '.jsonl')
    if not path.exists():
        path = path.with_suffix('.jsonl.gz')
    with (gzip.open if path.suffix == '.gz' else open)(path, 'rt') as stream:
        for line in stream:
            if line.strip():
                yield json.loads(line)


def code(s):
    return s if isinstance(s, str) and re.fullmatch('[a-zA-Z0-9._-]+', s) else '?'


class Speech:
    """By speech ask only. Keep no words or microphone data."""

    def __init__(self):
        self.lines = []
        self.blocks = defaultdict(list)
        self.phrases = defaultdict(dict)
        self.hidden = set()

    def take(self, topic, at, b):
        if topic == 'voice/line' and b.get('answers'):
            key = b.get('ask')
            self.lines.append((at, key, b['answers'], bool(b.get('cut'))))
        else:
            key = b.get('of')
        if not key:
            return
        if b.get('private_read') or b.get('withheld') or b.get('scope'):
            self.hidden.add(key)
        if topic == 'voice/saying' and b.get('at') == 0 and (b.get('words') or '').strip():
            # Start and end are separate messages. Repeated at=0 with a new
            # sample start replaces a previous attempt (contract 0.476).
            self.phrases[key][b['from']] = b.get('to')
        elif topic == 'speaker/played' and b['to'] > b['from']:
            self.blocks[key].append((b['from'], b['to'], at, b.get('level'),
                                     b.get('start_us'), b.get('end_us')))

    def first(self, key):
        if key in self.hidden:
            return None, 'private'
        phrases = self.phrases.get(key)
        if not phrases:
            return None, 'no-first-phrase'
        start = next(reversed(phrases))
        end = phrases[start]
        if end is None:
            return None, 'no-phrase-end'
        # A retry replaces the metadata, but cannot erase previously heard
        # sound. Do not count the later attempt as first if both could sound.
        if len(phrases) > 1 and any(lo < start and hi > min(phrases) and level != 0
                                    for lo, hi, _, level, *_ in self.blocks[key]):
            return None, 'earlier-attempt'
        cursor = start
        for block in sorted(self.blocks[key], key=lambda x: x[0]):
            lo, hi, _, level, _, _ = block
            if hi <= cursor:
                continue
            if lo > cursor:
                return None, 'missing-samples'
            if not isinstance(level, (int, float)) or not 0 <= level <= 1:
                return None, 'no-level'
            if level > 0:
                if lo < start or hi > end:
                    return None, 'straddles-phrase'
                return block, 'after-silence' if lo > start else 'at-start'
            cursor = hi
            if cursor >= end:
                return None, 'silent-phrase'
        return None, 'missing-samples'


def audit(folders):
    """Use the saved bus alone. Compare the old marker with the new one."""
    counts = Counter()
    for folder in folders:
        speech = Speech()
        for row in read(folder, 'bus'):
            if row['t'] in ('voice/line', 'voice/saying', 'speaker/played'):
                b = row['b']
                speech.take(row['t'], row['at'], json.loads(b) if isinstance(b, str) else b)
        for _, key, _, _ in speech.lines:
            counts['linked'] += 1
            block, why = speech.first(key)
            counts[why] += 1
            if why == 'private':
                continue
            starts = speech.phrases.get(key, {})
            if len(starts) > 1:
                counts['retry'] += 1
            old = next(iter(starts), None)
            before = min((at for lo, hi, at, *_ in speech.blocks.get(key, [])
                          if old is not None and lo <= old < hi), default=None)
            if before is not None:
                counts['previously-timed'] += 1
                counts['now-unknown' if not block else
                       'same-time' if before == block[2] else 'different-time'] += 1
            elif block:
                counts['newly-timed'] += 1
    print('plays', len(folders), ' '.join(f'{k}={v}' for k, v in sorted(counts.items())))


def record(cases, bus):
    starts = []
    for case in cases:
        if not re.fullmatch(r'asks-(0[1-9]|1[0-2])', case.get('id', '')) or len(case['said']) != 1:
            raise ValueError('not asks-12')
        starts.append((case['said'][0]['from'], case['id']))
    if not starts or starts != sorted(starts) or any(len(set(x)) != len(x) for x in zip(*starts)):
        raise ValueError('missing, duplicate or unordered cases')
    counts, ids, lines = Counter(), {}, {}
    speech, shown = Speech(), []
    requests, links = {}, {}
    events, angles, joints, stands = [], [], [], []
    labels = []

    def line(key):
        return 'L' + str(lines.get(key, '?')) if key else '-'

    def ask(key):
        return 'a' + str(ids.setdefault(key, len(ids) + 1)) if key else '-'

    for row in bus:
        t = row['t']
        if t not in TOPICS:
            continue
        counts[t] += 1
        at, b = row['at'], row['b']
        if isinstance(b, str):
            b = json.loads(b)
        if t == 'hearing/line' and b.get('line'):
            lines.setdefault(b['line'], len(lines) + 1)
        elif t == 'act/request':
            action = b.get('action') or {}
            requests[b['id']] = (b.get('asked_by') or action.get('answers'), b.get('cause'), b.get('from'))
        elif t == 'act/progress' and b.get('kind') in ('move', 'light'):
            if b.get('asked_by'):
                links[b['id']] = b['asked_by']
            events.append((at, b))
        elif t == 'body/posture':
            aim = b.get('aim') or {}
            if 'yaw_rad' in aim and 'pitch_rad' in aim:
                angles.append((at, (b['share'], math.degrees(aim['yaw_rad']), math.degrees(aim['pitch_rad']))))
        elif t == 'body/joint_states':
            names = [code(x) for x in b['name']]
            if not labels:
                labels = names
            if labels == names and len(labels) == len(b['position']):
                joints.append((at, tuple(math.degrees(x) for x in b['position'])))
        elif t == 'world/state':
            lamp = b.get('self') or {}
            posture = lamp.get('posture') or {}
            if 'share' in posture:
                stands.append((at, (posture['share'],)))
            light = lamp.get('light') or {}
            state = (light.get('on'), code(light.get('colour')), light.get('level'),
                     code(light.get('whose')), light.get('drawn'), light.get('asked_by'), light.get('ask'))
            shown.append((at, state))
        elif t in ('voice/line', 'voice/saying', 'speaker/played'):
            speech.take(t, at, b)

    output = []
    starts_by_line = defaultdict(list)
    completions = defaultdict(list)
    started = {b['id'] for _, b in events if b['status'] == 'started'}
    for at, b in events:
        ref, cause, who = requests.get(b['id'], (None, None, None))
        source = links.get(b['id']) or ref or b.get('cause') or cause
        if source and b['status'] == 'started' and b.get('at_us') and b.get('began', True):
            starts_by_line[source].append((ask(b['id']), b['at_us']))
        elif (source and b['kind'] == 'light' and b['status'] == 'done' and b['id'] not in started
              and (b.get('at_us') or 0) > 0 and b.get('began', True) and not b.get('undone')):
            completions[source].append((ask(b['id']), b['at_us']))
        fields = [ask(b['id']), line(source), code(who), code(b['what']), code(b['status'])]
        if b.get('effect'):
            fields.append(code(b['effect']))
        if b.get('undone'):
            fields.append('incomplete')
        if b.get('began') is False:
            fields.append('never-began')
        output.append((at, ' '.join(fields)))

    for end, key, ref, cut in speech.lines:
        block, why = speech.first(key)
        tag = 'speech ' + ask(key) + ' ' + line(ref)
        if block:
            _, _, at, _, lo, hi = block
            detail = [tag, 'first-sound', why]
            if lo is not None and hi is not None and 0 < lo < hi:
                for number, began in starts_by_line[ref]:
                    detail.append(f'{number} lag-us={began-hi}..{began-lo}')
                for number, done in completions[ref]:
                    detail.append(f'{number} done-by-us={done-lo}')
            output.append((at, ' '.join(detail)))
        output.append((end, tag + (' cut' if cut else ' end') +
                       ('' if block else ' first=? ' + why)))

    last = None
    for at, state in shown:
        if state != last:
            on, colour, level, owner, drawn, ref, key = state
            output.append((at, f'light {on} {colour} {level} {owner} drawn={drawn} {line(ref)} {ask(key)}'))
            last = state

    yield 'topics ' + ' '.join('%s=%d' % (t, counts[t]) for t in TOPICS)
    yield 'body: stand %, yaw deg (+left), pitch deg (+up). joints: ' + ','.join(labels)
    output.sort()
    for at, what in output:
        if at < starts[0][0]:
            yield 'before %d %s' % (at - starts[0][0], what)
    for i, (lo, name) in enumerate(starts):
        hi = starts[i+1][0] if i+1 < len(starts) else math.inf
        yield name
        for at, what in output:
            if lo <= at < hi:
                yield '%d %s' % (at-lo, what)
        for label, data in [('body', angles), ('joints', joints), ('stand', stands)]:
            rows = [(at, v) for at, v in data if lo <= at < hi]
            if not rows:
                continue
            # Show time order of extremes as well as the range during each movement.
            def describe(points):
                if not points:
                    return '?'
                selected = {0, len(points)-1}
                for j in range(len(points[0][1])):
                    for fn in (min, max):
                        selected.add(fn(range(len(points)), key=lambda k: points[k][1][j]))
                return ' '.join('%d:%s' % (points[k][0]-lo, ','.join('%.1f'%x for x in points[k][1])) for k in sorted(selected))
            yield label + ' ' + describe(rows)
            for at, b in events:
                if not lo <= at < hi or b['kind'] != 'move' or b['status'] != 'started':
                    continue
                end = min((e for e, x in events if e >= at and x['id'] == b['id'] and
                           x['status'] in ('done','failed','stopped')), default=None)
                if end is not None:
                    yield label + ' ' + ask(b['id']) + ' ' + describe([(t,v) for t,v in data if at <= t <= end])


def test():
    cases = [dict(id='asks-01', said=[{'from':1000}]), dict(id='asks-02', said=[{'from':3000}])]
    bus = []
    def send(t, when, **b):
        bus.append(dict(t=t, at=when, b=b))
    send('hearing/line', 1100, line='private', words='redacted')
    send('voice/saying', 1200, of='speech1', at=0, words='redacted', to=24, **{'from':12})
    send('speaker/played', 1300, of='other', to=40, **{'from':0})
    send('speaker/played', 1350, of='speech1', to=12, **{'from':0})
    send('speaker/played', 1500, of='speech1', to=18, level=0, **{'from':12})
    send('speaker/played', 1510, of='speech1', to=24, level=.1,
         start_us=100000, end_us=110000, **{'from':18})
    send('act/request', 1520, id='move1', asked_by='private', **{'from':'talk'})
    send('act/progress', 1650, id='move1', at_us=230000, kind='move', what='move.nod', status='started')
    for at, x in [(1700,0),(2000,0.3),(2100,0)]:
        send('body/posture', at, share=90, aim=dict(yaw_rad=0,pitch_rad=x))
    send('act/progress', 2300, id='move1', kind='move', what='move.nod', status='done')
    send('voice/line', 3100, answers='private', ask='speech1', text='redacted')
    send('voice/line', 3110, answers='private', ask='speech2')
    send('world/state', 3200, **{'self':{'light':dict(on=True, colour='blue', level=2)}})
    log = list(record(cases, bus))
    assert '510 speech a2 L1 first-sound after-silence a1 lag-us=120000..130000' in log and '650 a1 L1 talk move.nod started' in log
    assert '100 speech a2 L1 end' in log and '110 speech a3 L1 end first=? no-first-phrase' in log
    assert '1000:90.0,0.0,17.2' in ' '.join(log) and 'blue' in ' '.join(log)
    assert not any('private' in s or 'redacted' in s for s in log)
    assert 'speech' not in ' '.join(record(cases, []))
    # Completions give a one-sided bound only, never a substitute for started.
    def evidence(*updates):
        extra = [dict(t='act/progress', at=3500, b=u) for u in updates]
        return next(s for s in record(cases, bus+extra) if 'first-sound' in s)

    for delta in (1999999, 2000000, 2000001):
        done = dict(id='one', asked_by='private', kind='light', what='light.1',
                    at_us=100000+delta, status='done')
        assert evidence(done).endswith(f'done-by-us={delta}')
        for change in (dict(asked_by='other'), dict(status='failed'), dict(undone=True),
                       dict(began=False), dict(at_us=0), dict(kind='move')):
            assert 'done-by-us' not in evidence({**done, **change})
        explicit = evidence(done, dict(done, status='started', at_us=120000))
        assert 'done-by-us' not in explicit and 'lag-us=10000..20000' in explicit
    # A later phrase, another ask or a missing range cannot start the clock.
    def check(blocks, expected, retry=False, private=False):
        speech = Speech()
        for start in ([0, 20] if retry else [0]):
            phrase = {'at': 0, 'of': 'ours', 'words': 'hidden', 'from': start}
            speech.take('voice/saying', 0, phrase)
            speech.take('voice/saying', 1, dict(phrase, to=start+20, private_read=private))
        speech.take('voice/saying', 2, dict(phrase, at=6, to=80))
        for i, (key, lo, hi, level) in enumerate(blocks):
            speech.take('speaker/played', i, {'of':key,'from':lo,'to':hi,'level':level})
        block, why = speech.first('ours')
        assert why == expected, (why, expected)
        assert (block is not None) == (why in ('at-start', 'after-silence'))
    muted = ('ours', 0, 20, 0)
    sound = ('ours', 0, 20, .1)
    later = ('ours', 20, 40, .1)
    check([sound], 'at-start')
    check([muted, ('other', 0, 10, .1), later], 'silent-phrase')
    check([later], 'missing-samples')
    check([('ours', 0, 10, 0), ('ours', 12, 20, .2)], 'missing-samples')
    check([('ours', 0, 22, .2)], 'straddles-phrase')
    check([('ours', 0, 20, None)], 'no-level')
    check([sound], 'private', private=True)
    check([muted, later], 'at-start', retry=True)
    check([sound, later], 'earlier-attempt', retry=True)
    print('OK')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--test', action='store_true')
    parser.add_argument('folder', type=Path, nargs='?')
    parser.add_argument('--audit-first', type=Path, nargs='+')
    args = parser.parse_args()
    if args.test:
        test()
    elif args.audit_first:
        audit(args.audit_first)
    elif args.folder:
        for item in record(read(args.folder,'cases'), read(args.folder,'bus')):
            print(item)
    else:
        parser.error('supply the asks-12 run folder')
