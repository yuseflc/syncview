<script lang="ts">
  import { act } from './api';
  import Icon from './Icon.svelte';
  import { t } from './language.svelte';
  import { formatTime } from './texts';
  import type { Room, View } from './types';

  const { view, room }: { view: View; room: Room } = $props();

  const SHORT_JUMP = 5;
  const LONG_JUMP = 60;

  let now = $state(Date.now());
  /** Posición elegida mientras se arrastra la barra. */
  let dragged = $state<number | null>(null);

  const texts = $derived(t().controls);
  const duration = $derived(view.player.duration);
  const position = $derived.by(() => {
    if (dragged !== null) return dragged;
    const { clock } = room;
    const seconds = clock.state === 'paused' ? clock.position : (now - clock.zero_at) / 1000;
    return Math.min(Math.max(seconds, 0), duration ?? Infinity);
  });
  const enabled = $derived(room.can_control && room.media !== null);
  const you = $derived(room.members.find((member) => member.id === room.you));
  const toggleText = $derived(room.wants_to_play ? texts.pause : texts.play);

  $effect(() => {
    if (room.clock.state !== 'playing') return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 250);
    return () => clearInterval(timer);
  });

  const toggle = () => act({ type: 'set_playing', playing: !room.wants_to_play });
  const jump = (seconds: number) => act({ type: 'seek_by', seconds });

  function seek(event: Event & { currentTarget: HTMLInputElement }) {
    dragged = null;
    void act({ type: 'seek_to', position: event.currentTarget.valueAsNumber });
  }

  /** Las mismas teclas que en mpv, salvo donde ya significan otra cosa. */
  function onkeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (event.ctrlKey || event.altKey || event.metaKey || target.closest('input, dialog')) return;
    if (event.key === 'Enter' && !target.closest('button')) {
      document.getElementById('message')?.focus();
      event.preventDefault();
      return;
    }
    if (!enabled || (event.key === ' ' && target.closest('button'))) return;
    const actions: Record<string, () => unknown> = {
      ' ': toggle,
      ArrowLeft: () => jump(-SHORT_JUMP),
      ArrowRight: () => jump(SHORT_JUMP),
      ArrowDown: () => jump(-LONG_JUMP),
      ArrowUp: () => jump(LONG_JUMP),
    };
    const action = actions[event.key];
    if (!action) return;
    event.preventDefault();
    action();
  }
</script>

<svelte:window {onkeydown} />

{#snippet jumpIcon(back: boolean)}
  <svg viewBox="0 0 24 24" width="26" height="26" fill="none" aria-hidden="true">
    <g
      stroke="currentColor"
      stroke-width="1.75"
      stroke-linecap="round"
      stroke-linejoin="round"
      transform={back ? undefined : 'matrix(-1 0 0 1 24 0)'}
    >
      <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
      <path d="M3 3v5h5" />
    </g>
    <text x="12" y="15.6" fill="currentColor" font-size="9" font-weight="800" text-anchor="middle">
      {SHORT_JUMP}
    </text>
  </svg>
{/snippet}

<section aria-label={texts.label}>
  <div class="timeline">
    <span class="time">{formatTime(position)}</span>
    <input
      type="range"
      class={{ unknown: duration === null }}
      min="0"
      max={duration ?? 1}
      step="1"
      value={duration === null ? 0 : position}
      disabled={!enabled || duration === null}
      aria-label={texts.position}
      aria-valuetext={formatTime(position)}
      title={texts.arrows}
      style:--done={duration ? position / duration : 0}
      oninput={(event) => (dragged = event.currentTarget.valueAsNumber)}
      onchange={seek}
    />
    <span class="time muted">{duration === null ? '-:--' : formatTime(duration)}</span>
  </div>

  <div class="buttons">
    <button
      class="jump"
      disabled={!enabled}
      onclick={() => jump(-SHORT_JUMP)}
      aria-label={texts.back}
      title="{texts.back} (←)"
    >
      {@render jumpIcon(true)}
    </button>
    <button
      class="toggle primary"
      disabled={!enabled}
      onclick={toggle}
      aria-label={toggleText}
      title="{toggleText} ({texts.space})"
    >
      <svg viewBox="0 0 24 24" width="24" height="24" fill="currentColor" aria-hidden="true">
        {#if room.wants_to_play}
          <rect x="5.5" y="4" width="4.5" height="16" rx="1.75" />
          <rect x="14" y="4" width="4.5" height="16" rx="1.75" />
        {:else}
          <path d="M8 5.2v13.6l11-6.8z" stroke="currentColor" stroke-width="3" stroke-linejoin="round" />
        {/if}
      </svg>
    </button>
    <button
      class="jump"
      disabled={!enabled}
      onclick={() => jump(SHORT_JUMP)}
      aria-label={texts.forward}
      title="{texts.forward} (→)"
    >
      {@render jumpIcon(false)}
    </button>

    <button
      class={['ready', { primary: you?.ready }]}
      aria-pressed={you?.ready ?? false}
      onclick={() => act({ type: 'set_ready', ready: !you?.ready })}
    >
      {#if you?.ready}<Icon name="check" size={16} />{/if}
      {texts.ready}
    </button>
  </div>
</section>

<style>
  section {
    display: grid;
    gap: 0.75rem;
  }

  .timeline {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }

  .time {
    min-width: 2.75rem;
    font-size: 0.875rem;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  .time:last-child {
    text-align: right;
  }

  .buttons {
    display: grid;
    grid-template-columns: 1fr auto auto auto 1fr;
    align-items: center;
    gap: 0.75rem;
  }

  .buttons > * {
    grid-row: 1;
  }

  .jump {
    grid-column: 4;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    background: none;
  }

  .jump:first-child {
    grid-column: 2;
  }

  .jump:hover:not(:disabled) {
    background: var(--wash);
  }

  .toggle {
    grid-column: 3;
    width: 3.5rem;
    height: 3.5rem;
    padding: 0;
  }

  .ready {
    grid-column: 5;
    justify-self: end;
  }

  /* La barra crece al acercarse, para acertar mejor. */
  input {
    --thumb: 14px;
    flex: 1;
    min-width: 0;
    height: 1.5rem;
    margin: 0;
    background: none;
    appearance: none;
  }

  input::-webkit-slider-runnable-track {
    height: 5px;
    border-radius: 999px;
    background: linear-gradient(var(--ink), var(--ink)) no-repeat var(--line);
    background-size: calc(var(--thumb) / 2 + var(--done) * (100% - var(--thumb))) 100%;
    transition: height 0.15s;
  }

  input.unknown::-webkit-slider-runnable-track {
    background-size: 0;
  }

  input:hover:not(:disabled)::-webkit-slider-runnable-track {
    height: 9px;
  }

  input::-webkit-slider-thumb {
    width: var(--thumb);
    height: var(--thumb);
    margin-top: -4.5px;
    border-radius: 50%;
    background: var(--ink);
    appearance: none;
    transition:
      margin 0.15s,
      scale 0.15s;
  }

  input:hover:not(:disabled)::-webkit-slider-thumb {
    margin-top: -2.5px;
    scale: 1.3;
  }

  input:disabled::-webkit-slider-thumb {
    visibility: hidden;
  }
</style>
