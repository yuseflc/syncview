<script lang="ts">
  import { t } from './language.svelte';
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
  label={t().theme.label}
  value={theme}
  options={[
    { value: 'light', text: t().theme.light, icon: 'sun' },
    { value: 'system', text: t().theme.system, icon: 'monitor' },
    { value: 'dark', text: t().theme.dark, icon: 'moon' },
  ]}
  onchange={change}
/>
