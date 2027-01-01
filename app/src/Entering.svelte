<script lang="ts">
  import { t } from './language.svelte';
  import LanguageSwitch from './LanguageSwitch.svelte';
  import Logo from './Logo.svelte';
  import ThemeSwitch from './ThemeSwitch.svelte';
  import type { Theme } from './types';
  import WindowButtons from './WindowButtons.svelte';

  interface Props {
    theme: Theme;
    /** El servidor tarda en contestar porque estaba dormido. */
    waking: boolean;
    oncancel: () => void;
  }

  let { theme = $bindable(), waking, oncancel }: Props = $props();

  const texts = $derived(t().home);
</script>

<!-- La sala antes de que llegue, con las mismas medidas que en Room.svelte. -->
<div class="room">
  <header data-tauri-drag-region="deep">
    <Logo size={30} busy />
    <span class="bone" style:width="8rem" style:height="1.125rem"></span>
    <span class="space"></span>
    <LanguageSwitch />
    <ThemeSwitch bind:theme />
    <WindowButtons />
  </header>

  <main>
    <div class="screen glass">
      <div class="message">
        <div role="status">
          <h1>{waking ? texts.waking : texts.connecting}</h1>
          {#if waking}<p class="muted">{texts.wakingDetail}</p>{/if}
        </div>
        <button onclick={oncancel}>{t().cancel}</button>
      </div>
      <div class="controls" aria-hidden="true">
        <span class="bone line"></span>
        <span class="bone" style:width="3.5rem" style:height="3.5rem"></span>
      </div>
    </div>
    <div class="people glass" aria-hidden="true">
      {#each [6, 4.5, 7] as width (width)}
        <div class="person">
          <span class="bone" style:width="2.625rem" style:height="2.625rem"></span>
          <span class="bone" style:width="{width}rem" style:height="0.875rem"></span>
        </div>
      {/each}
    </div>
  </main>

  <aside class="glass" aria-hidden="true">
    {#each [8, 11, 6.5] as width (width)}
      <span class="bone bubble" style:width="{width}rem"></span>
    {/each}
    <span class="bone" style:height="3rem"></span>
  </aside>
</div>

<style>
  .room {
    display: grid;
    grid-template: auto minmax(0, 1fr) / minmax(0, 1fr) 19rem;
    grid-template-areas: 'header header' 'main chat';
    height: 100%;
    animation: arrive 0.3s ease-out;
  }

  header {
    grid-area: header;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 1rem 1.25rem 0.375rem;
  }

  .space {
    flex: 1;
  }

  main {
    grid-area: main;
    display: flex;
    flex-direction: column;
    gap: 1rem;
    min-width: 0;
    /* Llega hasta los botones de la cabecera para no cortar la sombra de los paneles. */
    margin-top: -0.375rem;
    padding: 1.5rem 1.25rem 1.25rem;
    overflow: auto;
  }

  .screen {
    border-radius: 28px;
    display: grid;
    gap: 1.25rem;
    flex: none;
    padding: 1.5rem;
  }

  .message {
    display: flex;
    align-items: start;
    justify-content: space-between;
    gap: 1.5rem;
    min-height: 4rem;
  }

  .message p {
    margin-top: 0.375rem;
  }

  .controls {
    display: grid;
    justify-items: center;
    gap: 1.375rem;
  }

  .line {
    width: 100%;
    height: 5px;
  }

  .people {
    display: flex;
    flex: 1 0 auto;
    flex-direction: column;
    gap: 1rem;
    padding: 2.5rem 1.5rem 1rem;
    border-radius: 28px;
  }

  .person {
    display: flex;
    align-items: center;
    gap: 0.875rem;
  }

  aside {
    grid-area: chat;
    display: flex;
    flex-direction: column;
    justify-content: end;
    gap: 0.5rem;
    margin: 1.125rem 1.25rem 1.25rem 0;
    padding: 0.75rem;
    border-radius: 28px;
  }

  .bubble {
    height: 2.375rem;
  }

  .bubble:nth-last-child(2) {
    margin-bottom: 0.5rem;
  }

  @keyframes arrive {
    from {
      opacity: 0;
    }
  }
</style>
