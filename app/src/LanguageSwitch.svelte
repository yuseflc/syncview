<script lang="ts">
  import Icon from './Icon.svelte';
  import { choose, language, t } from './language.svelte';
  import type { Language } from './types';

  /** Cada idioma se llama a sí mismo, para que lo encuentre quien no entiende el otro. */
  const LANGUAGES: { value: Language; name: string }[] = [
    { value: 'en', name: 'English' },
    { value: 'es', name: 'Español' },
  ];

  const id = $props.id();
  let menu = $state<HTMLElement>();
  let open = $state(false);

  const items = () => [...(menu?.querySelectorAll('button') ?? [])];

  function ontoggle(event: ToggleEvent) {
    open = event.newState === 'open';
    if (open) items()[LANGUAGES.findIndex(({ value }) => value === language())]?.focus();
  }

  function pick(value: Language) {
    menu?.hidePopover();
    void choose(value);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Tab') menu?.hidePopover();
    const all = items();
    const current = all.indexOf(event.target as HTMLButtonElement);
    const targets: Record<string, number> = {
      ArrowDown: current + 1,
      ArrowUp: current - 1,
      Home: 0,
      End: -1,
    };
    const target = targets[event.key];
    if (target === undefined) return;
    // En la sala, las flechas también saltan en el vídeo.
    event.stopPropagation();
    event.preventDefault();
    all.at(target % all.length)?.focus();
  }
</script>

<!-- El navegador lo pone por encima de todo, así que nada lo recorta, y lo cierra con Esc o al
     pulsar fuera. -->
<button
  class="icon glass"
  popovertarget={id}
  aria-haspopup="menu"
  aria-expanded={open}
  aria-label={t().language}
  title={t().language}
>
  <Icon name="globe" />
</button>
<div
  {id}
  class="menu glass"
  popover="auto"
  data-tauri-drag-region="false"
  role="menu"
  tabindex="-1"
  aria-label={t().language}
  bind:this={menu}
  {ontoggle}
  {onkeydown}
>
  {#each LANGUAGES as { value, name } (value)}
    <button
      role="menuitemradio"
      aria-checked={value === language()}
      lang={value}
      tabindex="-1"
      onclick={() => pick(value)}
    >
      {name}
    </button>
  {/each}
</div>

<style>
  .icon {
    anchor-name: --language;
  }

  .menu {
    position-anchor: --language;
    position-area: bottom span-left;
    min-width: 10rem;
    margin: 0.5rem 0 0;
    padding: 0.375rem;
    border: 0;
    border-radius: 22px;
    outline: 0;
    color: inherit;
    transform-origin: top right;
    transition:
      opacity 0.15s,
      scale 0.2s cubic-bezier(0.3, 1.3, 0.4, 1),
      overlay 0.2s allow-discrete,
      display 0.2s allow-discrete;
  }

  .menu:not(:popover-open) {
    scale: 0.94;
    opacity: 0;
  }

  @starting-style {
    .menu:popover-open {
      scale: 0.94;
      opacity: 0;
    }
  }

  .menu button {
    display: flex;
    justify-content: flex-start;
    width: 100%;
    padding: 0 0.75rem;
    border-radius: 16px;
    background: none;
    font-weight: 500;
  }

  .menu button:hover,
  .menu button:focus-visible {
    background: var(--wash);
    outline-offset: -2px;
  }

  /* El elegido, como en Segmented.svelte. */
  .menu button[aria-checked='true'] {
    background: var(--ink);
    color: var(--paper);
    font-weight: 600;
  }

  .menu button[aria-checked='true']:focus-visible {
    outline-color: var(--paper);
    outline-offset: -4px;
  }

  .menu button + button {
    margin-top: 0.25rem;
  }
</style>
