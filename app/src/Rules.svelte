<script lang="ts">
  import { act } from './api';
  import Segmented from './Segmented.svelte';
  import type { Control, Room } from './types';

  const { room }: { room: Room } = $props();

  const host = $derived(room.members.find((member) => member.id === room.host)?.name);
  const choices: { value: Control; text: string }[] = [
    { value: 'everyone', text: 'Todos' },
    { value: 'host', text: 'Solo yo' },
  ];
</script>

<section aria-label="Normas de la sala">
  {#if room.host === room.you}
    <div class="rule">
      <span>Pueden pausar y saltar</span>
      <Segmented
        label="Pueden pausar y saltar"
        value={room.control}
        options={choices}
        onchange={(control) => act({ type: 'set_control', control })}
      />
    </div>
    <label class="rule">
      Parar si a alguien se le queda cargando
      <input
        type="checkbox"
        role="switch"
        checked={room.wait}
        onchange={(event) => act({ type: 'set_wait', wait: event.currentTarget.checked })}
      />
    </label>
  {:else}
    <p class="muted">
      {room.control === 'everyone' ? 'Todos pueden' : `Solo ${host} puede`} pausar y saltar. La sala
      {room.wait ? 'para' : 'no para'} si a alguien se le queda cargando.
    </p>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem 2rem;
    margin-top: auto;
    padding: 0.25rem;
    font-size: 0.875rem;
  }

  .rule {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }

  /* Interruptor: la bola se estira al pulsar. */
  input {
    position: relative;
    width: 2.75rem;
    height: 1.625rem;
    margin: 0;
    border-radius: 999px;
    background: var(--line);
    appearance: none;
    transition: background 0.2s;
  }

  input::before {
    content: '';
    position: absolute;
    top: 3px;
    left: 3px;
    width: 1.25rem;
    height: 1.25rem;
    border-radius: 999px;
    background: var(--paper);
    transition:
      left 0.25s cubic-bezier(0.3, 1.2, 0.4, 1),
      width 0.15s;
  }

  input:checked {
    background: var(--ink);
  }

  input:checked::before {
    left: calc(100% - 1.25rem - 3px);
  }

  input:active::before {
    width: 1.5rem;
  }

  input:checked:active::before {
    left: calc(100% - 1.5rem - 3px);
  }
</style>
