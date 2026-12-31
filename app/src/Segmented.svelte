<script lang="ts" generics="Value extends string">
  import Icon, { type IconName } from './Icon.svelte';

  interface Props {
    label: string;
    value: Value;
    /** Un icono o unas siglas (`short`) ocupan el sitio del texto, que se lee al señalarlos. */
    options: { value: Value; text: string; icon?: IconName; short?: string }[];
    onchange: (value: Value) => void;
  }

  const { label, value, options, onchange }: Props = $props();
  const id = $props.id();

  const chosen = $derived(options.findIndex((option) => option.value === value));
</script>

<!-- Son botones de opción de verdad: las flechas y los lectores de pantalla funcionan solos. -->
<div
  class="segmented"
  role="radiogroup"
  aria-label={label}
  style:--count={options.length}
  style:--chosen={chosen}
>
  <span class="thumb"></span>
  {#each options as option (option.value)}
    <label title={option.icon || option.short ? option.text : undefined}>
      <input
        type="radio"
        name={id}
        value={option.value}
        checked={option.value === value}
        onchange={() => onchange(option.value)}
      />
      {#if option.icon}
        <Icon name={option.icon} size={15} />
        <span class="hidden">{option.text}</span>
      {:else if option.short}
        <span aria-hidden="true">{option.short}</span>
        <span class="hidden">{option.text}</span>
      {:else}
        <span>{option.text}</span>
      {/if}
    </label>
  {/each}
</div>

<style>
  .segmented {
    position: relative;
    display: inline-grid;
    grid-template-columns: repeat(var(--count), 1fr);
    padding: 3px;
    border-radius: 999px;
    background: var(--wash);
  }

  /* La pieza que se desliza hasta la opción elegida. */
  .thumb {
    position: absolute;
    inset-block: 3px;
    left: 3px;
    width: calc((100% - 6px) / var(--count));
    border-radius: 999px;
    background: var(--ink);
    transform: translateX(calc(var(--chosen) * 100%));
    transition: transform 0.28s cubic-bezier(0.3, 1.2, 0.4, 1);
  }

  label {
    position: relative;
    display: grid;
    place-items: center;
    min-width: 2rem;
    height: 1.75rem;
    padding: 0 0.5rem;
    border-radius: 999px;
    color: var(--soft);
    font-size: 0.875rem;
    font-weight: 500;
    white-space: nowrap;
    transition: color 0.2s;
  }

  label:hover {
    color: var(--ink);
  }

  label:has(:checked) {
    color: var(--paper);
  }

  label:has(:focus-visible) {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }

  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
  }
</style>
