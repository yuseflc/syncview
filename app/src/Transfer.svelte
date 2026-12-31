<script lang="ts">
  import { act } from './api';
  import { slowFor } from './texts';
  import type { Room, Transfer } from './types';

  interface Props {
    transfer: Transfer;
    room: Room;
    onown: () => void;
  }

  const { transfer, room, onown }: Props = $props();

  const slow = $derived(slowFor(room));
  const owner = $derived(room.members.find((member) => member.id === room.media?.owner)?.name);
  const send = (sending: boolean) => act({ type: 'set_sending', sending });
</script>

<!-- Quien ha puesto el archivo puede enviarlo; los demás solo ven si lo están recibiendo. -->
<div class="state">
  {#if transfer.kind === 'receiving'}
    {#if transfer.slow}
      <p class="problem">
        El archivo llega más despacio de lo que pide el vídeo, así que habrá parones. Si puedes,
        consigue tu propia copia.
      </p>
    {:else}
      <p class="muted">Lo estás viendo desde el equipo de {owner}.</p>
    {/if}
    <button onclick={onown}>Ya tengo mi copia</button>
  {:else if transfer.kind === 'sending'}
    {#if slow}
      <p class="problem">
        A {slow} le llega demasiado despacio: tu subida no da para este vídeo.
      </p>
    {:else}
      <p class="muted">Quien no tenga el archivo puede verlo desde tu equipo.</p>
    {/if}
    <button onclick={() => send(false)}>Dejar de enviarlo</button>
  {:else}
    <p class="muted">
      ¿A alguien le falta el archivo? Puede verlo desde tu equipo. Os conectáis directamente, así
      que cada uno sabrá la dirección IP del otro.
    </p>
    <button onclick={() => send(true)} disabled={transfer.kind === 'starting'}>
      {transfer.kind === 'starting' ? 'Preparando…' : 'Enviarlo'}
    </button>
    {#if transfer.kind === 'failed'}
      <p class="detail problem selectable">No se ha podido preparar el envío. {transfer.detail}</p>
    {/if}
  {/if}
</div>
