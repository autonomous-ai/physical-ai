// Local layouts are normalized by the SDK before reaching this viewer.
// Positions are bottom centres. Build in metres, fit, then turn and place.
import * as T from 'three';
import type { RoomBuild, RoomContext } from '../rooms/index';
import { surface, box, part, sign, panel, pendant, release, merge } from '../rooms/kit';
import { boards, plaster, counter, shelves, plant } from '../rooms/counter-kit';

import * as common from '../rooms/kit';
import * as office from '../rooms/office-kit';
import * as shop from '../rooms/counter-kit';
import { roomOf } from './rooms';

export const kit = { ...common, ...office, ...shop };

type XYZ = [number, number, number];
type Item = { position: XYZ; size: XYZ; turn: number; color: string } & (
  | { part: 'counter'; top: string }
  | { part: 'shelf'; rows: number }
  | { part: 'sign'; text: string; ink: string }
  | { part: 'pendant'; power: number }
  | { part: 'bell'; topic: string }
  | { part: 'panel'; text: string; ink: string; topic: string }
  | { part: 'desk'; body: string }
  | { part: 'monitor'; text: string; glow: number }
  | { part: 'ceiling-panel'; glow: number }
  | { part: 'mug'; coffee: boolean }
  | { part: 'window'; panes: number; seed: number }
  | { part: 'skyline' | 'row'; seed: number }
  | { part: 'sofa'; seats: number }
  | { part: 'rug'; trim: string }
  | { part: 'footprint'; opacity: number; round: boolean }
  | { part: 'glass'; opacity: number }
  | { part: 'boards'; plank: boolean }
  | { part: 'tiled'; finish: Parameters<typeof office.tiled>[0] }
  | { part: 'model'; file: string }
  | { part: 'table' | 'chair' | 'plant' | 'lamp-spot' | 'keyboard' | 'bed' | 'door' | 'plaster'
      | 'box' | 'sphere' | 'cylinder' }
);
type Layout = {
  base?: string;
  floor: { width: number; depth: number; color: string; y: number };
  walls: { height: number; color: string };
  light: { intensity: number; color: string };
  view: { back: number; up: number };
  parts: Item[];
};
type Reaction = { topic: string; receive(value: Record<string, unknown>): void; tick?(dt: number): void };

function label(root: T.Group, text: string, ink: string, bg: string, w: number, h: number, y: number, z: number) {
  const map = sign([{ text, size: Math.min(h * .66, w / (.71 * Math.max(1, text.length))), color: ink, weight: 700 }],
    { width: w, height: h, background: bg, align: 'center', padding: h * .14 });
  return panel(root, map, w, h, 0, y, z, { glow: .32 });
}

function fit(group: T.Group, size: XYZ) {
  const bounds = new T.Box3().setFromObject(group);
  const extent = bounds.getSize(new T.Vector3());
  if (bounds.isEmpty() || !Number.isFinite(extent.length())) throw new Error('No drawable geometry in ' + group.name);
  const centre = bounds.getCenter(new T.Vector3());
  const offset = new T.Vector3(centre.x, bounds.min.y, centre.z);
  for (const child of group.children) child.position.sub(offset);
  group.scale.set(...size.map((n, i) => extent.getComponent(i) > 1e-6 ? n / extent.getComponent(i) : 1) as XYZ);
}

async function add(root: T.Group, p: Item, ctx: RoomContext, reactions: Reaction[]) {
  const g = new T.Group();
  g.name = p.part;
  root.add(g);
  const paint = surface(p.color);
  const block = (w: number, h: number, d: number, x: number, y: number, z: number, mat: T.Material = paint) =>
    box(g, mat, w, h, d, x, y, z);
  const oval = (x: number, y: number, z: number, w: number, h: number, d: number, mat: T.Material = paint) => {
    const m = part(g, new T.SphereGeometry(.5, 24, 14), mat, x, y, z);
    m.scale.set(w, h, d);
    return m;
  };
  switch (p.part) {
    case 'counter':
      counter(g, { wide: 2.6, deep: 1.2, x: 0, z: 0, floor: -.75, body: paint, top: surface(p.top) });
      break;
    case 'shelf':
      shelves(g, { wide: 1.2, high: 1.6, deep: .32, x: 0, z: 0, floor: 0, rows: p.rows, wood: paint });
      break;
    case 'table':
    case 'chair': {
      const seat = p.part === 'chair' ? .5 : .95;
      box(g, paint, 1, .07, 1, 0, seat, 0, .02);
      for (const x of [-.42, .42]) for (const z of [-.42, .42]) block(.065, seat, .065, x, seat / 2, z);
      if (p.part === 'chair') block(1, .5, .08, 0, .75, -.46);
      break;
    }
    case 'panel':
    case 'sign': {
      const w = Math.max(.25, Math.min(24, p.size[0] / p.size[1]));
      block(w, 1, .05, 0, .5, 0, surface(p.ink));
      const face = label(g, p.text, p.ink, p.color, w * .97, .92, .5, .027);
      if (p.part === 'panel') {
        const material = face.material as T.MeshPhysicalMaterial;
        reactions.push({ topic: p.topic, receive(m) {
          const value = m.text ?? m.state;
          if (typeof value !== 'string') return;
          const text = value.slice(0, 48);
          const map = sign([{ text, size: Math.min(.6, w / (.75 * Math.max(1, text.length))), color: p.ink }],
            { width: w, height: 1, background: p.color, align: 'center', padding: .14 });
          material.map?.dispose();
          material.map = material.emissiveMap = map;
        } });
      }
      break;
    }
    case 'plant': plant(g, 0, 0, 0, 1.2, p.color); break;
    case 'pendant': pendant(g, 0, 0, 0, { shade: p.color, power: p.power }); break;
    case 'lamp-spot': box(g, paint, 1, .05, 1, 0, 0, 0, .024); break;
    case 'bell': {
      const dark = surface('#23364b');
      part(g, new T.CylinderGeometry(.1, .11, .025, 32), dark, 0, .013, 0);
      part(g, new T.SphereGeometry(.09, 32, 16, 0, Math.PI * 2, 0, Math.PI / 2), paint, 0, .025, 0);
      const button = part(g, new T.CylinderGeometry(.018, .012, .025, 24), dark, 0, .123, 0);
      let press = 0;
      reactions.push({ topic: p.topic, receive(m) { if (m.pressed) press = .3; },
        tick(dt) {
          press = Math.max(0, press - dt);
          button.position.y = .1225 - .015 * Math.sin(Math.PI * press / .3);
        } });
      break;
    }
    case 'desk': {
      const body = surface(p.body);
      box(g, paint, 1.6, .05, .8, 0, .73, 0, .012);
      block(.055, .72, .74, -.75, .36, 0, body);
      block(.43, .72, .74, .55, .36, 0, body);
      for (let i = 0; i < 3; i++) {
        block(.39, .206, .02, .55, .13 + i * .225, .38);
        block(.13, .018, .025, .55, .18 + i * .225, .401, body);
      }
      break;
    }
    case 'monitor': {
      const screen = sign([{ text: p.text, color: '#ffffff', size: Math.min(.16, 1.25 / p.text.length) }],
        { width: 1.78, height: 1, background: p.color, align: 'center', padding: .37 });
      office.monitor(g, screen, 0, 0, 0, .6, p.glow);
      break;
    }
    case 'keyboard': {
      const keyboard = office.keyboard(g, 0, 0);
      keyboard.traverse(o => { if (o instanceof T.Mesh) o.material.color.multiply(paint.color); });
      break;
    }
    case 'mug': office.mug(g, 0, 0, p.color, p.coffee); break;
    case 'ceiling-panel': (office.ceilingPanel(g, 0, 0, 0).material as T.MeshBasicMaterial).color.copy(paint.color).multiplyScalar(p.glow); break;
    case 'window':
    case 'skyline': {
      const view = panel(g, office.skyline(p.seed), 1.6, 1.2, 0, .6, 0);
      if (p.part === 'window') {
        for (let i = 0; i <= p.panes; i++) block(.035, 1.23, .06, -.8 + i * 1.6 / p.panes, .6, .04);
        for (const y of [0, .74, 1.2]) block(1.65, .035, .065, 0, y, .04);
      } else (view.material as T.MeshPhysicalMaterial).color.copy(paint.color);
      break;
    }
    case 'door':
      block(.9, 2, .045, 0, 1, 0);
      for (const x of [-.47, .47]) block(.05, 2.05, .08, x, 1.025, 0, surface('#f7e5ce'));
      block(1, .055, .08, 0, 2.05, 0, surface('#f7e5ce'));
      oval(.34, 1, .05, .08, .08, .08, surface('#c99151', .3, .7));
      break;
    case 'sofa':
      box(g, paint, 2, .31, .9, 0, .18, 0, .06);
      for (const x of [-.91, .91]) box(g, paint, .18, .56, .9, x, .34, 0, .065);
      for (let i = 0; i < p.seats; i++) {
        const w = 1.64 / p.seats, x = -.82 + w * (i + .5);
        box(g, paint, w - .012, .16, .72, x, .4, .08, .055);
        box(g, paint, w - .012, .57, .22, x, .61, -.34, .065);
      }
      break;
    case 'bed':
      block(1.6, .28, 2, 0, .14, 0);
      block(1.6, .96, .1, 0, .48, -1);
      box(g, surface('#fff5dd'), 1.58, .22, 2, 0, .39, 0, .06);
      box(g, paint, 1.61, .12, 1.42, 0, .52, .31, .05);
      for (const x of [-.38, .38]) box(g, surface('#fffdf7'), .67, .16, .39, x, .56, -.68, .08);
      break;
    case 'rug':
      block(2, .01, 1.4, 0, 0, 0, surface(p.trim));
      block(1.91, .009, 1.31, 0, .006, 0);
      break;
    case 'row': shop.row(g, 0, 0, -.5, .5, [p.color, '#d7b581', '#9a6951'], [.12, .22, .18], p.seed); break;
    case 'footprint': {
      const shade = common.footprint(g, 1, 1, p.round, p.opacity);
      (shade.material as T.MeshBasicMaterial).color.copy(paint.color);
      break;
    }
    case 'glass':
      paint.transparent = true;
      paint.opacity = p.opacity;
      paint.depthWrite = false;
      block(1, 1, .01, 0, 0, 0);
      break;
    case 'plaster': paint.map = plaster(p.color); paint.color.set('#ffffff'); block(1, 1, .04, 0, 0, 0); break;
    case 'boards': paint.map = boards(p.color, p.plank); paint.color.set('#ffffff'); block(1, .04, 1, 0, 0, 0); break;
    case 'tiled': block(1, .04, 1, 0, 0, 0, office.tiled(p.finish, [1, 1], { color: p.color })); break;
    case 'box': block(1, 1, 1, 0, 0, 0); break;
    case 'sphere': oval(0, 0, 0, 1, 1, 1); break;
    case 'cylinder': part(g, new T.CylinderGeometry(.5, .5, 1, 32), paint, 0, 0, 0); break;
    case 'model': {
      const model = await ctx.loader.loadAsync('/mirror/rooms/' + encodeURIComponent(p.file));
      model.scene.traverse(child => {
        if (child instanceof T.Mesh) for (const material of [child.material].flat()) material.color?.multiply(paint.color);
      });
      g.add(model.scene);
      break;
    }
    default: throw new Error('Unknown room part');
  }
  if (['plant', 'shelf', 'chair', 'table', 'desk', 'sofa'].includes(p.part)) merge(g);
  fit(g, p.size);
  g.rotation.y = T.MathUtils.degToRad(p.turn);
  g.position.set(...p.position);
}

export async function buildLayout(spec: Layout, ctx: RoomContext, extra?: RoomBuild): Promise<RoomBuild> {
  const root = new T.Group();
  const reactions: Reaction[] = [];
  const source = spec.base ? roomOf(spec.base) : undefined;
  const base = source?.folder && source.load ? await (await source.load()).build(ctx) : undefined;
  const { floor, walls, light } = spec;
  if (!base) {
    const { width, depth, y } = floor;
    const wall = new T.MeshStandardMaterial({ map: plaster(walls.color) });
    const ground = new T.MeshStandardMaterial({ map: boards(floor.color, true) });
    box(root, ground, width, .04, depth, 0, y - .02, 0);
    box(root, wall, width, walls.height, .06, 0, y + walls.height / 2, -depth / 2 - .03);
    for (const side of [-1, 1]) {
      const sideWall = part(root, new T.PlaneGeometry(depth, walls.height), wall, side * width / 2, y + walls.height / 2, 0);
      sideWall.rotation.y = -side * Math.PI / 2;
    }
    root.add(new T.HemisphereLight(light.color, 0x9e9fb0, light.intensity));
  }
  try {
    for (const p of spec.parts) await add(root, p, ctx, reactions);
  } catch (error) {
    release(root);
    extra?.dispose();
    base?.dispose();
    throw error;
  }
  if (base) root.add(base.root);
  if (extra) root.add(extra.root);
  return {
    ...base, ...extra, root, sky: extra?.sky ?? base?.sky ?? walls.color, view: extra?.view ?? base?.view ?? spec.view,
    quality(level) { base?.quality?.(level); extra?.quality?.(level); },
    topics: [...new Set([...reactions.map(r => r.topic), ...(base?.topics ?? []), ...(extra?.topics ?? [])])],
    onTopic(topic, message) {
      if (message && typeof message === 'object') {
        for (const r of reactions) if (topic === r.topic) r.receive(message as Record<string, unknown>);
      }
      base?.onTopic?.(topic, message);
      extra?.onTopic?.(topic, message);
    },
    update(t, dt) {
      for (const r of reactions) r.tick?.(dt);
      base?.update?.(t, dt);
      extra?.update?.(t, dt);
    },
    dispose() {
      base?.root.removeFromParent();
      base?.dispose();
      extra?.root.removeFromParent();
      extra?.dispose();
      release(root);
    },
  };
}
