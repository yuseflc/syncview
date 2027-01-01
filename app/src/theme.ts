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

/**
 * Hace `update` y lo descubre con un círculo que crece desde `origin`. Devuelve, cuando el cambio
 * ya está hecho, una función para esperar al final de la animación. `update` tiene que dejar la
 * página cambiada al volver.
 */
export async function reveal(origin: Element, update: () => void) {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
    update();
    return () => Promise.resolve();
  }
  const box = origin.getBoundingClientRect();
  const x = box.left + box.width / 2;
  const y = box.top + box.height / 2;
  const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  // En porcentajes: con la pantalla de Windows al 150 %, Chrome coloca mal los píxeles. Los del radio
  // son sobre la diagonal partida por la raíz de dos.
  const center = `${(x / innerWidth) * 100}% ${(y / innerHeight) * 100}%`;
  const reach = (radius / (Math.hypot(innerWidth, innerHeight) / Math.SQRT2)) * 100;

  const transition = document.startViewTransition(update);
  // Falla si la ventana está oculta o cambia de tamaño: el modo cambia igual, sin animación.
  transition.ready
    .then(() =>
      document.documentElement.animate(
        { clipPath: [`circle(0% at ${center})`, `circle(${reach}% at ${center})`] },
        { duration: 400, easing: 'ease-in-out', pseudoElement: '::view-transition-new(root)' },
      ),
    )
    .catch(() => {});
  await transition.updateCallbackDone;
  return () => transition.finished;
}
