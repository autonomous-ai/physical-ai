import { connectClub } from './club';
import { SoundButton } from './devices/Sound';
import { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Room, type RoomReady } from './Room';
import { roomOf, type Room as Environment } from './rooms';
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

function waitForGuests(lamp: RoomReady['lamp'] | null) {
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

export function mount(id: string) {
  const environment = roomOf(id);
  document.title = environment ? environment.label + ' · Mirror' : 'Mirror';
  const root = document.body.appendChild(document.createElement('main'));
  createRoot(root).render(environment ? <Viewer environment={environment} /> :
    <p className="viewer-error" role="alert">This build of Mirror does not include that environment.</p>);
}
