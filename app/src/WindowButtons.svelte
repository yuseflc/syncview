<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';

  import Icon from './Icon.svelte';
  import { t } from './language.svelte';

  // La ventana no lleva la barra de Windows: se mueve desde la cabecera de cada pantalla, que tiene
  // `data-tauri-drag-region`. Los botones son como los del reproductor.
  const frame = getCurrentWindow();
  const texts = $derived(t().window);

  let maximized = $state(false);

  // También se maximiza con doble clic en la cabecera, con el teclado o al arrastrarla arriba.
  $effect(() => {
    const check = async () => (maximized = await frame.isMaximized());
    void check();
    const listening = frame.onResized(() => void check());
    return () => void listening.then((stop) => stop());
  });
</script>

<div class="window glass">
  <button aria-label={texts.minimize} title={texts.minimize} onclick={() => frame.minimize()}>
    <Icon name="minus" />
  </button>
  <button
    aria-label={maximized ? texts.restore : texts.maximize}
    title={maximized ? texts.restore : texts.maximize}
    onclick={() => frame.toggleMaximize()}
  >
    <Icon name={maximized ? 'copy' : 'square'} size={14} />
  </button>
  <button aria-label={texts.close} title={texts.close} onclick={() => frame.close()}>
    <Icon name="close" />
  </button>
</div>

<style>
  .window {
    display: flex;
    flex: none;
    padding: 0.125rem;
    border-radius: 999px;
  }

  button {
    width: 2.125rem;
    min-height: 2rem;
    padding: 0;
    background: none;
  }

  button:hover:not(:disabled) {
    background: var(--wash);
  }
</style>
