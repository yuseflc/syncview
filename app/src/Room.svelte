<script lang="ts">
  import Chat from './Chat.svelte';
  import Controls from './Controls.svelte';
  import Icon from './Icon.svelte';
  import { t } from './language.svelte';
  import LanguageSwitch from './LanguageSwitch.svelte';
  import Logo from './Logo.svelte';
  import Members from './Members.svelte';
  import Rules from './Rules.svelte';
  import { waitingFor } from './texts';
  import ThemeSwitch from './ThemeSwitch.svelte';
  import type { ChatLine, Room, Theme, View } from './types';
  import Video from './Video.svelte';

  interface Props {
    view: View;
    room: Room;
    chat: ChatLine[];
    theme: Theme;
    onleave: () => void;
  }

  let { view, room, chat, theme = $bindable(), onleave }: Props = $props();

  let copied = $state(false);
  const texts = $derived(t().room);
  const waiting = $derived(waitingFor(room));
  const offline = $derived(view.link !== 'online');

  async function copy() {
    await navigator.clipboard.writeText(room.invitation);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }
</script>

<div class="room">
  <header>
    <Logo size={30} busy={offline || waiting !== null} />
    <strong class="selectable" title={texts.code}>{room.code}</strong>
    <button class={['copy glass', { copied }]} onclick={copy}>
      <span class="swap" aria-hidden="true">
        <Icon name="copy" size={16} />
        <Icon name="check" size={16} />
      </span>
      {copied ? texts.copied : texts.copy}
    </button>
    <span class="space"></span>
    <span class="switch glass"><LanguageSwitch short /></span>
    <span class="switch glass"><ThemeSwitch bind:theme /></span>
    <button class="glass" onclick={onleave}>
      <Icon name="log-out" size={16} /> {texts.leave}
    </button>
  </header>

  <main>
    <div class="screen">
      <p class={['notice', { shown: offline || waiting }]} role="status">
        {#if offline}
          {texts.offline}
        {:else if waiting}
          {waiting}
        {/if}
      </p>
      <Video {view} {room} />
      <Controls {view} {room} />
    </div>
    <div class="people glass">
      <Members {room} />
      <Rules {room} />
    </div>
  </main>

  <Chat lines={chat} {room} />
</div>

<style>
  .room {
    display: grid;
    grid-template: auto minmax(0, 1fr) / minmax(0, 1fr) 19rem;
    grid-template-areas: 'header header' 'main chat';
    height: 100%;
  }

  header {
    grid-area: header;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 1rem 1.25rem 0.375rem;
  }

  strong {
    font-size: 1.0625rem;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .switch {
    display: grid;
    border-radius: 999px;
  }

  .space {
    flex: 1;
  }

  /* El icono de copiar encoge y deja paso al de hecho. */
  .swap {
    display: grid;
  }

  .swap > :global(svg) {
    grid-area: 1 / 1;
    transition:
      scale 0.25s cubic-bezier(0.3, 1.4, 0.4, 1),
      opacity 0.15s;
  }

  .copy:not(.copied) .swap > :global(:last-child),
  .copy.copied .swap > :global(:first-child) {
    scale: 0.3;
    opacity: 0;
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

  .people {
    display: flex;
    flex: 1 0 auto;
    flex-direction: column;
    gap: 1rem;
    padding: 1rem 1.25rem;
    border-radius: 28px;
  }

  /* La pantalla: cristal ahumado en los dos modos, como la ventana del vídeo. */
  .screen {
    color-scheme: dark;
    position: relative;
    display: grid;
    gap: 1.25rem;
    flex: none;
    padding: 1.5rem;
    border-radius: 28px;
    background: var(--screen);
    backdrop-filter: var(--blur);
    box-shadow:
      inset 0 0 0 1px rgb(255 255 255 / 0.14),
      0 14px 40px rgb(0 0 0 / 0.16);
    color: var(--ink);
  }

  .notice {
    position: absolute;
    top: 0;
    inset-inline: 1.5rem;
    width: fit-content;
    margin-inline: auto;
    padding: 0.375rem 1rem;
    border-radius: 999px;
    background: var(--ink);
    box-shadow: 0 0 0 2px var(--paper);
    color: #000;
    font-size: 0.875rem;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
    overflow: hidden;
    translate: 0 -50%;
    scale: 0.9;
    opacity: 0;
    transition:
      scale 0.25s cubic-bezier(0.3, 1.4, 0.4, 1),
      opacity 0.15s;
    pointer-events: none;
  }

  .notice.shown {
    scale: 1;
    opacity: 1;
  }
</style>
