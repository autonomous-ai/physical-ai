"""Evidence for the twelve typed follow-ups in yes-and-behind.json, one play per run.

python3 -IB behind_pairs.py PLAY_FOLDER_OR_BUS
python3 -IB behind_pairs.py --test

Match each typed prompt against the controlled list. Never print words or raw IDs.
L = typed line in recording order. R = whole reply to that line, ! cut, ? unavailable.
T = timer alias consistent within a run, followed by its original length in seconds.
Show world snapshots bracketing the two inputs and before the next typed line,
and linked outcomes even if they came late. No grade inferred from proximity.
"""
import argparse
import gzip
import json
from collections import defaultdict
from pathlib import Path
import re


def records(path):
    if path.is_dir():
        path = path / 'bus.jsonl'
    if not path.exists():
        path = path.with_suffix('.jsonl.gz')
    with (gzip.open if path.suffix == '.gz' else open)(path, 'rt') as f:
        for line in f:
            if line.strip():
                r = json.loads(line)
                if r['t'] in ('hearing/line', 'voice/line', 'world/state', 'act/request', 'act/progress'):
                    b = r['b']
                    yield r['at'], r['t'], json.loads(b) if isinstance(b, str) else b


def words(s):
    return re.findall(r"[^\W_]+", (s or '').casefold())


def report(cases, rows):
    typed, refs, timers = {}, {}, {}
    replies, actions = defaultdict(list), defaultdict(list)
    pages, progress = [], []
    for at, topic, b in rows:
        if topic == 'hearing/line' and b.get('final') and b.get('line'):
            key = b['line']
            if b.get('opened') == 'typed' or (b.get('called') or {}).get('why') == 'typed' or key.startswith('typed-'):
                typed.setdefault(key, (at, words(b.get('words'))))
        elif topic == 'voice/line' and b.get('answers'):
            hidden = any(b.get(k) for k in ('private_read', 'withheld', 'scope'))
            replies[b['answers']].append((at, b.get('cut'), [] if hidden else words(b.get('text'))))
        elif topic == 'world/state' and b.get('self'):
            pages.append((at, b['self'].get('timers'), b['self'].get('light')))
        elif topic == 'act/request' and b.get('id'):
            refs[b['id']] = b.get('asked_by') or (b.get('action') or {}).get('answers') or b.get('cause')
        elif topic == 'act/progress' and b.get('kind') in ('timer', 'light'):
            progress.append((at, b))
    for at, b in progress:
        key = b.get('asked_by') or refs.get(b.get('id')) or b.get('cause')
        status = b.get('status')
        if status in ('done', 'failed', 'stopped'):
            op = b.get('what')
            if op not in ('set_timer', 'cancel_reminder', 'cancel_timer', 'cancel_all'):
                op = b['kind']
            actions[key].append((at, op + '/' + status))

    order = sorted(typed, key=lambda k: typed[k][0])
    labels = {k: i for i, k in enumerate(order, 1)}
    pages.sort(key=lambda row: row[0])

    def alias(item):
        name = timers.setdefault(item['id'], len(timers)+1)
        seconds = round((item['due_unix_ms'] - item['set_unix_ms'])/1000)
        return f'T{name}/{seconds}'

    def state(page):
        at, schedule, light = page
        t = '?'
        if schedule is not None and 'items' in schedule:
            items = [alias(x) for x in schedule['items'] if x.get('kind') == 'timer']
            t = (','.join(sorted(items)) or 'empty') + ('+more' if schedule.get('more') else '')
        l = '?'
        if light:
            colour = light.get('colour')
            if colour not in 'yellow red green blue cyan purple orange pink white warm'.split():
                colour = '?'
            by = labels.get(light.get('asked_by'), '-')
            l = f"{colour}/{light.get('level')}" if light.get('on') else 'off'
            l += ('+' if light.get('drawn') else '-') + f'/L{by}'
        return f'{t} {l}'

    yield f'typed={len(typed)} pages={len(pages)} linked-voice={sum(map(len, replies.values()))}'
    for case in cases:
        if case['kind'] != 'behind':
            continue
        code = case['id']
        matches = [[k for k in order if typed[k][1] == words(prompt)] for _, prompt in case['say']]
        # Two different questions have the same follow-up. Pair both parts
        # before looking for uniqueness. No nearest-time fallback.
        pairs = [(a, b) for a in matches[0] for b in matches[1] if labels[b] == labels[a]+1]
        if len(pairs) != 1:
            yield f'{code} match counts {list(map(len, matches))} adjacent pairs={len(pairs)}'
            continue
        a, b = pairs[0]
        start, second = typed[a][0], typed[b][0]
        stop = typed[order[labels[b]]][0] if labels[b] < len(order) else float('inf')
        yield f'{code} L{labels[a]},L{labels[b]} gap={second-start}'
        for k in (a, b):
            events = [f'{op}@{at-start}' for at, op in actions[k]]
            events += [('!' if cut else 'R' if text else '?')+f'{len(text)}@{at-start}' for at, cut, text in replies[k]]
            yield f'  L{labels[k]} ' + (' '.join(events) or '-')
        if all(len(replies[k]) == 1 and not replies[k][0][1] and replies[k][0][2] for k in (a,b)):
            first, last = (replies[k][0][2] for k in (a,b))
            yield f'  same words={first == last} first ended before second={replies[a][0][0] <= second}'
        for label, lo, hi in (('prior',float('-inf'),start),('first',start,second),('second',second,stop)):
            window = [p for p in pages if lo <= p[0] < hi]
            if not window:
                yield f'  {label} ?'
                continue
            changes = []
            for p in (window[-1:] if label == 'prior' else window):
                value = state(p)
                if not changes or value != changes[-1][1]:
                    changes.append((p[0]-start,value))
            yield f'  {label} through {window[-1][0]-start}: ' + ' '.join(f'{v}@{t}' for t,v in changes)


def test():
    cases = [dict(kind='behind', id='behind-01', say=[[0,'one'],[0,'two']])]
    rows = [(t,'hearing/line',dict(line=k, final=True, opened='typed', words=w))
            for t,k,w in [(10,'a','one'),(40,'b','two'),(80,'c','three')]]
    rows += [(20,'voice/line',dict(answers='a',text='Private!')),
             (90,'voice/line',dict(answers='b',text='private')),
             (45,'act/request',dict(id='private',asked_by='b')),
             (60,'act/progress',dict(kind='timer',what='cancel_reminder',id='private',status='done'))]
    for t, ids in [(1,[11]),(30,[11,22]),(70,[22]),(81,[])]:
        items = [dict(id=i,kind='timer',set_unix_ms=0,due_unix_ms=i*1000) for i in ids]
        rows.append((t,'world/state',{'self':dict(timers=dict(items=items), light=dict(on=True,colour='warm',level=3,drawn=True,asked_by='b'))}))
    text = '\n'.join(report(cases, rows))
    assert 'same words=True' in text and 'private' not in text.lower() and 'cancel_reminder/done@50' in text
    assert 'T1/11,T2/22' in text and 'second through 60: T2/22 warm/3+/L2' in text and 'empty' not in text
    duplicate = (100,'hearing/line',dict(line='d',final=True,opened='typed',words='two'))
    assert 'L1,L2' in '\n'.join(report(cases, rows+[duplicate]))
    assert 'adjacent pairs=0' in '\n'.join(report(cases, rows[:1]+rows[2:]+[duplicate]))
    rows[4][2]['cut'] = True
    assert 'same words=' not in '\n'.join(report(cases, rows))
    assert 'match counts [1, 0]' in '\n'.join(report(cases, rows[:1]))
    print('ok')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('bus', nargs='?', type=Path)
    parser.add_argument('--test', action='store_true')
    args = parser.parse_args()
    if args.test:
        test()
    elif args.bus:
        source = Path(__file__).resolve().parents[1] / 'every-skill' / 'yes-and-behind.json'
        for line in report(json.loads(source.read_text()), records(args.bus)):
            print(line)
    else:
        parser.error('supply the trial folder or bus')
