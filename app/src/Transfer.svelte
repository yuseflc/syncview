<script lang="ts">
  import { act } from './api';
  import { t } from './language.svelte';
  import { slowFor } from './texts';
  import type { Room, Transfer } from './types';

  interface Props {
    transfer: Transfer;
    room: Room;
    onown: () => void;
  }

  const { transfer, room, onown }: Props = $props();

  const texts = $derived(t().transfer);
  const slow = $derived(slowFor(room));
  const owner = $derived(
    room.members.find((member) => member.id === room.media?.owner)?.name ?? null,
  );
  const send = (sending: boolean) => act({ type: 'set_sending', sending });
</script>

<!-- Quien ha puesto el archivo puede enviarlo; los demás solo ven si lo están recibiendo. -->
<div class="state">
  {#if transfer.kind === 'receiving'}
    {#if transfer.slow}
      <p class="problem">{texts.slow}</p>
    {:else}
      <p class="muted">{texts.receiving(owner)}</p>
    {/if}
    <button onclick={onown}>{texts.haveCopy}</button>
  {:else if transfer.kind === 'sending'}
    {#if slow}
      <p class="problem">{texts.slowFor(slow)}</p>
    {:else}
      <p class="muted">{texts.sending}</p>
    {/if}
    <button onclick={() => send(false)}>{texts.stop}</button>
  {:else}
    <p class="muted">{texts.offer}</p>
    <button onclick={() => send(true)} disabled={transfer.kind === 'starting'}>
      {transfer.kind === 'starting' ? texts.starting : texts.start}
    </button>
    {#if transfer.kind === 'failed'}
      <p class="detail problem selectable">{texts.failed(transfer.detail)}</p>
    {/if}
  {/if}
</div>
