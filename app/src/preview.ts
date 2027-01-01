// Pantallas de ejemplo para diseñar en un navegador, sin la parte Rust: `pnpm dev` y elegir
// una con #inicio, #entrando, #vacia, #abriendo, #reproduciendo, #esperando, #archivo, #ofrecido,
// #recibiendo, #enviando, #distinto, #fallo o #corte. Al crear una sala o entrar, el servidor nunca
// termina de despertar.
// Salen en inglés; con ?es delante de la almohadilla, en español: `/?es#reproduciendo`.

import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';

import type { Action, ChatLine, Language, Member, Room, StartState, Theme, View } from './types';

const language: Language = new URLSearchParams(location.search).has('es') ? 'es' : 'en';

/** Lo que en una sala de verdad escribirían las personas, en cada idioma. */
const SAMPLES: Record<
  Language,
  { server: string; otherServer: string; film: string; talk: ChatLine[] }
> = {
  en: {
    server: 'https://sync.example.com',
    otherServer: 'https://other.example.org',
    film: 'Day for Night (1973).mkv',
    talk: [
      { from: 2, name: 'Luis', text: 'Is everyone here?' },
      { from: 2, name: 'Luis', text: 'I’ve got popcorn' },
      { from: 1, name: 'Ana', text: 'I’m here, start whenever you like' },
      { from: 3, name: 'Marta', text: 'One second, it’s still loading and my connection isn’t great…' },
    ],
  },
  es: {
    server: 'https://sync.ejemplo.com',
    otherServer: 'https://otro.ejemplo.org',
    film: 'La noche americana (1973).mkv',
    talk: [
      { from: 2, name: 'Luis', text: '¿Ya estáis todos?' },
      { from: 2, name: 'Luis', text: 'Tengo palomitas' },
      { from: 1, name: 'Ana', text: 'Yo sí, dale cuando quieras' },
      { from: 3, name: 'Marta', text: 'Un segundo, que se me está cargando y mi conexión va como va…' },
    ],
  },
};
const sample = SAMPLES[language];

const member = (id: number, name: string, changes: Partial<Member> = {}): Member => ({
  id,
  name,
  connected: true,
  ready: false,
  player: 'loaded',
  drift_ms: null,
  check: null,
  slow_source: false,
  ...changes,
});

const url = 'https://www.youtube.com/watch?v=aqz-KE-bpKQ';
const film = { kind: 'file', name: sample.film, size: 4_831_838_208 } as const;

const people = [
  member(1, 'Ana', { drift_ms: 5, ready: true }),
  member(2, 'Luis', { drift_ms: -65 }),
  member(3, 'Marta', { drift_ms: 340 }),
];

function view(room: Partial<Room>, changes: Partial<View> = {}, player: Partial<View['player']> = {}): View {
  return {
    link: 'online',
    ended: null,
    room: {
      code: 'K7M2P-9XQ4T',
      invitation: `${sample.server}/j/K7M2P-9XQ4T`,
      you: 1,
      can_control: true,
      clock: { state: 'paused', position: 754 },
      playback: { playing: false },
      wants_to_play: false,
      media: { id: 1, owner: 2, media: { kind: 'url', url } },
      host: 1,
      control: 'everyone',
      wait: true,
      members: people,
      ...room,
    },
    player: {
      state: { kind: 'ready' },
      title: 'Big Buck Bunny 60fps 4K, Official Blender Foundation Short Film',
      duration: 1635,
      check: null,
      transfer: { kind: 'off' },
      ...player,
    },
    ...changes,
  };
}

const playing: Partial<Room> = {
  clock: { state: 'playing', zero_at: Date.now() - 754_000 },
  playback: { playing: true },
  wants_to_play: true,
};
const idle = { state: { kind: 'idle' }, title: null, duration: null } as const;
const guest = { you: 2, host: 1, control: 'host', can_control: false } as const;
const file = { media: { id: 1, owner: 1, media: film } };
const offered = { media: { id: 1, owner: 1, media: { ...film, source: '{}' } } };

const scenes: Record<string, () => View | null> = {
  inicio: () => null,
  entrando: () => waking(),
  vacia: () => view({ media: null, members: [member(1, 'Ana', { player: 'missing' }), member(2, 'Luis', { player: 'missing', ready: true })], clock: { state: 'paused', position: 0 } }, {}, idle),
  abriendo: () =>
    view(
      {
        clock: { state: 'paused', position: 0 },
        members: [member(1, 'Ana', { player: 'loading' }), member(2, 'Luis', { player: 'loading' })],
      },
      {},
      { state: { kind: 'loading' }, title: null, duration: null },
    ),
  reproduciendo: () => view(playing),
  esperando: () =>
    view({
      ...guest,
      wants_to_play: true,
      members: [member(1, 'Ana'), member(2, 'Luis'), member(3, 'Marta', { player: 'loading' })],
    }),
  archivo: () =>
    view(
      { ...guest, ...file, members: [member(1, 'Ana', { check: { result: 'checking', percent: 43 } }), member(2, 'Luis', { player: 'missing' })] },
      {},
      { ...idle, state: { kind: 'needs_file' } },
    ),
  ofrecido: () =>
    view(
      { ...guest, ...offered, members: [member(1, 'Ana'), member(2, 'Luis', { player: 'missing' })] },
      {},
      { ...idle, state: { kind: 'needs_file' } },
    ),
  recibiendo: () =>
    view({ ...guest, ...offered }, {}, { transfer: { kind: 'receiving', slow: true } }),
  enviando: () =>
    view(
      { ...offered, members: [member(1, 'Ana'), member(2, 'Luis', { slow_source: true })] },
      {},
      { transfer: { kind: 'sending' } },
    ),
  distinto: () =>
    view(
      { ...guest, ...file, members: [member(1, 'Ana'), member(2, 'Luis', { check: { result: 'different' } })] },
      {},
      { check: { result: 'different' } },
    ),
  fallo: () =>
    view(
      { members: [member(1, 'Ana', { player: 'failed' }), member(2, 'Luis', { connected: false })] },
      {},
      { state: { kind: 'failed', detail: '[youtube] aqz-KE-bpKQ: This video is unavailable' }, title: null, duration: null },
    ),
  corte: () => view(playing, { link: 'reconnecting' }),
};

const waking = (): View => ({ ...view({}, { link: 'waking' }, idle), room: null });

export function usePreview() {
  window.addEventListener('hashchange', () => location.reload());
  const scene = scenes[location.hash.slice(1)] ?? scenes.inicio;
  const start: StartState = {
    name: 'Ana',
    server: sample.server,
    theme: 'system',
    language,
    view: scene?.() ?? null,
    invitation: null,
  };
  const you = start.view?.room?.you;
  if (you && location.hash !== '#vacia') {
    setTimeout(() => sample.talk.forEach((line) => void emit('chat', line)), 100);
  }
  const answer = (command: string, payload: unknown) => {
    if (command === 'act') {
      const { action } = payload as { action: Action };
      if (action.type === 'chat') void emit('chat', { from: you, name: 'Ana', text: action.text });
    }
    if (command === 'enter') setTimeout(() => void emit('view', waking()), 3000);
    if (command === 'start_state') return start;
    if (command === 'set_theme') {
      const { theme } = payload as { theme: Theme };
      return matchMedia(`(prefers-color-scheme: ${theme})`).matches ? 'system' : theme;
    }
    if (command === 'set_server') return (payload as { server: string }).server;
    if (command === 'find_update') return null;
    if (command === 'plugin:window|is_maximized') return false;
    if (command === 'read_invitation') return { code: 'K7M2P-9XQ4T', other_server: sample.otherServer };
    if (!command.startsWith('plugin:')) console.info(command, payload);
    return undefined;
  };
  mockWindows('main');
  mockIPC(answer, { shouldMockEvents: true });
}
