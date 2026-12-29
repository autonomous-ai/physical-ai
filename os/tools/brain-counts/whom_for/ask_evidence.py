"""For Builder 4's controlled asks-12 only. Run beside acts_and_next.py --audit.

    python3 -I ask_evidence.py RUN_FOLDER
    python3 -I ask_evidence.py --test

No grades, dialogue, raw IDs or microphone data. Times in ms from the start of
each scripted request on the recorder clock, including the body. Each L is the
same first-seen hearing line number as in acts_and_next. A line can cross a case
boundary. Keep the IDs when reading late answers. The grouping by clock alone
does not assign a reply or movement to anyone.

For speech, intersect the first nonempty phrase with the matching speaker
samples. Print unknown if the first phrase or its start is missing. For
instantaneous changes, the terminal outcome is an upper bound, never a start.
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


def record(cases, bus):
    starts = []
    for case in cases:
        if not re.fullmatch(r'asks-(0[1-9]|1[0-2])', case.get('id', '')) or len(case['said']) != 1:
            raise ValueError('not asks-12')
        starts.append((case['said'][0]['from'], case['id']))
    if not starts or starts != sorted(starts) or any(len(set(x)) != len(x) for x in zip(*starts)):
        raise ValueError('missing, duplicate or unordered cases')
    counts, ids, lines = Counter(), {}, {}
    heard, spoken, shown = {}, [], []
    samples, requests, links = defaultdict(list), {}, {}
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
        elif t == 'voice/line' and b.get('answers'):
            spoken.append((at, b.get('ask'), b['answers'], bool(b.get('cut'))))
        elif t == 'voice/saying' and b.get('of') and b.get('at') == 0 and b.get('words', '').strip():
            heard.setdefault(b['of'], b['from'])
        elif t == 'speaker/played' and b.get('of') and b['to'] > b['from']:
            samples[b['of']].append((b['from'], b['to'], at))

    output = []
    for at, b in events:
        ref, cause, who = requests.get(b['id'], (None, None, None))
        source = links.get(b['id']) or ref or b.get('cause') or cause
        fields = [ask(b['id']), line(source), code(who), code(b['what']), code(b['status'])]
        if b.get('effect'):
            fields.append(code(b['effect']))
        if b.get('undone'):
            fields.append('incomplete')
        if b.get('began') is False:
            fields.append('never-began')
        output.append((at, ' '.join(fields)))

    for end, key, ref, cut in spoken:
        first = heard.get(key)
        begins = [at for lo, hi, at in samples.get(key, ()) if first is not None and lo <= first < hi]
        tag = 'speech ' + ask(key) + ' ' + line(ref)
        if begins:
            output.append((min(begins), tag + ' first'))
        output.append((end, tag + (' cut' if cut else ' end') + ('' if begins else ' first=?')))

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
    send('voice/saying', 1200, of='speech1', at=0, words='redacted', **{'from':12})
    send('speaker/played', 1300, of='other', to=40, **{'from':0})
    send('speaker/played', 1350, of='speech1', to=12, **{'from':0})
    send('speaker/played', 1500, of='speech1', to=18, **{'from':12})
    send('act/request', 1520, id='move1', asked_by='private', **{'from':'talk'})
    send('act/progress', 1650, id='move1', kind='move', what='move.nod', status='started')
    for at, x in [(1700,0),(2000,0.3),(2100,0)]:
        send('body/posture', at, share=90, aim=dict(yaw_rad=0,pitch_rad=x))
    send('act/progress', 2300, id='move1', kind='move', what='move.nod', status='done')
    send('voice/line', 3100, answers='private', ask='speech1', text='redacted')
    send('voice/line', 3110, answers='private', ask='speech2')
    send('world/state', 3200, **{'self':{'light':dict(on=True, colour='blue', level=2)}})
    log = list(record(cases, bus))
    assert '500 speech a2 L1 first' in log and '650 a1 L1 talk move.nod started' in log
    assert '100 speech a2 L1 end' in log and '110 speech a3 L1 end first=?' in log
    assert '1000:90.0,0.0,17.2' in ' '.join(log) and 'blue' in ' '.join(log)
    assert not any('private' in s or 'redacted' in s for s in log)
    assert 'speech' not in ' '.join(record(cases, []))
    print('OK')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--test', action='store_true')
    parser.add_argument('folder', type=Path, nargs='?')
    args = parser.parse_args()
    if args.test:
        test()
    elif args.folder:
        for item in record(read(args.folder,'cases'), read(args.folder,'bus')):
            print(item)
    else:
        parser.error('supply the asks-12 run folder')
