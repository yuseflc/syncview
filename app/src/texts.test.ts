import { beforeEach, describe, expect, it } from 'vitest';

import { speak } from './language.svelte';
import {
  describeEnd,
  describeFailure,
  describeMember,
  formatDrift,
  formatSize,
  formatTime,
  slowFor,
  waitingFor,
} from './texts';
import type { Member, Room } from './types';

const member = (changes: Partial<Member> = {}): Member => ({
  id: 1,
  name: 'Ana',
  connected: true,
  ready: false,
  player: 'loaded',
  drift_ms: null,
  check: null,
  slow_source: false,
  ...changes,
});

const room = (members: Member[], changes: Partial<Room> = {}): Room => ({
  code: 'K7M2P-9XQ4T',
  invitation: '',
  you: 1,
  can_control: true,
  clock: { state: 'paused', position: 0 },
  playback: { playing: false },
  wants_to_play: true,
  media: null,
  host: 1,
  control: 'everyone',
  wait: true,
  members,
  ...changes,
});

beforeEach(() => speak('en'));

describe('formatos', () => {
  it('muestra las horas solo cuando hacen falta', () => {
    expect(formatTime(0)).toBe('0:00');
    expect(formatTime(65.9)).toBe('1:05');
    expect(formatTime(3725)).toBe('1:02:05');
    expect(formatTime(-3)).toBe('0:00');
  });

  it('elige la unidad del tamaño', () => {
    expect(formatSize(900)).toBe('900 bytes');
    expect(formatSize(1.4 * 1024 ** 3)).toBe('1.4 GB');
    speak('es');
    expect(formatSize(1.4 * 1024 ** 3)).toBe('1,4 GB');
  });

  it('distingue ir por delante de ir por detrás', () => {
    expect(formatDrift(0)).toBe('0 ms');
    expect(formatDrift(-45)).toBe('−45 ms');
    expect(formatDrift(1500)).toBe('+1.5 s');
    speak('es');
    expect(formatDrift(1500)).toBe('+1,5 s');
  });
});

describe('estado de un miembro', () => {
  it('da prioridad a los problemas', () => {
    const gone = member({ connected: false, player: 'failed' });
    expect(describeMember(gone)).toEqual({ text: 'Disconnected', mood: 'asleep' });
    const different = member({ ready: true, check: { result: 'different' } });
    expect(describeMember(different).mood).toBe('upset');
    expect(describeMember(member({ ready: true }))).toEqual({ text: 'Ready', mood: 'happy' });
    speak('es');
    expect(describeMember(member({ ready: true }))).toEqual({ text: 'Listo', mood: 'happy' });
  });
});

describe('por qué no se puede entrar', () => {
  it('distingue el límite de la red de un servidor lleno', () => {
    const texts = [
      describeEnd({ kind: 'limited', limit: 'rooms' }),
      describeEnd({ kind: 'limited', limit: 'connections' }),
      describeEnd({ kind: 'refused', reason: 'busy' }),
    ];
    expect(texts[0]).toContain('too many rooms open from your network');
    expect(texts[1]).toContain('too many people connected from your network');
    expect(texts[2]).toContain('The server can’t take any more rooms');
  });
});

describe('qué ha fallado', () => {
  it('añade el detalle técnico y no se pierde con errores inesperados', () => {
    expect(describeFailure({ kind: 'file', detail: 'os error 2' })).toBe(
      'Can’t read the file. os error 2',
    );
    expect(describeFailure('boom')).toContain('boom');
    speak('es');
    expect(describeFailure({ kind: 'no_room' })).toBe('Ya no estás en ninguna sala.');
  });
});

describe('a quién se espera', () => {
  it('nombra solo a quien está cargando', () => {
    const members = [
      member(),
      member({ id: 2, name: 'Luis', player: 'loading' }),
      member({ id: 3, name: 'Marta', player: 'loading' }),
      member({ id: 4, name: 'Pau', player: 'loading', connected: false }),
    ];
    expect(waitingFor(room(members))).toBe('Waiting for Luis and Marta');
    expect(waitingFor(room(members, { you: 2 }))).toBe('Waiting for you and Marta');
    speak('es');
    expect(waitingFor(room(members))).toBe('Esperando a Luis y Marta');
    expect(waitingFor(room(members, { you: 2 }))).toBe('Esperando a ti y Marta');
  });

  it('enumera a tres o más como lo hace cada idioma', () => {
    const members = ['Ana', 'Luis', 'Inés'].map((name, id) =>
      member({ id, name, player: 'loading', slow_source: true }),
    );
    expect(waitingFor(room(members, { you: 9 }))).toBe('Waiting for Ana, Luis, and Inés');
    expect(slowFor(room(members))).toBe('Ana, Luis, and Inés');
    speak('es');
    expect(waitingFor(room(members, { you: 9 }))).toBe('Esperando a Ana, Luis e Inés');
  });

  it('no dice nada si se está reproduciendo o en pausa', () => {
    const members = [member({ player: 'loading' })];
    expect(waitingFor(room(members, { playback: { playing: true } }))).toBeNull();
    expect(waitingFor(room(members, { wants_to_play: false }))).toBeNull();
    expect(waitingFor(room(members))).toContain('Your video');
  });
});
