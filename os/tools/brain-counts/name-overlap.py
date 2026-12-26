"""Compare settled lines in a names48 run with its clip times, locally.

python3 os/tools/brain-counts/name-overlap.py /path/to/y1-names48
All durations in ms. No sound or transcripts printed. A positive overlap
only shows that the clip could have been heard. It cannot identify a speaker.
The bus receipt clock includes transport delay. Check borderline times by ear.
"""
import json
from pathlib import Path
import sys


def read(bus):
    lines, sounds, settled = {}, [], []
    for raw in bus:
        head = raw[:80]
        if '"hearing/line"' in head:
            b = json.loads(raw)['b']
            if b.get('final'):
                lines[b['line']] = b
        elif '"call/verdict"' in head:
            d = json.loads(raw)
            if d['b'].get('settled') and d['b'].get('line'):
                settled.append((d['at'], d['b']))
        elif '"name/heard"' in head:
            d = json.loads(raw)
            b = d['b']
            if not b.get('rising'):
                sounds.append((b['score'], d['at'] - b['ago_ms']))
    return lines, sounds, settled


def compare(clips, bus):
    lines, sounds, settled = read(bus)
    for number, (at, v) in enumerate(settled, 1):
        score = v.get('score')
        line = lines.get(v['line'])
        if not line:
            print(number, score, 'missing final')
            continue
        start = at - v['waited_ms']
        delta = (v['at_us'] - line['start_us']) // 1000 - v['waited_ms']
        duration = (line.get('sound') or {}).get('for_ms')
        if duration is None and v.get('ended_us'):
            duration = (v['ended_us'] - line['start_us']) // 1000
        if not duration or duration < 0 or abs(delta) > 1:
            print(number, score, 'check clocks or missing duration', delta, duration)
            continue
        end = start + duration
        offsets = [t - start for s, t in sounds if s == score]
        # Don't guess which occurrence to use when scores repeat.
        offset = offsets[0] if len(offsets) == 1 else '?'
        before, after, clip = max(clips, key=lambda c: min(end, c[1]) - max(start, c[0]))
        overlap = max(0, min(end, after) - max(start, before))
        print(number, score, 'open' if v['called']['open'] else 'shut',
              len((line.get('words') or '').split()), clip, start - before,
              start - after, duration, overlap, offset)


if __name__ == '__main__':
    run = Path(sys.argv[1])
    cases = [json.loads(row) for row in (run / 'cases.jsonl').read_text().splitlines() if row.strip()]
    clips = [(s['from'], s['to'], i) for i, c in enumerate(cases, 1)
             for s in c.get('said') or [] if isinstance(s, dict) and s.get('to')]
    if not clips:
        sys.exit('No timed clips')
    print('line# score verdict words# clip# start-from start-to duration overlap name-from-line')
    with (run / 'bus.jsonl').open(errors='replace') as f:
        compare(clips, f)
