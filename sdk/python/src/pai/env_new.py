"""Create a small playable environment without downloading a reference."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from .sim_files import valid_id

ROOM = """import * as T from 'three';
import type { RoomBuild, RoomContext } from './index';

export async function build(_ctx: RoomContext): Promise<RoomBuild> {
  const root = new T.Group();
  const top = new T.Mesh(new T.BoxGeometry(2.6, 0.08, 1.2),
    new T.MeshStandardMaterial({ color: 0xb77d56 }));
  top.position.y = -0.04;
  top.receiveShadow = true;
  root.add(top, new T.HemisphereLight(0xfff4df, 0x768da7, 2));
  return { root, sky: '#cce4e9', dispose() {
    top.geometry.dispose();
    top.material.dispose();
  } };
}
"""

PROGRAM = '''import pai

with pai.connect(), pai.listen("desk/bell") as rings:
    for ring in rings:
        if ring.get("pressed"):
            pai.say("Welcome!")
'''


def register(subparsers):
    cmd = subparsers.add_parser("new", help="create a playable environment folder")
    cmd.add_argument("name", help="lowercase words separated by hyphens")
    cmd.add_argument("--author", default="Local author")
    cmd.add_argument("--directory", type=Path, help="parent folder (default: environments/ in a checkout)")
    cmd.add_argument("--json", action="store_true", default=argparse.SUPPRESS)
    cmd.set_defaults(run=run)


def _card(path):
    from PIL import Image, ImageDraw
    image = Image.new("RGB", (960, 540), "#cce4e9")
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 355, 960, 540), fill="#b77d56")
    draw.ellipse((259, 369, 755, 442), fill="#975e42")
    draw.rounded_rectangle((416, 120, 544, 250), 22, fill="#263a52")
    draw.ellipse((429, 85, 531, 140), fill="#ffe598")
    draw.pieslice((298, 180, 662, 518), 180, 360, fill="#e49b2d")
    draw.pieslice((316, 180, 605, 518), 180, 360, fill="#ffce65")
    draw.arc((348, 204, 603, 507), 200, 255, fill="#fff0b3", width=16)
    draw.rounded_rectangle((266, 340, 694, 402), 22, fill="#263a52")
    draw.rounded_rectangle((284, 354, 676, 364), 5, fill="#526880")
    for x in (270, 690):
        side = -1 if x < 480 else 1
        for y in (161, 229):
            draw.line((x, y, x + 54 * side, y + (y - 210)), fill="#263a52", width=13)
    image.save(path, quality=92)


def _write(folder, name, author):
    title = name.replace("-", " ").title()
    task = "Say welcome when someone rings the desk bell."
    info = dict(name=name, title=title, teaser=task, version="1.0.0", author=author)
    place = dict(spots={"away": [4, 2, 270]}, people=[], props=[], desk="round", floor=-0.75,
                 room=dict(size=[5, 3, 4], wall="#cce4e9", floor="#b77d56", accent="#ffce65"),
                 light=dict(luma=110), sound=dict(floor_db=-45, classes={}),
                 air=dict(room_m3=60, co2_ppm=550, temperature=22, humidity=45))
    scene = dict(scene=1, name=name, title=title, place=place, moments=[])
    moment = dict(name="welcome", title="Welcome a guest", problem=task, lasts=5,
                  topics=["desk/bell"], picture="picture.jpg",
                  steps=[dict(at=1, do="event", topic="desk/bell", message={"pressed": True})],
                  goals=[dict({"from": 1}, say="Welcome the guest", topic="voice/said", words=["welcome"])])
    job = dict(id=name, room=name, title=title, starter="starter/", facts={}, practice=[moment])
    for sub in ("examples", "starter", "room"):
        (folder / sub).mkdir()
    for key, value in (("environment", info), ("scene", scene), ("challenge", job), ("starter/facts", {})):
        (folder / f"{key}.json").write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    (folder / "room" / f"{name}.ts").write_text(ROOM, encoding="utf-8")
    for path, line in (("starter/main", "Hello!"), ("examples/weak", "Hello!"), ("examples/good", "Welcome!")):
        (folder / f"{path}.py").write_text(PROGRAM.replace("Welcome!", line), encoding="utf-8")
    _card(folder / "picture.jpg")


def run(args):
    if args.target or not valid_id(args.name) or not args.author.strip():
        raise ValueError("Use a local name like desk-bell and a nonempty author.")
    parent = args.directory or (Path("environments") if Path("environments").is_dir() else Path("."))
    target = parent / args.name
    if os.path.lexists(target):
        raise ValueError(f"{target} already exists. Choose another name.")
    try:
        parent.mkdir(parents=True, exist_ok=True)
        with TemporaryDirectory(dir=parent) as temp:
            folder = Path(temp) / args.name
            folder.mkdir()
            _write(folder, args.name, args.author)
            folder.rename(target)
    except ImportError as exc:
        raise ValueError("Install Pillow to draw the environment card.") from exc
    except OSError as exc:
        raise ValueError(f"Cannot create {target}: {exc}") from exc
    print(json.dumps({"folder": str(target)}) if args.json else
          f"Created {target}. Edit challenge.json and room/{args.name}.ts.\nRun pai env check {target}")
    return 0
