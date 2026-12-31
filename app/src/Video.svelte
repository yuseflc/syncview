<script lang="ts">
  import { act, openUrl, shareFile, updateDownloader, useFile } from './api';
  import Icon from './Icon.svelte';
  import { t } from './language.svelte';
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
  let failure = $state.raw<unknown>(null);

  const media = $derived(room.media?.media ?? null);
  const player = $derived(view.player);
  const mine = $derived(room.media?.owner === room.you);
  const texts = $derived(t().video);
  const owner = $derived(nameOf(room.media?.owner) ?? null);
  const ownerName = $derived(owner ?? t().someoneGone);
  /** `null` mientras se abre un enlace: su título no se sabe hasta que carga. */
  const title = $derived.by(() => {
    if (media?.kind !== 'url') return media?.name ?? null;
    const stopped = player.state.kind === 'failed' || player.state.kind === 'closed';
    return player.title ?? (stopped ? media.url.replace(/^https?:\/\/(www\.)?/, '') : null);
  });
  const site = $derived(media?.kind === 'url' ? new URL(media.url).hostname : null);
  const choosing = $derived(room.can_control && (changing || !media));

  function nameOf(id: number | undefined) {
    return room.members.find((member) => member.id === id)?.name;
  }

  async function attempt(action: () => Promise<void>) {
    failure = null;
    try {
      await action();
      return true;
    } catch (error) {
      failure = error;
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

<section aria-label={texts.label}>
  {#if media}
    <div class="title">
      <div>
        {#if title === null}
          <h1 class="bone"><span class="hidden">{texts.opening}</span></h1>
        {:else}
          <h1 {title}>{title}</h1>
        {/if}
        <p class="muted">{mine ? texts.yours(site) : texts.addedBy(ownerName, site)}</p>
      </div>
      {#if room.can_control && !changing}
        <button onclick={() => (changing = true)}>{texts.change}</button>
      {/if}
    </div>
  {:else if room.can_control}
    <h1>{texts.choose}</h1>
  {:else}
    <div>
      <h1>{texts.none}</h1>
      <p class="muted">{texts.hostChooses(nameOf(room.host) ?? t().someoneGone)}</p>
    </div>
  {/if}

  {#if choosing}
    <div class="choose">
      <form class="field" onsubmit={open}>
        <Icon name="link" />
        <input
          bind:value={url}
          type="text"
          placeholder={texts.linkPlaceholder}
          aria-label={texts.link}
          autocomplete="off"
          spellcheck="false"
          {@attach (input) => input.focus()}
        />
        <button class="primary" disabled={!url.trim()}>{texts.open}</button>
      </form>
      <button class="file" onclick={share}><Icon name="file" /> {texts.chooseFile}</button>
      {#if media}
        <button class="link" onclick={() => (changing = false)}>{t().cancel}</button>
      {/if}
    </div>
  {/if}

  {#if media && !changing}
    {#if player.state.kind === 'needs_file' && media.kind === 'file'}
      <div class="state">
        {#if media.source}
          <p>{texts.offered(formatSize(media.size), owner)}</p>
          <div class="choices">
            <button onclick={() => attempt(useFile)}>{texts.chooseCopy}</button>
            <button
              class="primary"
              onclick={() => act({ type: 'receive' })}
              disabled={player.transfer.kind === 'starting'}
            >
              {texts.receive}
            </button>
          </div>
        {:else}
          <p>{texts.missing(formatSize(media.size), ownerName)}</p>
          <button class="primary" onclick={() => attempt(useFile)}>{texts.chooseCopy}</button>
        {/if}
        {#if player.transfer.kind === 'failed'}
          <p class="detail problem selectable">
            {texts.noConnection(ownerName, player.transfer.detail)}
          </p>
        {/if}
      </div>
    {:else if player.state.kind === 'closed'}
      <div class="state">
        <p>{texts.closed}</p>
        <button class="primary" onclick={() => act({ type: 'open_player' })}>{texts.reopen}</button>
      </div>
    {:else if player.state.kind === 'failed'}
      <div class="state">
        <p class="problem">{texts.failed}</p>
        <div class="choices">
          {#if media.kind === 'url'}
            <button onclick={refresh} disabled={refreshing}>
              {refreshing ? texts.updating : texts.updateAndRetry}
            </button>
          {/if}
          <button class="primary" onclick={() => act({ type: 'open_player' })}>
            {texts.retry}
          </button>
        </div>
        <p class="detail muted selectable">{player.state.detail}</p>
      </div>
    {:else if player.check?.result === 'different'}
      <div class="state">
        <p class="problem">{texts.different(owner)}</p>
        <button onclick={() => attempt(useFile)}>{texts.chooseAnother}</button>
      </div>
    {:else if player.check?.result === 'checking'}
      <p class="muted">{texts.checking(player.check.percent)}</p>
    {:else if player.check?.result === 'same' && room.media?.owner !== room.you}
      <p class="muted">{texts.same}</p>
    {/if}
    {#if media.kind === 'file' && (mine || player.transfer.kind === 'receiving')}
      <Transfer transfer={player.transfer} {room} onown={() => attempt(useFile)} />
    {/if}
  {/if}

  {#if failure}<p class="problem" role="alert">{describeFailure(failure)}</p>{/if}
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

  .title > div {
    flex: 1;
  }

  h1.bone {
    position: relative;
    width: min(22rem, 100%);
    height: 2rem;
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
