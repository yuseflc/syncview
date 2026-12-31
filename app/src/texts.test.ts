import { describe, expect, it } from 'vitest';

import {
  describeEnd,
  describeMember,
  formatDrift,
  formatSize,
  formatTime,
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

describe('formatos', () => {
  it('muestra las horas solo cuando hacen falta', () => {
    expect(formatTime(0)).toBe('0:00');
    expect(formatTime(65.9)).toBe('1:05');
    expect(formatTime(3725)).toBe('1:02:05');
    expect(formatTime(-3)).toBe('0:00');
  });

  it('elige la unidad del tamaño', () => {
    expect(formatSize(900)).toBe('900 bytes');
    expect(formatSize(1.4 * 1024 ** 3)).toBe('1,4 GB');
  });

  it('distingue ir por delante de ir por detrás', () => {
    expect(formatDrift(0)).toBe('0 ms');
    expect(formatDrift(-45)).toBe('−45 ms');
    expect(formatDrift(1500)).toBe('+1,5 s');
  });
});

describe('estado de un miembro', () => {
  it('da prioridad a los problemas', () => {
    const gone = member({ connected: false, player: 'failed' });
    expect(describeMember(gone)).toEqual({ text: 'Sin conexión', mood: 'asleep' });
    const different = member({ ready: true, check: { result: 'different' } });
    expect(describeMember(different).mood).toBe('upset');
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
    expect(texts[0]).toContain('Desde tu red ya hay demasiadas salas');
    expect(texts[1]).toContain('Desde tu red ya hay demasiada gente');
    expect(texts[2]).toContain('El servidor no admite más salas');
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
    expect(waitingFor(room(members))).toBe('Esperando a Luis y Marta');
  });

  it('no dice nada si se está reproduciendo o en pausa', () => {
    const members = [member({ player: 'loading' })];
    expect(waitingFor(room(members, { playback: { playing: true } }))).toBeNull();
    expect(waitingFor(room(members, { wants_to_play: false }))).toBeNull();
    expect(waitingFor(room(members))).toContain('Tu vídeo');
  });
});
