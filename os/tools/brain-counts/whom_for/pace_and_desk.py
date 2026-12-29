"""What the writer actually saw on bdf4432363. No dialogue or identifiers.

    python3 -IB pace_and_desk.py --pace COMPLAINTS24 --desk YES_AND_BEHIND --day DAY...
    python3 -IB pace_and_desk.py --test

BUS is the typed list folder or bus.jsonl[.gz]. DAY is the corresponding
day.*.jsonl[.gz] or its folder. Match only by line ID. Each round records
only new messages. Report system context separately from tool results.
"""
import argparse
from collections import defaultdict
import gzip
import json
from pathlib import Path
import re


def rows(path):
    with (gzip.open if path.suffix == '.gz' else open)(path, 'rt') as f:
        for line in f:
            if line.strip():
                yield json.loads(line)


def load_bus(path):
    if not path.is_dir():
        return rows(path)
    file = path / 'bus.jsonl'
    return rows(file if file.exists() else path / 'bus.jsonl.gz')


def selection(bus, expected, take):
    ids, events, refs = {}, defaultdict(list), {}
    for row in bus:
        t = row.get('t', row.get('topic'))
        if t not in ('hearing/line', 'voice/line', 'act/request', 'act/progress'):
            continue
        b = row.get('b', row.get('body'))
        if isinstance(b, str):
            b = json.loads(b)
        if not isinstance(b, dict):
            continue
        if t == 'hearing/line' and b.get('final') and b.get('line'):
            if b['line'].startswith('typed-') or (b.get('called') or {}).get('why') == 'typed' or b.get('opened') == 'typed':
                ids.setdefault(b['line'], len(ids)+1)
        elif t == 'voice/line' and b.get('answers'):
            hidden = any(b.get(k) for k in ('private_read','withheld','scope'))
            events[b['answers']].append('voice:?' if hidden else 'voice:'+signals(b.get('text') or ''))
        elif t == 'act/request' and b.get('id'):
            refs[b['id']] = b.get('asked_by') or (b.get('action') or {}).get('answers') or b.get('cause')
        elif t == 'act/progress' and b.get('kind') in ('light','setting'):
            if b.get('status') in ('failed','stopped','done'):
                key = b.get('asked_by') or refs.get(b.get('id')) or b.get('cause')
                why = b.get('why')
                reason = why if why in ('uncertain','not_known','no_answer','not_there') else 'other' if why else '-'
                events[key].append(f"{b['kind']}/{b['status']}/{reason}")
    if len(ids) != expected:
        raise ValueError(f'expected {expected} distinct typed lines, found {len(ids)}')
    return {key: (take[i], events[key]) for key, i in ids.items() if i in take}


def signals(text):
    text = text.lower()
    found = []
    if re.search(r'\bdesk\b', text):
        found.append('desk')
    if any(s in text for s in ('you see no face now','you have seen no face','"people_in_view":0','"people_in_view": 0')):
        found.append('no-face')
    if re.search(r"\b(nobody|no one|no-one|empty desk|not at the desk|isn't in view|not in view)\b",text):
        found.append('absence')
    if 'not come: it may be done or not' in text:
        found.append('unknown-result')
    if "can't tell yet whether it was done" in text:
        found.append('uncertainty-note')
    return '+'.join(found) or '-'


def call_code(call):
    name = call.get('name')
    args = call.get('args') or {}
    if name == 'set_setting' and isinstance(args,dict) and args.get('name') == 'speech_speed':
        v = args.get('value')
        return 'pace/'+(v if v in ('slow','normal','fast') else '?')
    return name if name in ('set_setting','light','get_setting','get_settings') else 'other'


def tool(data):
    if isinstance(data,str):
        try:
            data = json.loads(data)
        except ValueError:
            pass
    facts = []
    if isinstance(data, dict):
        for k, options in [('ok', (True,False,'maybe')),('state',('failed','not_done','done','started')),
                           ('why',('uncertain','not_there','not_known','no_answer'))]:
            if k in data:
                facts.append(k+'='+ (str(data[k]) if data[k] in options else 'other'))
        facts += [k for k in ('next','result','error') if k in data]
    return '/'.join(facts+[signals(json.dumps(data))])


def describe(kind, f, w):
    if kind == 'result':
        return 'result '+call_code({'name': f.get('call')})+' '+tool(w.get('result'))
    round_no = f.get('round')
    label = 'r'+(str(round_no) if isinstance(round_no,int) else '?')
    if kind == 'answered':
        calls = [call_code(c) for c in w.get('calls') or []]
        return label+' wrote='+signals(w.get('text') or '')+' calls='+(','.join(calls) or '-')
    out = []
    for msg in w.get('messages') or []:
        role = msg.get('role')
        content = msg.get('content')
        if role == 'tool':
            out.append('tool='+tool(content))
        elif role in ('system','user','assistant'):
            text = json.dumps(content)
            pace = re.findall(r'Your speaking pace now: (slow|normal|fast)\b', text)
            flag = signals(text)
            if role == 'system' or pace or flag != '-':
                out.append(role+'='+flag+('/pace:'+','.join(pace) if pace else ''))
    return label+' received '+(' '.join(out) or '-')


def report(selected, day):
    evidence = defaultdict(list)
    for row in day:
        kind = row.get('what')
        if row.get('by') not in ('mind','talker') or kind not in ('asked','answered','result'):
            continue
        f = row.get('facts') or row
        key = f.get('cause_id')
        if key not in selected or f.get('cause') != 'line':
            continue
        w = row.get('words') or row
        if row.get('withheld') or f.get('withheld') or not isinstance(w, dict):
            detail = 'withheld'
        else:
            detail = describe(kind, f, w)
        evidence[key].append(detail)
    for key, (code, events) in selected.items():
        yield code+' '+(' '.join(events) or 'no bus result')
        yield from ('  '+s for s in evidence[key] or ['no linked records'])


def test():
    b = [{'t':'hearing/line','b':dict(final=True,line='typed-secret')},
         {'t':'act/request','b':dict(id='secret',asked_by='typed-secret')},
         {'t':'act/progress','b':dict(id='secret',kind='light',status='failed',why='uncertain')}]
    s = selection(b, 1, {1:'08'})
    def row(kind, **w):
        return dict(by='mind',what=kind,facts=dict(cause='line',cause_id='typed-secret',round=1),words=w)
    a = row('asked',messages=[dict(role='system',content=[{},'secret Your speaking pace now: normal. You see no face now.']),
                              dict(role='tool',content='{"ok":"maybe","next":"secret"}')])
    c = row('answered',calls=[dict(name='set_setting',args=dict(name='speech_speed',value='fast'))],text='secret desk')
    out = ' '.join(report(s,[a,c,dict(a,withheld=True),dict(c,facts=dict(cause='line',cause_id='other'))]))
    assert all(x in out for x in ['pace:normal','no-face','tool=ok=maybe/next','light/failed/uncertain','pace/fast','withheld'])
    assert 'secret' not in out and out.count('desk')==1 and out.count('pace:normal')==1
    assert 'no linked records' in ' '.join(report(s,[]))
    print('ok')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--test',action='store_true')
    parser.add_argument('--pace',type=Path)
    parser.add_argument('--desk',type=Path)
    parser.add_argument('--day',type=Path,nargs='+')
    a = parser.parse_args()
    if a.test:
        test()
    elif a.pace or a.desk:
        selected = {}
        if a.pace:
            selected.update(selection(load_bus(a.pace),24,{i:f'pace-{i:02}' for i in (3,4,10,11,12,18,19)}))
        if a.desk:
            other = selection(load_bus(a.desk),50,{39:'08.1',40:'08.2'})
            if selected.keys() & other.keys():
                raise ValueError('ambiguous lines, run separately')
            selected.update(other)
        files = sorted({p for d in a.day or [] for p in (d.glob('day.*.jsonl*') if d.is_dir() else [d])
                        if p.name.endswith(('.jsonl','.jsonl.gz'))})
        print('day files',len(files))
        for line in report(selected,(r for p in files for r in rows(p))):
            print(line)
    else:
        parser.error('supply a typed list')
