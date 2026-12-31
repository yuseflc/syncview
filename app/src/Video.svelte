<script lang="ts">
  import { act, openUrl, shareFile, updateDownloader, useFile } from './api';
  import Icon from './Icon.svelte';
  import { describeFailure, formatSize } from './texts';
  import Transfer from './Transfer.svelte';
  import type { Room, View } from './types';

  interface Props {
    view: View;
    room: Room;
  }

  const { view, room }: Props = $props();

  let url = $state('');
  let changing = $state(false);
  let refreshing = $state(false);
  let problem = $state<string | null>(null);

  const media = $derived(room.media?.media ?? null);
  const player = $derived(view.player);
  const mine = $derived(room.media?.owner === room.you);
  const ownerName = $derived(nameOf(room.media?.owner) ?? 'alguien que ya no está');
  const title = $derived(
    media?.kind === 'file' ? media.name : (player.title ?? 'Abriendo el vídeo…'),
  );
  const choosing = $derived(room.can_control && (changing || !media));

  function nameOf(id: number | undefined) {
    return room.members.find((member) => member.id === id)?.name;
  }

  async function attempt(action: () => Promise<void>) {
    problem = null;
    try {
      await action();
      return true;
    } catch (error) {
      problem = describeFailure(error);
      return false;
    }
  }

  /** Muchas webs dejan de funcionar hasta que yt-dlp se adapta a sus cambios. */
  async function refresh() {
    refreshing = true;
    if (await attempt(updateDownloader)) await act({ type: 'open_player' });
    refreshing = false;
  }

  async function open(event: SubmitEvent) {
    event.preventDefault();
    if (await attempt(() => openUrl(url))) {
      url = '';
      changing = false;
    }
  }

  async function share() {
    if (await attempt(shareFile)) changing = false;
  }
</script>

<section aria-label="Vídeo">
  {#if media}
    <div class="title">
      <div>
        <h1 {title}>{title}</h1>
        <p class="muted">
          {mine ? 'Lo has puesto tú' : `Lo ha puesto ${ownerName}`}{media.kind === 'url' ? `, de ${new URL(media.url).hostname}` : ''}
        </p>
      </div>
      {#if room.can_control && !changing}
        <button onclick={() => (changing = true)}>Cambiar vídeo</button>
      {/if}
    </div>
  {:else if room.can_control}
    <h1>¿Qué vais a ver?</h1>
  {:else}
    <div>
      <h1>Todavía no hay vídeo</h1>
      <p class="muted">Lo elige {nameOf(room.host)}, que lleva la sala.</p>
    </div>
  {/if}

  {#if choosing}
    <div class="choose">
      <form class="field" onsubmit={open}>
        <Icon name="link" />
        <input
          bind:value={url}
          type="text"
          placeholder="Enlace de YouTube, Twitch, un MP4…"
          aria-label="Enlace del vídeo"
          autocomplete="off"
          spellcheck="false"
          {@attach (input) => input.focus()}
        />
        <button class="primary" disabled={!url.trim()}>Poner</button>
      </form>
      <button class="file" onclick={share}><Icon name="file" /> Elegir un archivo</button>
      {#if media}
        <button class="link" onclick={() => (changing = false)}>Cancelar</button>
      {/if}
    </div>
  {/if}

  {#if media && !changing}
    {#if player.state.kind === 'needs_file' && media.kind === 'file'}
      <div class="state">
        {#if media.source}
          <p>
            Es un archivo de {formatSize(media.size)}. Elige tu copia o míralo desde el equipo de
            {ownerName}, sin descargarlo entero. Cada uno sabrá la dirección IP del otro.
          </p>
          <div class="choices">
            <button onclick={() => attempt(useFile)}>Elegir mi copia</button>
            <button
              class="primary"
              onclick={() => act({ type: 'receive' })}
              disabled={player.transfer.kind === 'starting'}
            >
              Verlo desde su equipo
            </button>
          </div>
        {:else}
          <p>
            Es un archivo de {formatSize(media.size)}. Elige tu copia o pide a {ownerName} que te lo
            envíe desde su app.
          </p>
          <button class="primary" onclick={() => attempt(useFile)}>Elegir mi copia</button>
        {/if}
        {#if player.transfer.kind === 'failed'}
          <p class="detail problem selectable">
            No se ha podido conectar con {ownerName}. {player.transfer.detail}
          </p>
        {/if}
      </div>
    {:else if player.state.kind === 'closed'}
      <div class="state">
        <p>Has cerrado el reproductor.</p>
        <button class="primary" onclick={() => act({ type: 'open_player' })}>Volver a abrirlo</button>
      </div>
    {:else if player.state.kind === 'failed'}
      <div class="state">
        <p class="problem">No se ha podido abrir el vídeo.</p>
        <div class="choices">
          {#if media.kind === 'url'}
            <button onclick={refresh} disabled={refreshing}>
              {refreshing ? 'Actualizando…' : 'Actualizar yt-dlp y reintentar'}
            </button>
          {/if}
          <button class="primary" onclick={() => act({ type: 'open_player' })}>
            Volver a intentarlo
          </button>
        </div>
        <p class="detail muted selectable">{player.state.detail}</p>
      </div>
    {:else if player.check?.result === 'different'}
      <div class="state">
        <p class="problem">
          Tu archivo no es igual que el de {ownerName}. Si es otra versión, puede que no veáis lo
          mismo a la vez.
        </p>
        <button onclick={() => attempt(useFile)}>Elegir otro</button>
      </div>
    {:else if player.check?.result === 'checking'}
      <p class="muted">Comprobando que todos tenéis el mismo archivo: {player.check.percent} %</p>
    {:else if player.check?.result === 'same' && room.media?.owner !== room.you}
      <p class="muted">Tu archivo es idéntico.</p>
    {/if}
    {#if media.kind === 'file' && (mine || player.transfer.kind === 'receiving')}
      <Transfer transfer={player.transfer} {room} onown={() => attempt(useFile)} />
    {/if}
  {/if}

  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</section>

<style>
  section {
    display: grid;
    gap: 1rem;
  }

  .title {
    display: flex;
    align-items: start;
    justify-content: space-between;
    gap: 1.5rem;
  }

  h1 {
    display: -webkit-box;
    overflow: hidden;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    text-wrap: pretty;
  }

  h1 + p {
    margin-top: 0.375rem;
  }

  .choose {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
  }

  .choose form {
    flex: 1 1 18rem;
  }

  .file {
    height: 3rem;
    padding: 0 1.25rem;
  }
</style>
