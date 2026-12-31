<script lang="ts">
  import { findUpdate, installUpdate, openLog, setServer } from './api';
  import Face from './Face.svelte';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';
  import { describeFailure } from './texts';
  import ThemeSwitch from './ThemeSwitch.svelte';
  import type { Theme } from './types';

  interface Props {
    name: string;
    server: string;
    invitation: string;
    theme: Theme;
    problem: string | null;
    entering: boolean;
    /** El servidor tarda en contestar porque estaba dormido. */
    waking: boolean;
    oncreate: () => void;
    onjoin: () => void;
    oncancel: () => void;
  }

  let {
    name = $bindable(),
    server = $bindable(),
    invitation = $bindable(),
    theme = $bindable(),
    problem,
    entering,
    waking,
    oncreate,
    onjoin,
    oncancel,
  }: Props = $props();

  let nameInput = $state<HTMLInputElement>();
  let editing = $state(false);
  let draft = $state('');
  let serverProblem = $state<string | null>(null);

  let newVersion = $state<string | null>(null);
  let installing = $state(false);
  let updateProblem = $state<string | null>(null);

  let you = $state<HTMLElement>();
  /** Tu cara sigue al ratón. */
  let look = $state<[number, number]>([0, 0]);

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
    updateProblem = null;
    try {
      await installUpdate();
    } catch (error) {
      updateProblem = describeFailure(error);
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
    serverProblem = null;
    editing = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    try {
      server = await setServer(draft);
      editing = false;
    } catch (error) {
      serverProblem = describeFailure(error);
    }
  }
</script>

<svelte:window onpointermove={follow} />

<div class="home">
  <header>
    <Logo size={34} busy={entering} />
    <h1>SyncView</h1>
    <span class="switch glass"><ThemeSwitch bind:theme /></span>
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
      <span class="hidden">Tu nombre</span>
      <input
        bind:this={nameInput}
        bind:value={name}
        maxlength="24"
        placeholder="¿Cómo te llamas?"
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
        Crear sala
      </button>
      <span class="muted">o</span>
      <form class="field glass" onsubmit={join}>
        <input
          bind:value={invitation}
          placeholder="Código o enlace"
          aria-label="Código o enlace que te han pasado"
          autocomplete="off"
          spellcheck="false"
          disabled={entering}
        />
        <button class={{ primary: !!invitation }} disabled={entering || !invitation.trim()}>
          Entrar <Icon name="arrow-right" size={16} />
        </button>
      </form>
    </div>

    <p class="status" role="status">
      {#if entering}
        <span class="shimmer">
          {waking ? 'Despertando el servidor…' : 'Conectando con el servidor…'}
        </span>
        <button class="link" onclick={oncancel}>Cancelar</button>
      {:else if problem}
        <span class="problem selectable">{problem}</span>
      {:else if installing}
        <span class="shimmer">Descargando la versión {newVersion}. La app se cerrará y volverá a abrirse…</span>
      {:else if newVersion}
        Hay una versión nueva, la {newVersion}.
        <button class="link" onclick={install}>Actualizar</button>
        {#if updateProblem}<span class="problem selectable">{updateProblem}</span>{/if}
      {/if}
    </p>
  </main>

  <footer>
    {#if editing}
      <form class="field server glass" onsubmit={save}>
        <input
          bind:value={draft}
          aria-label="Dirección del servidor"
          autocomplete="off"
          spellcheck="false"
          {@attach (input) => input.focus()}
        />
        <button class="primary">Guardar</button>
        <button type="button" onclick={() => (editing = false)}>Cancelar</button>
      </form>
      {#if serverProblem}<p class="problem">{serverProblem}</p>{/if}
    {:else}
      <span class="muted">Servidor: {server}</span>
      <button class="link" onclick={edit} disabled={entering}>Cambiar</button>
      <button class="link log" onclick={openLog}>Registro de errores</button>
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
  }

  header h1 {
    margin-right: auto;
    font-size: 1.25rem;
  }

  .switch {
    display: grid;
    border-radius: 999px;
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
      width 0.25s ease-out,
      background 0.25s;
  }

  .name:focus-within::after {
    width: 100%;
    background: var(--ink);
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

  .server {
    width: min(30rem, 100%);
  }
</style>
