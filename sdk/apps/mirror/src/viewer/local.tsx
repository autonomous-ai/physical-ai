import { connectClub } from './club';
import { SoundButton } from './devices/Sound';
import { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Room, type RoomReady } from './Room';
import * as THREE from 'three';
import { buildLayout, kit } from './roomKit';
import { registerEnvironment, roomOf, type Room as Environment } from './rooms';
import { RoomLive } from './panes/Pane';
import { See } from './panes/See';
import { Hear } from './panes/Hear';
import { Say } from './panes/Say';
import { Body } from './panes/Body';
import { Touch } from './panes/Touch';
import { Feel } from './panes/Feel';
import { Topics } from './panes/Topics';
import { PublishCall } from './panes/PublishCall';
import { ActionBubbles } from './ActionBubbles';
import { RecordButton } from './RecordButton';
import { useClips } from './useclips';
import './viewer.css';
import './panes/panes.css';

let localLamp: RoomReady['lamp'] | null = null;

function waitForGuests(lamp: RoomReady['lamp'] | null) {
  localLamp = lamp;
  if (lamp) lamp.office.waitForGuests = true;
}

function Viewer({ environment }: { environment: Environment }) {
  const [ready, setReady] = useState<RoomReady | null>(null);
  const [wide, setWide] = useState(() => innerWidth >= 900);
  const [open, setOpen] = useState(wide);
  const insets = { left: open && wide ? 320 : 0, top: 64 };
  const clips = useClips(ready && { ...ready, room: environment.label });
  useEffect(() => {
    const resize = () => setWide(innerWidth >= 900);
    const close = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !document.querySelector('dialog[open]')) setOpen(false);
    };
    window.addEventListener('resize', resize);
    window.addEventListener('keydown', close);
    return () => {
      window.removeEventListener('resize', resize);
      window.removeEventListener('keydown', close);
    };
  }, []);
  return <>
    <div onPointerDown={() => { if (!wide) setOpen(false); }}>
      <Room room={environment.id} connectRoom={environment.id === 'dj-club' ? connectClub : undefined} link="/" insets={insets} onLamp={waitForGuests} onReady={setReady} />
      <ActionBubbles ready={ready} caption={false} insets={insets} />
    </div>
    <RoomLive.Provider value={ready}>
      <header className="viewer-bar">
      <button className="toggle" aria-controls="panes" aria-expanded={open} onClick={() => setOpen(!open)}>Panes</button>
      <h1>{environment.label}</h1>
      <SoundButton prompt={environment.id === 'dj-club'} />
      <RecordButton clips={clips} />
      </header>
      <aside id="panes" className="viewer-panes pg-panes" hidden={!open}>
        <See lampOnly /><Hear /><Say /><Body /><Touch /><Feel /><Topics /><PublishCall />
      </aside>
    </RoomLive.Provider>
  </>;
}

function watchRoom(local: HTMLMetaElement) {
  const warning = document.createElement('div');
  warning.setAttribute('role', 'alert');
  warning.style.cssText = 'position:fixed;bottom:16px;left:16px;right:16px;z-index:1000;background:#392021;color:white;padding:16px;border-radius:10px';
  async function check() {
    try {
      const response = await fetch('/preview.json', { cache: 'no-store' });
      const state = await response.json();
      if (state.name !== local.content) return;
      if (state.error) {
        warning.textContent = state.error + ' Save to retry.';
        document.body.appendChild(warning);
      } else {
        if (state.changes?.length) {
          warning.textContent = state.changes.join(' · ');
          warning.style.maxHeight = '18vh';
          warning.style.overflow = 'auto';
          if (!warning.isConnected) document.body.appendChild(warning);
        } else warning.remove();
        if (state.room !== local.dataset.revision) {
          if (!localLamp || document.querySelector('.viewer-error, .pg-room-state.is-failed')) {
            location.reload();
            return;
          }
          local.dataset.revision = state.room;
          localLamp.office.select(local.content, true);
        }
      }
    } catch {
      // A temporary disconnect should not discard the last working view.
    }
    window.setTimeout(check, 250);
  }
  void check();
}

export function mount(id: string) {
  const local = document.querySelector<HTMLMetaElement>('meta[name="pai-local-room"]');
  if (local?.content === id) {
    watchRoom(local);
    registerEnvironment({
      id, label: local.dataset.title || id, folder: true, order: 0,
      picture: '/mirror/rooms/' + id + '.jpg',
      load: async () => ({
        async build(ctx) {
          try {
            const path = '/local-room-' + local.content + '.js?v=' + encodeURIComponent(local.dataset.revision!);
            const room = await import(/* @vite-ignore */ path);
            if (room.paiLayout && !room.paiHasCode) return await buildLayout(room.paiLayout, ctx);
            if (typeof room.build !== 'function') throw new Error('Expected export function build(ctx)');
            const view = await room.build({ ...ctx, THREE, kit });
            if (!view?.root?.isObject3D || typeof view.dispose !== 'function') {
              throw new Error('Return a Three.js root and a dispose function');
            }
            return room.paiLayout ? await buildLayout(room.paiLayout, ctx, view) : view;
          } catch (error) {
            const alert = document.createElement('p');
            alert.className = 'viewer-error';
            alert.setAttribute('role', 'alert');
            alert.textContent = `Check room.json or room/${id}.ts and save to retry. ${error}`;
            document.body.replaceChildren(alert);
            throw error;
          }
        },
      }),
    });
  }
  const environment = roomOf(id);
  document.title = environment ? environment.label + ' · Mirror' : 'Mirror';
  const root = document.body.appendChild(document.createElement('main'));
  createRoot(root).render(environment ? <Viewer environment={environment} /> :
    <p className="viewer-error" role="alert">This build of Mirror does not include that environment.</p>);
}
