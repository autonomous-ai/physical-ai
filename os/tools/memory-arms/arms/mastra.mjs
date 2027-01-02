// Arm 5: Mastra's observational memory (@mastra/memory 1.45.0) with its own defaults: one long conversation, notes made of it
// at 30,000 tokens, the notes folded at 40,000. It searches nothing: what it hands over is all its notes and the talk since.
//
//   npm install --ignore-scripts --save-exact @mastra/memory@1.45.0 @mastra/core@1.91.0 @mastra/libsql@1.35.1 \
//     @ai-sdk/openai-compatible@3.0.112        in a folder, MASTRA_AT
//   node mastra.mjs FOLDER                     BENCH_MODEL_URL the broker
//
// It runs itself again under `sandbox-exec` with SANDBOX, a profile that lets it reach this machine alone, and won't start if
// the outside answers; its reports to its maker are off. A forget deletes the lines themselves;
// notes already made of them stay, since it has no way to take a note back.
import { spawnSync } from 'node:child_process'
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { createRequire } from 'node:module'
import { lookup } from 'node:dns/promises'
import { connect } from 'node:net'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { pathToFileURL } from 'node:url'

if (process.env.ARM_IS_SHUT !== '1') {
  // What it writes itself takes the machine's own clock, so the record's zone is given before node starts.
  const env = { ...process.env, TZ: process.env.BENCH_ZONE ?? 'Asia/Ho_Chi_Minh', ARM_IS_SHUT: '1', MASTRA_TELEMETRY_DISABLED: '1' }
  const run = spawnSync('sandbox-exec', ['-f', process.env.SANDBOX, process.execPath, ...process.argv.slice(1)], { stdio: 'inherit', env })
  process.exit(run.status ?? 1)
}
const open = await new Promise((done) => {
  const out = connect({ host: '1.1.1.1', port: 443, timeout: 4000 })
  out.on('connect', () => done(true)).on('error', () => done(false)).on('timeout', () => done(false))
})
if (open) throw new Error('mastra: the sandbox lets it reach the outside')
// A name asked for goes out too, even where no connection does.
if (await lookup('example.com').then(() => true, () => false)) throw new Error('mastra: the sandbox lets it look up names outside')

const from = createRequire(join(resolve(process.env.MASTRA_AT), 'package.json'))
const take = (name) => import(pathToFileURL(from.resolve(name)).href)
const { LibSQLStore } = await take('@mastra/libsql')
const { Memory } = await take('@mastra/memory')
const { MessageList } = await take('@mastra/core/agent')
const { createOpenAICompatible } = await take('@ai-sdk/openai-compatible')

const folder = resolve(process.argv[2])
const ids = { threadId: 'lamp', resourceId: 'room' }
const relay = createOpenAICompatible({ name: 'bench', baseURL: process.env.BENCH_MODEL_URL, apiKey: 'none' })
const storage = new LibSQLStore({ id: 'bench', url: `file:${join(folder, 'memory.db')}` })
const memory = new Memory({ storage, options: { lastMessages: false, observationalMemory: { model: relay(process.env.BENCH_MODEL ?? 'stand-in') } } })
await storage.init()
const om = await memory.omEngine
if (!om) throw new Error('mastra: no observational memory')
await memory.createThread(ids)

const zone = process.env.BENCH_ZONE ?? 'Asia/Ho_Chi_Minh'
const when = (at) => new Date(at).toLocaleString('sv-SE', { timeZone: zone }).slice(0, 16)
const said = (line) => `${line.who}: ${line.text}`
// It knows two roles: who is served, and who serves. What the lamp says and what it does (`log`) are the second one's.
const OWN = new Set(['lamp', 'log'])
let talks = 0
const did = { activated: 0, observed: 0, buffered: 0, reflected: 0 }

async function load(lines) {
  talks += 1
  const messages = lines.map((line) => ({
    id: line.id, threadId: ids.threadId, resourceId: ids.resourceId, createdAt: new Date(line.at_ms),
    role: OWN.has(line.who) ? 'assistant' : 'user', content: { format: 2, parts: [{ type: 'text', text: said(line) }] },
  }))
  await memory.saveMessages({ messages })
  // Its own lifecycle, `beginTurn`, decides everything from here: what it notes down ahead (every 6,000 tokens by its defaults), when those
  // notes go in, what stays word for word, when the notes themselves are gone through. An agent answers between two turns; here the next talk waits instead.
  const turn = om.beginTurn({ ...ids, messageList: new MessageList(ids) })
  await turn.start(memory)
  const { activated, observed, buffered, reflected } = await turn.step(0).prepare()
  await turn.end()
  await om.settled(ids)
  for (const [what, so] of Object.entries({ activated, observed, buffered, reflected })) if (so) did[what] += 1
}

async function ask(now) {
  const record = await om.getOrCreateRecord(ids.threadId, ids.resourceId)
  const notes = await om.buildContextSystemMessage({ ...ids, record, currentDate: new Date(now) })
  const since = await om.loadUnobservedMessages(ids)
  const text = (message) => message.content.parts.map((part) => part.text ?? '').join('')
  return [...(notes ? [notes] : []), ...since.map((message) => `[${when(message.createdAt)}] ${text(message)}`)].join('\n')
}

async function told(words) {
  const record = await om.getRecord(ids.threadId, ids.resourceId)
  return [record?.activeObservations ?? '', ...(await om.loadUnobservedMessages(ids)).map((message) => JSON.stringify(message.content))]
    .filter((text) => words && text.toLowerCase().includes(words.toLowerCase())).length
}

function look(words) {
  const files = readdirSync(folder, { recursive: true }).map((name) => join(folder, name)).filter((file) => statSync(file).isFile())
  return words ? files.filter((file) => readFileSync(file).toString('utf8').toLowerCase().includes(words.toLowerCase())).length : 0
}

for await (const row of createInterface({ input: process.stdin })) {
  const asked = JSON.parse(row)
  let answer = { ok: true }
  if (asked.op === 'load') await load(asked.lines)
  else if (asked.op === 'ask') answer = { found: await ask(asked.at_ms), ids: [] }
  else if (asked.op === 'forget') { if (asked.ids.length) await memory.deleteMessages(asked.ids) }
  else if (asked.op === 'look') answer = { places: await told(asked.words), files: look(asked.words), talks, did }
  else if (asked.op === 'about') answer = { name: 'mastra', version: '@mastra/memory 1.45.0', settings: 'observational memory, its defaults, through its own beginTurn after each talk; one thread' }
  else if (asked.op !== 'settle') answer = { cannot: `no op ${asked.op}` }
  process.stdout.write(JSON.stringify(answer) + '\n')
}
process.stderr.write(`mastra: ${JSON.stringify({ talks, ...did })}\n`)
