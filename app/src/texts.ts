// Textos que dependen del estado. Los fijos están en cada pantalla.

import type { Mood } from './faces';
import type { EndReason, Member, Problem, Room } from './types';

const names = new Intl.ListFormat('es', { type: 'conjunction' });
const sizes = new Intl.NumberFormat('es', { maximumFractionDigits: 1 });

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
  return `${sizes.format(value)} ${units[unit]}`;
}

export function formatDrift(milliseconds: number): string {
  if (milliseconds === 0) return '0 ms';
  const sign = milliseconds < 0 ? '−' : '+';
  const size = Math.abs(milliseconds);
  return size < 1000 ? `${sign}${size} ms` : `${sign}${sizes.format(size / 1000)} s`;
}

/** Lo más importante que hay que saber de un miembro, y la cara que pone. */
export function describeMember(
  member: Member,
  media?: 'url' | 'file',
): { text: string; mood: Mood } {
  const says = (text: string, mood: Mood = 'calm') => ({ text, mood });
  if (!member.connected) return says('Sin conexión', 'asleep');
  if (member.player === 'failed') return says('No se le abre el vídeo', 'upset');
  if (member.check?.result === 'different') return says('Tiene un archivo distinto', 'upset');
  if (member.slow_source) return says('Le llega demasiado lento', 'upset');
  if (member.player === 'loading') return says('Cargando', 'waiting');
  if (member.player === 'missing' && media) {
    return says(media === 'file' ? 'Le falta el archivo' : 'Tiene el reproductor cerrado');
  }
  if (member.check?.result === 'checking') return says(`Comprobando, ${member.check.percent} %`);
  return member.ready ? says('Listo', 'happy') : says('En la sala');
}

/** A quién se espera, o `null` si no se espera a nadie. */
export function waitingFor(room: Room): string | null {
  if (!room.wants_to_play || room.playback.playing) return null;
  const loading = room.members.filter(
    (member) => member.connected && member.player === 'loading',
  );
  if (loading.length === 0) return 'Un momento…';
  if (loading.length === 1 && loading[0]?.id === room.you) {
    return 'Tu vídeo está cargando. Los demás esperan.';
  }
  const who = loading.map((member) => (member.id === room.you ? 'ti' : member.name));
  return `Esperando a ${names.format(who)}`;
}

/** A quién le llega el archivo demasiado despacio, o `null` si a nadie. */
export function slowFor(room: Room): string | null {
  const slow = room.members.filter((member) => member.connected && member.slow_source);
  return slow.length > 0 ? names.format(slow.map((member) => member.name)) : null;
}

export function describeEnd(reason: EndReason): string {
  if (reason.kind === 'unreachable') {
    return 'No se puede conectar con el servidor. Comprueba tu conexión y la dirección del servidor.';
  }
  if (reason.kind === 'limited') {
    return reason.limit === 'rooms'
      ? 'Desde tu red ya hay demasiadas salas abiertas. Entra en una de ellas o prueba dentro de un rato.'
      : 'Desde tu red ya hay demasiada gente conectada. Prueba dentro de un rato.';
  }
  switch (reason.reason) {
    case 'not_found':
      return 'Esa sala ya no existe. Se cierra cuando salen todos: pide un enlace nuevo.';
    case 'full':
      return 'La sala está llena. Caben 10 personas.';
    case 'busy':
      return 'El servidor no admite más salas ahora mismo. Prueba dentro de un rato.';
    case 'version':
      return 'Tu versión de SyncView no es la misma que la del servidor. Actualiza la app.';
  }
}

export function describeProblem(problem: Problem): string {
  switch (problem.kind) {
    case 'name':
      return 'Escribe un nombre de hasta 24 letras.';
    case 'server':
      return 'Esa dirección no vale. Debe parecerse a sync.ejemplo.com.';
    case 'insecure_server':
      return 'Ese servidor no va cifrado. Fuera de tu red, la dirección tiene que empezar por https.';
    case 'invitation':
      return 'Eso no es un código ni un enlace de sala. Un código se parece a K7M2P-9XQ4T.';
    case 'url':
      return 'Eso no es un enlace. Cópialo entero, empezando por https.';
    case 'private_url':
      return 'Ese enlace lleva a una red privada y los demás no podrían abrirlo.';
    case 'file':
      return `No se puede leer el archivo. ${problem.detail}`;
    case 'update':
      return `No se ha podido actualizar. Comprueba tu conexión y prueba otra vez. ${problem.detail}`;
    case 'installation':
      return `La instalación está incompleta. Vuelve a instalar SyncView. ${problem.detail}`;
    case 'no_room':
      return 'Ya no estás en ninguna sala.';
  }
}

/** Los comandos fallan con un `Problem`; cualquier otra cosa es un error de la app. */
export function describeFailure(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'kind' in error) {
    return describeProblem(error as Problem);
  }
  return `Algo ha fallado en la app: ${String(error)}`;
}
