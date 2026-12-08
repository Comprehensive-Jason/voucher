<script lang="ts">
  // An app's own icon, or a lettered tile until (or unless) the device has
  // one. Game entries ("category:") get a controller.
  import { icons, wantIcon } from "../icons.svelte";
  import { tileTint } from "$core/palette";
  let { pkg, label, size = 32 }: { pkg: string; label: string; size?: number } = $props();
  $effect(() => wantIcon(pkg));
  const src = $derived(icons[pkg]);
  const tint = $derived(tileTint(pkg));
</script>

{#if pkg.startsWith("category:")}
  <span class="games" style="width: {size}px; height: {size}px" aria-hidden="true"><svg width={Math.round(size / 2)} height={Math.round(size / 2)} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="6" width="20" height="12" rx="6" /><path d="M7 10v4M5 12h4" /><circle cx="16" cy="11" r=".6" fill="currentColor" /><circle cx="18" cy="13" r=".6" fill="currentColor" /></svg></span>
{:else if src}
  <img {src} alt="" width={size} height={size} style="width: {size}px; height: {size}px" />
{:else}
  <span class="letter" style="width: {size}px; height: {size}px; background: {tint}; font-size: {Math.round(size * 0.42)}px" aria-hidden="true">{label.trim().charAt(0).toUpperCase()}</span>
{/if}

<style>
  img { flex: none; border-radius: 22%; }
  /* Not `.tile`, the shared card shell, whose padding would squeeze the letter. */
  .games { flex: none; border-radius: 22%; display: grid; place-items: center; background: var(--line); color: var(--ink); }
  .letter { flex: none; border-radius: 22%; display: grid; place-items: center; color: var(--ink); font-weight: 700; opacity: .85; }
</style>
