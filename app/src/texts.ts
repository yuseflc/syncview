// Qué texto toca según el estado. Las palabras están en `locales`.

import type { Mood } from './faces';
import { language, t } from './language.svelte';
import type { EndReason, Language, Member, Problem, Room } from './types';

const formats = (language: Language) => ({
  names: new Intl.ListFormat(language, { type: 'conjunction' }),
  sizes: new Intl.NumberFormat(language, { maximumFractionDigits: 1 }),
});
const FORMATS: Record<Language, ReturnType<typeof formats>> = {
  en: formats('en'),
  es: formats('es'),
};

const listNames = (names: string[]) => FORMATS[language()].names.format(names);
const formatNumber = (value: number) => FORMATS[language()].sizes.format(value);

export function formatTime(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  const pad = (value: number) => String(value).padStart(2, '0');
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor(total / 60) % 60;
  return hours > 0
    ? `${hours}:${pad(minutes)}:${pad(total % 60)}`
    : `${minutes}:${pad(total % 60)}`;
}

/** Tamaños como los muestra Windows: en múltiplos de 1024. */
export function formatSize(bytes: number): string {
  const units = ['bytes', 'KB', 'MB', 'GB', 'TB'];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${formatNumber(value)} ${units[unit]}`;
}

export function formatDrift(milliseconds: number): string {
  if (milliseconds === 0) return '0 ms';
  const sign = milliseconds < 0 ? '−' : '+';
  const size = Math.abs(milliseconds);
  return size < 1000 ? `${sign}${size} ms` : `${sign}${formatNumber(size / 1000)} s`;
}

/** Lo más importante que hay que saber de un miembro, y la cara que pone. */
export function describeMember(
  member: Member,
  media?: 'url' | 'file',
): { text: string; mood: Mood } {
  const texts = t().member;
  const says = (text: string, mood: Mood = 'calm') => ({ text, mood });
  if (!member.connected) return says(texts.offline, 'asleep');
  if (member.player === 'failed') return says(texts.failed, 'upset');
  if (member.check?.result === 'different') return says(texts.different, 'upset');
  if (member.slow_source) return says(texts.slow, 'upset');
  if (member.player === 'loading') return says(texts.loading, 'waiting');
  if (member.player === 'missing' && media) {
    return says(media === 'file' ? texts.noFile : texts.closed);
  }
  if (member.check?.result === 'checking') return says(texts.checking(member.check.percent));
  return member.ready ? says(texts.ready, 'happy') : says(texts.present);
}

/** A quién se espera, o `null` si no se espera a nadie. */
export function waitingFor(room: Room): string | null {
  if (!room.wants_to_play || room.playback.playing) return null;
  const texts = t().waiting;
  const loading = room.members.filter(
    (member) => member.connected && member.player === 'loading',
  );
  if (loading.length === 0) return texts.moment;
  if (loading.length === 1 && loading[0]?.id === room.you) {
    return texts.yours;
  }
  const who = loading.map((member) => (member.id === room.you ? texts.you : member.name));
  return texts.others(listNames(who));
}

/** A quién le llega el archivo demasiado despacio, o `null` si a nadie. */
export function slowFor(room: Room): string | null {
  const slow = room.members.filter((member) => member.connected && member.slow_source);
  return slow.length > 0 ? listNames(slow.map((member) => member.name)) : null;
}

export function describeEnd(reason: EndReason): string {
  const texts = t().ended;
  if (reason.kind === 'unreachable') return texts.unreachable;
  if (reason.kind === 'limited') {
    return reason.limit === 'rooms' ? texts.tooManyRooms : texts.tooManyConnections;
  }
  switch (reason.reason) {
    case 'not_found':
      return texts.notFound;
    case 'full':
      return texts.full;
    case 'busy':
      return texts.busy;
    case 'version':
      return texts.version;
  }
}

export function describeProblem(problem: Problem): string {
  const texts = t().problem;
  switch (problem.kind) {
    case 'name':
      return texts.name;
    case 'server':
      return texts.server;
    case 'insecure_server':
      return texts.insecureServer;
    case 'invitation':
      return texts.invitation;
    case 'url':
      return texts.url;
    case 'private_url':
      return texts.privateUrl;
    case 'file':
      return texts.file(problem.detail);
    case 'update':
      return texts.update(problem.detail);
    case 'installation':
      return texts.installation(problem.detail);
    case 'no_room':
      return texts.noRoom;
  }
}

/** Los comandos fallan con un `Problem`; cualquier otra cosa es un error de la app. */
export function describeFailure(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'kind' in error) {
    return describeProblem(error as Problem);
  }
  return t().problem.unknown(String(error));
}
