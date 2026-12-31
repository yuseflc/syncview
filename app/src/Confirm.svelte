<script lang="ts">
  import type { Snippet } from 'svelte';

  import { t } from './language.svelte';

  interface Props {
    title: string;
    accept: string;
    onaccept: () => void;
    oncancel: () => void;
    children: Snippet;
  }

  const { title, accept, onaccept, oncancel, children }: Props = $props();

  const open = (dialog: HTMLDialogElement) => dialog.showModal();
</script>

<dialog class="glass" aria-labelledby="question" {@attach open} onclose={oncancel}>
  <h2 id="question">{title}</h2>
  {@render children()}
  <div class="answers">
    <button onclick={oncancel}>{t().cancel}</button>
    <button class="primary" onclick={onaccept}>{accept}</button>
  </div>
</dialog>

<style>
  dialog {
    line-height: 1.5;
  }

  dialog :global(p) {
    margin-top: 0.75rem;
    color: var(--soft);
  }

  dialog :global(strong) {
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  .answers {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1.5rem;
  }
</style>
