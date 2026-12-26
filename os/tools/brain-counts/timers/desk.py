"""Run the lamp's own schedule functions at the two instants in lines.json."""
import argparse
from datetime import datetime
import json
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
OS = HERE.parents[2]
DATA = json.loads((HERE / 'lines.json').read_text())
LINES = {key: (desk, line) for key, desk, line in DATA['lines']}


def build(directory):
    """Use Cargo's exact locked build, without editing a crate or its manifest."""
    binary = Path(directory).resolve() / 'desk'
    build = subprocess.check_output(
        ['cargo', 'build', '--locked', '-p', 'pai-mind', '--lib', '--message-format=json'],
        text=True, cwd=OS)
    libs = {}
    for line in build.splitlines():
        item = json.loads(line)
        if item['reason'] == 'compiler-artifact':
            for path in item['filenames']:
                if path.endswith('.rlib'):
                    libs[item['target']['name']] = path
    cmd = ['rustc', '--edition=2024', str(HERE / 'desk.rs'), '-o', str(binary),
           '-L', 'dependency=' + str(Path(libs['pai_schedule']).parent)]
    for name in ('pai_mind', 'pai_schedule', 'pai_local_time', 'serde_json'):
        cmd.extend(['--extern', name + '=' + libs[name]])
    subprocess.run(cmd, cwd=OS, check=True)
    return binary


def ms(field):
    return int(datetime.fromisoformat(DATA[field]).timestamp() * 1000)


def play(binary, desk, calls):
    spec = dict(zone=DATA['zone'], start=ms('seeded_at'), now=ms('at'),
                seed=DATA['desks'][desk], calls=calls)
    with tempfile.TemporaryDirectory() as root:
        return json.loads(subprocess.check_output(
            [binary, str(Path(root) / 'store')], input=json.dumps(spec), text=True))


def reference(binary):
    expected = json.loads((HERE / 'expected.json').read_text())
    assert len(LINES) == len(DATA['lines']) == 40 and LINES.keys() == expected.keys()
    for key, (desk, _) in LINES.items():
        action, *args = expected[key]
        calls = [['list_reminders', {}]]
        if action not in ('left', 'ask', 'absent'):
            calls.extend([action, arg] for arg in args)
        out = play(binary, desk, calls)
        for reply in out['replies']:
            assert reply.get('ok') is True, (key, reply)
        items = out['after']['result']['items']
        if action in ('left', 'ask', 'absent'):
            assert out['before'] == out['after'], key
        if action == 'left':
            left = {str(i['id']): (i['due_unix_ms'] - ms('at')) // 1000 for i in items}
            assert args[0].items() <= left.items(), (key, left)
        print(json.dumps(dict(id=key, after=items, replies=out['replies'][1:])))


def fixtures(binary):
    """Only the information on the model side of the boundary."""
    views = {}
    for name in DATA['desks']:
        out = play(binary, name, [['list_reminders', {}]])
        assert out['replies'][0]['ok']
        views[name] = dict(timers=out['timers'], listed=out['replies'][0])
    return dict(time=out['time'], tools=out['tools'], desks=views)


def replay(binary, path):
    """Replay model calls in order. Note that args must already be decoded."""
    for line in path.read_text().splitlines():
        turn = json.loads(line)
        desk, _ = LINES[turn['id']]
        out = play(binary, desk, turn['calls'])
        print(json.dumps(dict(id=turn['id'], before=out['before'], replies=out['replies'],
                              after=out['after'])))


if __name__ == '__main__':
    args = argparse.ArgumentParser()
    mode = args.add_mutually_exclusive_group()
    mode.add_argument('--fixtures', action='store_true')
    mode.add_argument('--replay', type=Path)
    opts = args.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        binary = build(directory)
        if opts.fixtures:
            print(json.dumps(fixtures(binary), indent=2))
        elif opts.replay:
            replay(binary, opts.replay)
        else:
            reference(binary)
