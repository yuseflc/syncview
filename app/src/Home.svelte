<script lang="ts">
  import { findUpdate, installUpdate, openLog, setServer } from './api';
  import Face from './Face.svelte';
  import Icon from './Icon.svelte';
  import { t } from './language.svelte';
  import LanguageSwitch from './LanguageSwitch.svelte';
  import Logo from './Logo.svelte';
  import { describeFailure } from './texts';
  import ThemeSwitch from './ThemeSwitch.svelte';
  import type { Theme } from './types';
  import WindowButtons from './WindowButtons.svelte';

  interface Props {
    name: string;
    server: string;
    invitation: string;
    theme: Theme;
    problem: string | null;
    entering: boolean;
    oncreate: () => void;
    onjoin: () => void;
  }

  let {
    name = $bindable(),
    server = $bindable(),
    invitation = $bindable(),
    theme = $bindable(),
    problem,
    entering,
    oncreate,
    onjoin,
  }: Props = $props();

  let nameInput = $state<HTMLInputElement>();
  let editing = $state(false);
  let draft = $state('');
  let serverFailure = $state.raw<unknown>(null);

  let newVersion = $state<string | null>(null);
  let installing = $state(false);
  let updateFailure = $state.raw<unknown>(null);

  let you = $state<HTMLElement>();
  /** Tu cara sigue al ratón. */
  let look = $state<[number, number]>([0, 0]);

  const texts = $derived(t().home);

  void findUpdate().then((version) => (newVersion = version));

  function follow(event: PointerEvent) {
    if (!you) return;
    const box = you.getBoundingClientRect();
    const x = event.clientX - (box.left + box.width / 2);
    const y = event.clientY - (box.top + box.height / 2);
    const reach = Math.max(Math.hypot(x, y), 160);
    look = [x / reach, y / reach];
  }

  async function install() {
    installing = true;
    updateFailure = null;
    try {
      await installUpdate();
    } catch (error) {
      updateFailure = error;
    }
    installing = false;
  }

  function withName(action: () => void) {
    if (name.trim()) action();
    else nameInput?.focus();
  }

  function join(event: SubmitEvent) {
    event.preventDefault();
    withName(onjoin);
  }

  function edit() {
    draft = server;
    serverFailure = null;
    editing = true;
  }

  function focusAtEnd(input: HTMLInputElement) {
    input.focus();
    input.setSelectionRange(input.value.length, input.value.length);
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    try {
      server = await setServer(draft);
      editing = false;
    } catch (error) {
      serverFailure = error;
    }
  }
</script>

<svelte:window onpointermove={follow} />

<div class="home">
  <header data-tauri-drag-region="deep">
    <Logo size={34} busy={entering} />
    <h1>SyncView</h1>
    <LanguageSwitch />
    <ThemeSwitch bind:theme />
    <WindowButtons />
  </header>

  <main>
    <!-- La fila: tú en medio y, a los lados, los sitios de quienes vengan. -->
    <div class="row" aria-hidden="true">
      <span class="seat glass"></span>
      <span class="seat near glass"></span>
      <div class="you" bind:this={you}>
        <Face {name} size={148} {look} mood={entering ? 'waiting' : 'calm'} />
      </div>
      <span class="seat near glass"></span>
      <span class="seat glass"></span>
    </div>

    <label class="name">
      <span class="hidden">{texts.name}</span>
      <input
        bind:this={nameInput}
        bind:value={name}
        maxlength="24"
        placeholder={texts.namePlaceholder}
        autocomplete="off"
        spellcheck="false"
        disabled={entering}
      />
    </label>

    <div class="ways">
      <button
        class={['create', { primary: !invitation }]}
        disabled={entering}
        onclick={() => withName(oncreate)}
      >
        {texts.create}
      </button>
      <span class="muted">{texts.or}</span>
      <form class="field glass" onsubmit={join}>
        <input
          bind:value={invitation}
          placeholder={texts.invitationPlaceholder}
          aria-label={texts.invitation}
          autocomplete="off"
          spellcheck="false"
          disabled={entering}
        />
        <button class={{ primary: !!invitation }} disabled={entering || !invitation.trim()}>
          {texts.join} <Icon name="arrow-right" size={16} />
        </button>
      </form>
    </div>

    <p class="status" role="status">
      {#if entering}
        <span class="shimmer">{texts.connecting}</span>
      {:else if problem}
        <span class="problem selectable">{problem}</span>
      {:else if newVersion && installing}
        <span class="shimmer">{texts.installing(newVersion)}</span>
      {:else if newVersion}
        {texts.newVersion(newVersion)}
        <button class="link" onclick={install}>{texts.update}</button>
        {#if updateFailure}
          <span class="problem selectable">{describeFailure(updateFailure)}</span>
        {/if}
      {/if}
    </p>
  </main>

  <footer>
    <span class="muted">{texts.server}</span>
    {#if editing}
      <form class="server" onsubmit={save}>
        <input
          bind:value={draft}
          aria-label={texts.serverAddress}
          autocomplete="off"
          spellcheck="false"
          onkeydown={(event) => event.key === 'Escape' && (editing = false)}
          {@attach focusAtEnd}
        />
        <button class="link">{texts.save}</button>
        <button class="link" type="button" onclick={() => (editing = false)}>{t().cancel}</button>
      </form>
    {:else}
      <span class="address muted">{server}</span>
      <button class="link" onclick={edit} disabled={entering}>{texts.change}</button>
    {/if}
    <button class="link log" onclick={openLog}>{texts.log}</button>
    {#if editing && serverFailure}
      <p class="problem" role="alert">{describeFailure(serverFailure)}</p>
    {/if}
  </footer>
</div>

<style>
  .home {
    display: grid;
    grid-template-rows: auto 1fr auto;
    height: 100%;
    padding: 1.25rem 1.75rem;
    overflow: auto;
  }

  header {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    /* Llega hasta los bordes, para poder arrastrar la ventana desde ellos. */
    margin: -1.25rem -1.75rem 0;
    padding: 1.25rem 1.75rem 0;
  }

  header h1 {
    margin-right: auto;
    font-size: 1.25rem;
  }

  main {
    display: grid;
    align-content: center;
    justify-items: center;
    padding: 1.5rem 0;
  }

  .row {
    display: flex;
    align-items: end;
    justify-content: center;
    gap: 1.5rem;
  }

  .you {
    display: grid;
  }

  .seat {
    width: 72px;
    height: 72px;
    margin-bottom: 14px;
    border-radius: 50%;
  }

  .seat.near {
    width: 96px;
    height: 96px;
  }

  .name {
    position: relative;
    width: min(30rem, 100%);
    margin-top: 0.5rem;
  }

  .name input {
    width: 100%;
    padding: 0.25rem 0;
    border: 0;
    outline: 0;
    background: none;
    font-size: 2.5rem;
    font-weight: 700;
    letter-spacing: -0.03em;
    text-align: center;
    user-select: text;
  }

  .name input::placeholder {
    color: var(--line);
  }

  .name::after {
    content: '';
    position: absolute;
    bottom: 0;
    left: 50%;
    width: 3rem;
    height: 3px;
    border-radius: 2px;
    background: var(--line);
    translate: -50% 0;
    transition:
      width 0.35s cubic-bezier(0.2, 0.9, 0.3, 1),
      background 0.25s;
  }

  .name:focus-within::after {
    width: 9rem;
    background: light-dark(rgb(0 0 0 / 0.36), rgb(255 255 255 / 0.42));
  }

  .ways {
    display: flex;
    align-items: center;
    gap: 1rem;
    margin-top: 2.25rem;
  }

  .create {
    height: 3rem;
    padding: 0 1.75rem;
    font-size: 1rem;
  }

  .ways .field {
    width: 19rem;
  }

  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: center;
    gap: 0 0.75rem;
    min-height: 3rem;
    margin-top: 1.5rem;
    max-width: 36rem;
    text-align: center;
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.75rem;
    min-height: 3rem;
    font-size: 0.875rem;
  }

  .log {
    margin-left: auto;
  }

  /* Se escribe en el mismo sitio en el que se lee. */
  .address,
  .server {
    margin-left: -0.5rem;
  }

  .server {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    min-width: 0;
  }

  .server input {
    field-sizing: content;
    min-width: 8rem;
    max-width: 24rem;
    padding: 0;
    border: 0;
    outline: 0;
    background: none;
    box-shadow: 0 2px var(--ink);
    user-select: text;
  }

  footer .problem {
    flex-basis: 100%;
  }
</style>
