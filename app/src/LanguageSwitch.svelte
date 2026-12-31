<script lang="ts">
  import { choose, language, t } from './language.svelte';
  import Segmented from './Segmented.svelte';

  /** `short` deja solo las siglas, para donde no caben los nombres. */
  const { short = false }: { short?: boolean } = $props();
</script>

<!-- Cada idioma se llama a sí mismo, para que lo encuentre quien no entiende el otro. -->
<Segmented
  label={t().language}
  value={language()}
  options={[
    { value: 'en', text: 'English', short: short ? 'EN' : undefined },
    { value: 'es', text: 'Español', short: short ? 'ES' : undefined },
  ]}
  onchange={(next) => void choose(next)}
/>
