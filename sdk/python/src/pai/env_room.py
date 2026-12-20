"""The local room kit. Send only checked layout data to the installed viewer."""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import re
import struct

from . import sim_files

# Default dimensions, colour, extra settings and the author-facing catalogue.
PARTS = {
    "counter": ([2.6, .75, 1.2], "#275d59", {"top": "#b77d56"}, "Panelled service counter with a thick wooden worktop."),
    "shelf": ([1.2, 1.6, .32], "#9c643c", {"rows": 4}, "Open bookcase with evenly spaced boards, 2 to 12 rows."),
    "table": ([1.4, .75, .85], "#ab744e", {}, "Four slender legs and a rounded tabletop."),
    "chair": ([.48, .88, .48], "#427873", {}, "Dining chair with an upright back, facing +Z."),
    "sign": ([1.15, .3, .04], "#17483f", {"text": "Welcome", "ink": "#fff1c6"}, "Framed lettering facing +Z, up to 48 characters."),
    "plant": ([.68, 1.2, .68], "#bd5f3b", {}, "Leafy stems in a coloured clay pot."),
    "pendant": ([.32, .7, .32], "#214c53", {"power": 1.5}, "Hanging shade and warm bulb. Power ranges from 0 to 5."),
    "lamp-spot": ([.38, .006, .34], "#365258", {}, "Thin mat under the existing robot at its fixed mount [-0.42,0,-0.1]."),
    "bell": ([.2, .135, .2], "#ffb52e", {"topic": "desk/bell"}, "Brass service bell. The button dips on {pressed:true}."),
    "desk": ([1.6, .75, .8], "#9c6946", {"body": "#35414a"}, "Writing surface with a three-drawer pedestal."),
    "monitor": ([.62, .46, .23], "#193349", {"text": "Ready", "glow": 1.6}, "Widescreen display on a silver foot."),
    "keyboard": ([.46, .025, .12], "#ffffff", {}, "Low keyboard and mouse."),
    "mug": ([.11, .095, .086], "#e8cb89", {"coffee": True}, "Glazed cup with handle, optionally filled."),
    "ceiling-panel": ([.64, .025, 1.24], "#fff8ee", {"glow": 3.2}, "Recessed luminous ceiling rectangle."),
    "window": ([1.65, 1.4, .09], "#f9f2db", {"panes": 3, "seed": 1}, "Framed city view with mullions."),
    "skyline": ([3, 1.5, .01], "#ffffff", {"seed": 1}, "Distant towers in a hazy sky."),
    "door": ([.95, 2.1, .1], "#38595e", {}, "Framed door with a brass knob."),
    "sofa": ([2, .88, .9], "#698792", {"seats": 3}, "Upholstered sofa with cushions and arms."),
    "bed": ([1.55, .94, 2.05], "#5a8498", {}, "Made bed with pillows and a folded duvet."),
    "rug": ([2, .016, 1.4], "#985548", {"trim": "#ffdfac"}, "Woven rectangle with a contrasting inset."),
    "row": ([1, .22, .2], "#476567", {"seed": 1}, "Uneven row of small packages for a shelf."),
    "panel": ([.72, .19, .025], "#173542", {"ink": "#ffeba4", "text": "Open", "topic": "display/status"},
              "Live sign showing message.text or message.state on its topic."),
    "footprint": ([.38, .002, .38], "#181421", {"opacity": .4, "round": True}, "Soft contact shadow under a prop."),
    "glass": ([.8, .5, .012], "#d4eeee", {"opacity": .28}, "Transparent pane for screens or cabinets."),
    "boards": ([1, .04, .6], "#ab7545", {"plank": True}, "Section of wooden planks or vinyl tile."),
    "plaster": ([1, 1, .06], "#f8e9d4", {}, "Textured section of wall."),
    "tiled": ([1, .04, 1], "#ffffff", {"finish": "oak"}, "Tiled surface with grain and relief."),
    "box": ([.3, .3, .3], "#dcac71", {}, "Solid rectangular block for custom furniture or props."),
    "sphere": ([.2, .2, .2], "#d8764a", {}, "Smooth ball or ellipsoid, sized by diameter."),
    "cylinder": ([.2, .25, .2], "#48788a", {}, "Vertical drum, tin or column."),
    "model": ([1, 1, 1], "#ffffff", {"file": None}, "Local self-contained .glb, fitted to size. White preserves its colours."),
}

# The same frame and full extents drive the drawing and the static geometry.
# Never infer the origin from the current robot, camera or a furniture item.
FRAME = {"units": "m", "origin": "room-centre-at-y-zero", "axes": ["right", "up", "toward-front"],
         "handedness": "right", "anchor": "bottom-centre", "turn": "degrees-about-positive-y"}
COLLISIONS = {"sphere": "sphere", "cylinder": "cylinder", "model": "mesh",
              "bell": "cylinder", "plant": "cylinder", "pendant": "cylinder",
              "skyline": "none", "footprint": "none", "lamp-spot": "none", "rug": "none"}
SHAPES = ("box", "cylinder", "sphere", "mesh", "none")
SHELL_SOLIDS = {"floor": {"shape": "box", "thickness": .04},
                "walls": {"shape": "box", "thickness": .06, "sides": ["back", "left", "right"]}}

TEMPLATE = {
    "frame": FRAME,
    "floor": {"collision": SHELL_SOLIDS["floor"], "y": -.75, "color": "#ae7651", "width": 6, "depth": 4},
    "walls": {"collision": SHELL_SOLIDS["walls"], "height": 3, "color": "#ffeaca"},
    "light": {"color": "#fff4df", "intensity": 2},
    "view": {"back": 1.9, "up": .24},
    "parts": [
        {"part": "counter", "position": [0, -.75, 0], "top": "#b77d56"},
        {"part": "lamp-spot", "position": [-.42, 0, -.1]},
        {"part": "bell", "position": [.08, 0, .1], "topic": "desk/bell"},
        {"part": "sign", "position": [-1.99, .84, -1.95], "text": "Welcome"},
        {"part": "plant", "position": [-1.55, -.75, -1.35]},
    ],
}


for _item in TEMPLATE["parts"]:
    _name = _item["part"]
    _item.update(size=PARTS[_name][0], collision=COLLISIONS.get(_name, "box"))


# Each numeric descriptor is [minimum, maximum, default]. Both the CLI and
# the cleaner consume this data. Position and size use XYZ triples.
LIMITS = {"lamp-spot": 1, "pendant": 8, "model": 16, "sign": 32, "panel": 24, "window": 12,
          "skyline": 12, "monitor": 16}
RANGES = {"rows": (2, 12), "power": (0, 5), "panes": (1, 8), "seed": (0, 9999),
          "seats": (1, 6), "glow": (0, 6), "opacity": (0, 1)}
FINISHES = ("oak", "carpet", "plaster", "tiles", "planks", "fabric")
SHELL = {
    "floor": {"width": [2, 30, 6], "depth": [2, 30, 4], "y": [-3, 0, -.75]},
    "walls": {"height": [2, 12, 3]}, "light": {"intensity": [.1, 8, 2]},
    "view": {"back": [.6, 5, 1.9], "up": [-1, 3, .24]},
}
MOUNT = [-.42, 0, -.1]


def palette():
    parts = {}
    for name, (size, color, extra, description) in PARTS.items():
        numbers = {k: [*RANGES[k], v] for k, v in extra.items() if k in RANGES}
        numbers["turn"] = [-360, 360, 0]
        numbers["size"] = [[.001, 30, v] for v in size]
        numbers["position"] = ([[v, v, v] for v in MOUNT] if name == "lamp-spot"
                               else [[-30, 30, 0] for _ in range(3)])
        settings = {key: v for key, v in extra.items() if key not in numbers}
        parts[name] = dict(collision=COLLISIONS.get(name, "box"), description=description, numbers=numbers, color=color, settings=settings,
                           limit=LIMITS.get(name, 160))
    return dict(frame=FRAME, collisions=SHAPES, shell_collision=SHELL_SOLIDS,
                parts=parts, shell=SHELL, finishes=FINISHES, max_parts=160, example=TEMPLATE)


def guide():
    data = palette()
    lines = ["Numbers use [minimum,maximum,default]. Position defaults to [0,0,0] within ±30 m",
             "except the fixed lamp spot. Size limits are 0.001 to 30 m per axis.",
             "Turn uses [-360,360,0]. Finishes include " + ", ".join(FINISHES) + "."]
    for group, fields in data["shell"].items():
        lines.append("- **" + group + "** " + ", ".join(f"{k}={v}" for k, v in fields.items()))
    for name, meta in data["parts"].items():
        opts = dict(collision=meta["collision"], size=[a[2] for a in meta["numbers"]["size"]], color=meta["color"], **meta["settings"])
        opts.update({k: v for k, v in meta["numbers"].items() if k not in ("size", "turn", "position")})
        if name == "model":
            opts["file"] = "prop.glb"
        settings = ", ".join(f"{k}={json.dumps(v, separators=(',', ':'))}" for k, v in opts.items())
        limit = f" Limit {meta['limit']}." if meta["limit"] < 160 else ""
        kind = "visual only" if meta["collision"] == "none" else "solid " + meta["collision"]
        lines.append(f"- **{name}** ({kind}) — {meta['description']} `{settings}`{limit}")
    return "\n".join(lines)


def register(commands):
    cmd = commands.add_parser("parts", help="show the room kit, settings and numeric bounds")
    cmd.add_argument("--json", action="store_true", default=argparse.SUPPRESS)
    cmd.add_argument("--world", type=Path, metavar="FOLDER", help="print static room shapes in metres as JSON")
    cmd.set_defaults(run=_show)


def _show(args):
    if args.world is not None:
        notes = []
        spec = layout(args.world.resolve(), notes)
        print(json.dumps(dict(world(spec), changes=notes)))
    else:
        print(json.dumps(palette()) if args.json else guide())
    return 0


def world(spec):
    """Project a clean room onto static geometry without invoking a renderer or loading code."""
    solids = []

    def add(label, shape, position, size, turn=0, **extra):
        solids.append(dict(part=label, shape=shape, position=position, size=size, turn=turn, **extra))

    if "base" not in spec:
        floor, walls = spec["floor"], spec["walls"]
        w, d, y, h = floor["width"], floor["depth"], floor["y"], walls["height"]
        slab, wall = floor["collision"]["thickness"], walls["collision"]["thickness"]
        add("floor", "box", [0, round(y - slab, 4), 0], [w, slab, d])
        add("back", "box", [0, y, -(d + wall) / 2], [w, h, wall])
        for side, direction in (("left", -1), ("right", 1)):
            add(side, "box", [direction * (w + wall) / 2, y, 0], [wall, h, d])
    for index, item in enumerate(spec["parts"]):
        shape = item["collision"]
        if shape != "none":
            mesh = {"file": "room/" + item["file"]} if shape == "mesh" else {}
            add(item["part"], shape, item["position"], item["size"], item["turn"], index=index, **mesh)
    return dict(frame=spec["frame"], solids=solids, visual_base=spec.get("base"))


def _require(condition, path, expected):
    if not condition:
        raise ValueError(f"room.json {path}: expected {expected}")


def _model(folder, file, path):
    _require(isinstance(file, str) and re.fullmatch(r"[a-zA-Z0-9_-][a-zA-Z0-9_.-]*\.glb", file),
             path, "a .glb filename under room/")
    model = folder / "room" / file
    _require(model.is_file() and not model.is_symlink() and not model.parent.is_symlink(), path, f"room/{file}")
    with model.open("rb") as stream:
        header = stream.read(20)
        _require(len(header) == 20, path, "a GLB header")
        magic, version, total, length, kind = struct.unpack("<4sIII4s", header)
        _require(magic == b"glTF" and version == 2 and total == model.stat().st_size
                 and kind == b"JSON" and 0 < length <= min(total - 20, 8 << 20), path, "a GLB 2.0 model")
        try:
            doc = json.loads(stream.read(length))
            _require(doc["asset"]["version"] == "2.0" and doc.get("scenes") and doc.get("meshes")
                     and all("uri" not in item for k in ("images", "buffers") for item in doc.get(k, [])),
                     path, "a self-contained GLB with a scene and meshes")
        except (KeyError, TypeError, json.JSONDecodeError, UnicodeError, RecursionError) as exc:
            raise ValueError(f"room.json {path}: invalid GLB document") from exc


def clean(spec, folder=None):
    """Build a bounded layout and report corrections without rewriting an author's file."""
    catalog = palette()
    changes = []

    def fix(path, before, after):
        if isinstance(before, bool) or before != after:
            changes.append(f"{path} set to {after}")
        return after

    def number(value, bounds, path, whole=False):
        low, high, default = bounds
        try:
            n = float(value) if not isinstance(value, bool) else default
            n = min(max(n, low), high) if math.isfinite(n) else default
        except (TypeError, ValueError, OverflowError):
            n = default
        return fix(path, value, int(round(n)) if whole else round(n, 3))

    def setting(value, default, path, key):
        if key == "topic":
            valid = sim_files.topic(value) and not value.startswith("sim/")
        elif key == "text":
            if isinstance(value, str) and value.strip():
                return fix(path, value, value.strip()[:48])
            valid = False
        elif key == "finish":
            valid = value in FINISHES
        elif isinstance(default, bool):
            valid = type(value) is bool
        else:
            valid = isinstance(value, str) and re.fullmatch("#[0-9a-fA-F]{6}", value)
        return value if valid else fix(path, value, default)

    def dropped(obj, allowed, path):
        for field in obj.keys() - allowed:
            changes.append(f"{path}{field} ignored")

    if not isinstance(spec, dict):
        changes.append("Used the sample layout")
        spec = TEMPLATE
    data = {"frame": FRAME}
    if "frame" in spec and spec["frame"] != FRAME:
        changes.append("frame reset to right-handed metres")
    dropped(spec, {*SHELL, "frame", "base", "parts"}, "")
    if "base" in spec:
        from .testing import mirror_pages
        pages = mirror_pages()
        index = pages / "room-sources.json" if pages else None
        base = spec["base"]
        if (sim_files.valid_id(base) and folder and base != folder.name and index and index.is_file()
                and f"{base}/room/{base}.ts" in json.loads(index.read_text(encoding="utf-8"))):
            data["base"] = spec["base"]
        else:
            changes.append("Unknown base ignored")
    for group, fields in SHELL.items():
        given = spec.get(group, {})
        if not isinstance(given, dict):
            changes.append(f"{group} reset")
            given = {}
        defaults = TEMPLATE[group]
        dropped(given, set(defaults), group + ".")
        data[group] = {k: number(given.get(k, bounds[2]), bounds, group + "." + k)
                       for k, bounds in fields.items()}
        if group in SHELL_SOLIDS:
            data[group]["collision"] = SHELL_SOLIDS[group]
            if given.get("collision", SHELL_SOLIDS[group]) != SHELL_SOLIDS[group]:
                changes.append(f"{group}.collision reset to solid box")
        if "color" in defaults:
            color = defaults["color"]
            data[group]["color"] = setting(given.get("color", color), color, group + ".color", "color")
    parts = data["parts"] = []
    counts = {}
    items = spec.get("parts")
    if not isinstance(items, list):
        changes.append("Missing parts list, used the sample")
        items = TEMPLATE["parts"]
    for i, obj in enumerate(items):
        path = f"parts[{i}]"
        if len(parts) >= catalog["max_parts"]:
            changes.append(f"Kept the first {len(parts)} parts")
            break
        name = obj.get("part") if isinstance(obj, dict) else None
        if not isinstance(name, str) or name not in catalog["parts"]:
            changes.append(f"{path} dropped unknown part {str(name)[:40]}")
            continue
        meta = catalog["parts"][name]
        if counts.get(name, 0) >= meta["limit"]:
            changes.append(f"{path} skipped, limit {meta['limit']} for {name}")
            continue
        item = {"part": name}
        settings = dict(color=meta["color"], **meta["settings"])
        dropped(obj, {"part", "collision", *meta["numbers"], *settings}, path + ".")
        for k, bounds in meta["numbers"].items():
            label = path + "." + k
            if k in ("position", "size"):
                vector = obj.get(k, [b[2] for b in bounds])
                if not isinstance(vector, list) or len(vector) != 3:
                    vector = fix(label, vector, [b[2] for b in bounds])
                item[k] = [number(v, b, f"{label}[{j}]") for j, (v, b) in enumerate(zip(vector, bounds))]
            else:
                item[k] = number(obj.get(k, bounds[2]), bounds, label, k in ("rows", "seats", "seed", "panes"))
        for k, default in settings.items():
            if k != "file":
                item[k] = setting(obj.get(k, default), default, path + "." + k, k)
        if name == "model":
            try:
                _model(folder, obj.get("file"), path + ".file")
            except (ValueError, OSError) as exc:
                changes.append(f"{path} dropped model, {exc}")
                continue
            item["file"] = obj["file"]
        shape = obj.get("collision", meta["collision"])
        if shape not in SHAPES or (shape == "mesh" and name != "model"):
            shape = fix(path + ".collision", shape, meta["collision"])
        w, h, d = item["size"]
        # Non-uniformly scaled balls and drums need a box to keep their full extents.
        if (shape == "sphere" and not w == h == d) or (shape == "cylinder" and w != d):
            shape = "box"
            if "collision" in obj:
                changes.append(f"{path}.collision set to box for unequal diameters")
        item["collision"] = shape
        counts[name] = counts.get(name, 0) + 1
        parts.append(item)
    if not parts and "base" not in data:
        changes.append("Used a counter for the empty room")
        parts.append(dict(part="counter", collision="box", position=[0, -.75, 0], size=[2.6, .75, 1.2],
                          turn=0, color="#275d59", top="#b77d56"))
    return data, changes


def layout(folder: Path, notes=None):
    path = folder / "room.json"
    _require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 256 * 1024,
             "file", "a regular file up to 256 KiB")
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (ValueError, RecursionError) as exc:
        raise ValueError(f"room.json: {exc}") from exc
    data, changes = clean(value, folder)
    if notes is not None:
        notes.extend(changes)
    return data


def validate(folder, notes=None):
    spec = folder / "room.json"
    code = folder / "room" / f"{folder.name}.ts"
    if spec.exists():
        layout(folder, notes)
        if not code.exists():
            return
    if not code.is_file():
        raise ValueError(f"Expected room.json or room/{code.name}")
    source = code.read_text(encoding="utf-8")
    if not re.search(r"(?m)^\s*export\s+(?:async\s+)?(?:function|const)\s+build\b", source):
        raise ValueError(f"{code.name} must export build(ctx)")
    for asset in re.findall(r"/mirror/rooms/([\w.-]+\.(?:glb|hdr|webp|jpg|png|bin|gltf))", source):
        if not (code.parent / asset).is_file():
            raise ValueError(f"Missing room/{asset}")
