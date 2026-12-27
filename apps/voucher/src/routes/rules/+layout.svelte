<script lang="ts">
  // Rules on the phone: the title and the four tabs (Limits, Sources,
  // Distractions, Extras) over whichever panel is open. They live here rather
  // than in each tab's page so they stay mounted, and the tab highlight fades
  // from one to the next. Editors, Protection, and the preview are pages of
  // their own; the tablet shows every panel at once (rules/+page.svelte).
  import type { Snippet } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import RulesTabs, { tabOf } from "$lib/components/RulesTabs.svelte";
  import { wide } from "$core/wide.svelte";

  let { children }: { children: Snippet } = $props();
  const here = $derived(tabOf(page.url.pathname));
  const tab = $derived(wide.on ? null : here);
  // On a wide screen every panel shares one page, Limits' own.
  $effect(() => { if (wide.on && here && here !== "limits") goto("/rules", { replaceState: true }); });
</script>

{#if tab}
  <main>
    <PageHeader title="Rules" />
    <RulesTabs active={tab} />
    {@render children()}
  </main>
{:else}
  {@render children()}
{/if}

<style>
  main { padding: 0 20px 12px; display: flex; flex-direction: column; gap: 12px; }
</style>
