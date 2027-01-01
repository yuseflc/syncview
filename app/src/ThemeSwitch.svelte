<script lang="ts">
  import { MorphIcon } from 'morphicons/svelte';
  import { flushSync } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';

  import { t } from './language.svelte';
  import { choose, paint, reveal } from './theme';
  import type { Theme } from './types';

  let { theme = $bindable() }: { theme: Theme } = $props();

  // Trazados de Lucide, como los de Icon.svelte, en una sola línea para que uno se convierta en otro.
  const SUN =
    'M16 12a4 4 0 1 1-8 0a4 4 0 1 1 8 0M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41';
  const MOON =
    'M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401';

  const prefersDark = new MediaQuery('prefers-color-scheme: dark');
  const dark = $derived(theme === 'system' ? prefersDark.current : theme === 'dark');
  const label = $derived(dark ? t().theme.toLight : t().theme.toDark);

  let changing = false;

  async function change(event: MouseEvent & { currentTarget: Element }) {
    // De uno en uno: para saber el modo de Windows hay que soltar el que está puesto.
    if (changing) return;
    changing = true;
    const next = dark ? 'light' : 'dark';
    try {
      const finished = await reveal(event.currentTarget, () => {
        theme = next;
        paint(next);
        flushSync();
      });
      theme = await choose(next);
      await finished();
    } finally {
      changing = false;
    }
  }
</script>

<button class="icon glass" aria-label={label} title={label} onclick={change}>
  <MorphIcon icon={dark ? MOON : SUN} size={18} spring="smooth" reducedMotion="user" />
</button>
