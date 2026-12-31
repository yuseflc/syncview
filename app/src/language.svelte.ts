// Idioma de la interfaz. Lo que se dibuja leyendo `t()` cambia solo al elegir otro.

import { setLanguage } from './api';
import { en, type Dictionary } from './locales/en';
import { es } from './locales/es';
import type { Language } from './types';

const DICTIONARIES: Record<Language, Dictionary> = { en, es };

let current = $state<Language>('en');

export const language = () => current;

/** Los textos en el idioma elegido. */
export const t = () => DICTIONARIES[current];

/** Lo aplica a esta ventana. */
export function speak(next: Language) {
  current = next;
}

/** Lo aplica, lo recuerda y se lo pasa al reproductor. */
export function choose(next: Language) {
  speak(next);
  return setLanguage(next);
}
