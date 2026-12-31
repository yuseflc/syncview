// Modo claro, oscuro o el de Windows. Los colores de app.css cambian solos con `color-scheme`.

import { setTheme } from './api';
import type { Theme } from './types';

/** Lo aplica a esta ventana. */
export function paint(theme: Theme) {
  document.documentElement.style.colorScheme = theme === 'system' ? '' : theme;
}

/** Lo aplica, lo recuerda y se lo pasa al marco de la ventana y al reproductor. */
export function choose(theme: Theme) {
  paint(theme);
  return setTheme(theme);
}
