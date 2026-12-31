// Modo claro u oscuro. Mientras no se elija uno se sigue el de Windows. Los colores de app.css
// cambian solos con `color-scheme`.

import { setTheme } from './api';
import type { Theme } from './types';

/** Lo aplica a esta ventana. */
export function paint(theme: Theme) {
  document.documentElement.style.colorScheme = theme === 'system' ? '' : theme;
}

/**
 * Lo aplica, lo recuerda y se lo pasa al marco de la ventana y al reproductor. Devuelve con qué se
 * ha quedado: si es el modo que tiene Windows, se vuelve a seguir a Windows.
 */
export async function choose(theme: Theme) {
  paint(theme);
  const kept = await setTheme(theme);
  paint(kept);
  return kept;
}
