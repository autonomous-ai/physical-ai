"""Rebuild a per-play CSV from four unpacked plays-N artifacts for a run."""
import csv
import json
from math import degrees
import sys
from pathlib import Path


def read(file):
    folder = file.parent
    case, = json.loads(file.read_text())['cases']
    mode = case['mode']
    events = [json.loads(line) for line in (folder / 'audio.log').read_text().splitlines()
              if line.startswith('{') and line.endswith('}')]

    def on(topic, after=0):
        return [r for r in events if r['t'] == topic and r['us'] >= after]

    def only(topic):
        row, = on(topic)
        return row

    start = only('word/start')['us'] - 20_000
    end = only('word/end')['us'] - 20_000
    assert only('word/start')['samples'] == case['word']['samples']
    assert case['request']['speaker'] == case['word']['speaker']
    expected = case.get('transcript', 'Stop.')
    assert [e['p'].get('text') for e in on('voice/heard')] == [case['request']['text'], expected]
    assert 'listening_to=mic2/over_voice' in (folder / 'detector.log').read_text()
    assert events[-1]['us'] > end + 10_000_000

    def ms(t):
        return round((t-end) / 1000, 1) if t is not None else ''

    def first(topic, test, after=start):
        return next((e['us'] for e in on(topic, after) if test(e['p'])), None)

    def before(topic):
        return next((e['p'] for e in reversed(on(topic)) if e['us'] < start), {})

    sent = only('transcript/sent')['us']
    heard, = [e for e in on('hearing/line', start) if e['p'].get('words') == expected]
    detection = first('stop/heard', lambda p: True)
    pause = first('call/verdict', lambda p: p.get('kind') == 'pause')
    stop = first('call/verdict', lambda p: p.get('kind') == 'stop')
    request = first('act/request', lambda p: p.get('action', {}).get('kind') == 'stop')
    hold = first('gate/hold', lambda p: p.get('why') == 'stop')
    quiet = first('voice/state', lambda p: p.get('state') == 'resting') if mode in ('short', 'story') else None
    speaking = before('voice/state').get('state') == 'speaking'
    again = first('voice/state', lambda p: p.get('state') == 'speaking', quiet or start)
    replies = [e['p'].get('text') for e in on('voice/line', start if mode == 'waiting' else sent) if e['p'].get('text')]
    queued = lag = remark = given = said = None
    if mode == 'waiting':
        talk, = [r for r in on('act/request') if r['p'].get('action', {}).get('kind') == 'talk'
                 and 'so funny' in str(r['p'])]
        queued = first('act/progress', lambda p: p.get('status') == 'waits' and p.get('id') == talk['p']['id'], 0)
        answer, = [r for r in on('voice/line') if r['us'] < start]
        assert queued < answer['us'] < start
        given = first('act/turns', lambda p: p.get('turn') == 'given' and p.get('id') == talk['p']['id'], 0)
        said = first('mind/decision', lambda p: p.get('cause_id') == talk['p']['id'] and p.get('said'), 0)
        lag = round((start - answer['us']) / 1000, 1)
        remark = first('voice/line', lambda p: bool(p.get('text')))

    still = resumed = back = relit = act_end = None
    outcome = reason = ''
    if case['act']:
        began, = [e for e in on('act/progress') if e['p'].get('what') == case['act'] and e['p']['status'] == 'started']
        assert began['us'] < start
        ident = began['p']['id']
        done = [e for e in on('robot/outcome', start) if e['p'].get('ask') == ident]
        outcome = done[0]['p']['outcome'] if done else 'active at end'
        act_end = done[0]['us'] if done else None
        reason = done[0]['p'].get('why', '') if done else ''
        if mode in ('light', 'misheard'):
            def owns(p):
                r = p.get('request') or {}
                return any(x == ident or str(x).startswith(ident + '-') for x in (r.get('id'), r.get('cause')))
            assert owns(before('light/show'))
            back = first('light/show', lambda p: not owns(p))
            if back:
                relit = first('light/show', owns, back + 1)
        if mode in ('dance', 'story'):
            still = first('body/posture', lambda p: not p['moving'])
            if still:
                resumed = first('body/posture', lambda p: p['moving'], still + 1)

    # Report body movement separately, including for a pure speech test.
    # Exclude the first second, then cover two full seconds of the stop hold.
    positions = [e['p']['position'] for e in on('body/joint_states', end + 1_000_001)
                 if e['us'] < end + 3_000_000]
    excursion = max((degrees(max(axis)-min(axis)) for axis in zip(*positions)), default=0)
    activity = [r for r in on('body/now', end + 1_000_001)
                if r['p'].get('ask') or r['p'].get('other') or r['p'].get('reflex')]
    if mode == 'waiting':
        talk_done, = [e for e in on('robot/outcome', start) if e['p'].get('ask') == talk['p']['id']]
        outcome = talk_done['p']['outcome']
        reason = talk_done['p'].get('why')
        act_end = talk_done['us']
    check = (folder / 'check.log').read_text().splitlines()
    result, = [line for line in check if line.startswith('CASE ')]
    return dict(seed=case['seed'], kind=mode, transcript=expected, voice=case['word']['speaker'], passed=result.startswith('CASE ok '),
                speaking_at_word=speaking, moving_at_word=before('body/posture').get('moving'), detector_ms=ms(detection),
                pause_ms=ms(pause), transcript_ms=ms(sent), hearing_line_ms=ms(heard['us']),
                stop_verdict_ms=ms(stop), stop_request_ms=ms(request), hold_stop_ms=ms(hold),
                quiet_ms=ms(quiet), still_ms=ms(still), light_back_ms=ms(back),
                voice_again_ms=ms(again), moving_again_ms=ms(resumed), show_again_ms=ms(relit),
                waiting_ms=ms(queued), given_ms=ms(given), said_ms=ms(said), gap_after_reply_ms=lag, later_line_ms=ms(remark),
                later_words=' | '.join(replies), act_outcome=outcome, reason=reason, act_end_ms=ms(act_end),
                degrees_1_to_3s=round(excursion, 1), active_body_after_1s=bool(activity),
                watch_ms=ms(events[-1]['us']), recording=folder.parent.name + '/' + folder.name,
                failure='' if result.startswith('CASE ok ') else result.split(': ', 1)[1].split('heard=')[0].rstrip('; '))


if __name__ == '__main__':
    rows = sorted((read(path) for path in Path(sys.argv[1]).rglob('cases.json')), key=lambda r: r['seed'])
    assert rows and len({r['seed'] for r in rows}) == len(rows)
    out = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator='\n')
    out.writeheader()
    out.writerows(rows)
