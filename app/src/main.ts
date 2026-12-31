import './app.css';

import { mount } from 'svelte';

import App from './App.svelte';

// En un navegador normal no hay parte Rust: se enseñan las pantallas con datos de ejemplo.
if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) {
  const { usePreview } = await import('./preview');
  usePreview();
}

// Todas las caras parpadean a la vez. Con una animación continua, la ventana se redibujaría sin parar.
const { classList } = document.documentElement;
setInterval(() => {
  classList.add('blink');
  setTimeout(() => classList.remove('blink'), 130);
}, 5000);

const target = document.getElementById('app');
if (target) mount(App, { target });
