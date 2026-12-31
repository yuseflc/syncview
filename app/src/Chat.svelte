<script lang="ts">
  import { act } from './api';
  import Face from './Face.svelte';
  import Icon from './Icon.svelte';
  import { t } from './language.svelte';
  import type { ChatLine, Room } from './types';

  const { lines, room }: { lines: ChatLine[]; room: Room } = $props();

  const texts = $derived(t().chat);
  let text = $state('');

  /** Lo que alguien escribe seguido va junto, bajo una sola cara. */
  const turns = $derived.by(() => {
    const turns: { from: number; name: string; texts: string[] }[] = [];
    for (const { from, name, text } of lines) {
      const last = turns.at(-1);
      if (last?.from === from && last.name === name) last.texts.push(text);
      else turns.push({ from, name, texts: [text] });
    }
    return turns;
  });

  function send(event: SubmitEvent) {
    event.preventDefault();
    if (!text.trim()) return;
    void act({ type: 'chat', text });
    text = '';
  }

  /** Mantiene a la vista la última línea. */
  function keepAtEnd(list: HTMLElement) {
    if (lines.length > 0) list.scrollTop = list.scrollHeight;
  }
</script>

<aside class="glass" aria-label={texts.label}>
  <div class="lines" role="log" {@attach keepAtEnd}>
    {#each turns as turn, index (index)}
      <div class={['turn', { mine: turn.from === room.you }]}>
        {#if turn.from !== room.you}
          <Face name={turn.name} size={28} />
          <strong>{turn.name}</strong>
        {:else}
          <span class="hidden">{turn.name}</span>
        {/if}
        {#each turn.texts as text, index (index)}
          <p class="selectable">{text}</p>
        {/each}
      </div>
    {:else}
      <p class="empty muted">{texts.empty}</p>
    {/each}
  </div>
  <form class="field" onsubmit={send}>
    <input
      id="message"
      bind:value={text}
      maxlength="500"
      placeholder={texts.placeholder}
      aria-label={texts.message}
      autocomplete="off"
    />
    <button class="primary" disabled={!text.trim()} aria-label={texts.send}>
      <Icon name="arrow-up" />
    </button>
  </form>
</aside>

<style>
  aside {
    grid-area: chat;
    position: relative;
    margin: 1.125rem 1.25rem 1.25rem 0;
    border-radius: 28px;
    overflow: hidden;
  }

  .lines {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    height: 100%;
    padding: 1rem 1rem 4.75rem;
    overflow-y: auto;
  }

  /* Los mensajes pasan por debajo de la casilla, que los difumina. */
  .field {
    position: absolute;
    inset: auto 0.75rem 0.75rem;
    backdrop-filter: blur(14px);
  }

  /* Las primeras líneas aparecen abajo, junto a la casilla. */
  .lines > :first-child {
    margin-top: auto;
  }

  .empty {
    padding: 0 1rem 0.5rem;
    text-align: center;
    text-wrap: balance;
  }

  .turn {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr);
    justify-items: start;
    gap: 0.25rem 0.5rem;
  }

  strong {
    align-self: center;
    font-size: 0.8125rem;
  }

  .turn p {
    grid-column: 2;
    padding: 0.5rem 0.875rem;
    border-radius: 1.125rem;
    background: var(--wash);
    overflow-wrap: anywhere;
    animation: arrive 0.25s cubic-bezier(0.3, 1.3, 0.4, 1);
  }

  .mine {
    justify-items: end;
  }

  .mine p {
    background: var(--ink);
    color: var(--paper);
  }

  .field button {
    width: 2.25rem;
    padding: 0;
  }

  @keyframes arrive {
    from {
      transform: translateY(8px) scale(0.96);
      opacity: 0;
    }
  }
</style>
