// Browser JavaScript. Metres, +Y up, +Z toward the open front.
export function build({ kit }) {
  kit.room({
    floor: { width: 6, depth: 4, y: -0.75, color: '#ae7651' },
    walls: { height: 3, color: '#37505a' },
    light: { color: '#ffeed4', intensity: 1.55 },
  })
  kit.counter({ position: [0, -0.75, 0], size: [2.6, 0.75, 1.2], color: '#164644', top: '#ac6f48' })
  kit.lampSpot({ position: [-0.42, 0, -0.1] })
  // A 150 g tumbler inside the lamp's reach. The body pivots at its centre.
  kit.cylinder({ id: 'cup', position: [-0.56, 0, -0.16],
    size: [0.082, 0.115, 0.082], mass: 0.15, color: '#c65a30' })
  kit.bell({ position: [0.08, 0, 0.1], topic: 'radio/ask' })
  kit.box({ id: 'ledger', position: [0.45, 0, -0.08], size: [0.24, 0.025, 0.31], color: '#784438' })
  kit.box({ position: [0.45, 0.025, -0.08], size: [0.22, 0.003, 0.29],
    color: '#ffebbe', collision: 'none' })
  // Ruled guest book with a ribbon and brass pen.
  const detail = (position, size, color) => kit.box({ position, size, color, collision: 'none' })
  for (let line = 0; line < 9; line++) {
    detail([0.45, 0.028, -0.18 + line * 0.025], [0.17, 0.002, 0.003], '#a28671')
  }
  detail([0.39, 0.03, -0.085], [0.009, 0.002, 0.3], '#963723')
  detail([0.535, 0.03, -0.11], [0.012, 0.012, 0.15], '#b67b33')
  kit.sign({ id: 'welcome', position: [-0.86, 0, 0.22], size: [0.33, 0.105, 0.04], text: 'On air' })

  // Light the entrance and leave the middle clear for Maya.
  kit.sign({ position: [-0.90, 0.47, -1.96], text: 'RADIO NIGHT', color: '#173338', ink: '#ffda93' })
  kit.window({ position: [0.99, 0.03, -1.94], panes: 4 })
  kit.pendant({ position: [-1.17, 1.20, -0.65], power: 3.6, color: '#b06e38' })
  kit.plant({ position: [0.67, -0.75, -1.51], color: '#bf7742' })
  detail([0, -0.75, -1.96], [6, 0.78, 0.05], '#173338')
  detail([0, 0.03, -1.95], [6, 0.022, 0.055], '#cb9453')
  for (let i = 0; i < 12; i++) {
    detail([-2.95 + 0.085 * i, 0.05, -1.96], [0.047, 2.2, 0.06], '#805239')
  }
  return kit.finish({ view: { back: 2.23, up: 0.18, overview: { x: -0.42, z: -0.22, azimuth: -0.17 } } })
}
