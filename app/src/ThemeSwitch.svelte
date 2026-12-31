<script lang="ts">
  import Segmented from './Segmented.svelte';
  import { choose } from './theme';
  import type { Theme } from './types';

  let { theme = $bindable() }: { theme: Theme } = $props();

  function change(next: Theme) {
    theme = next;
    void choose(next);
  }
</script>

<Segmented
  label="Aspecto"
  value={theme}
  options={[
    { value: 'light', text: 'Claro', icon: 'sun' },
    { value: 'system', text: 'Como Windows', icon: 'monitor' },
    { value: 'dark', text: 'Oscuro', icon: 'moon' },
  ]}
  onchange={change}
/>
