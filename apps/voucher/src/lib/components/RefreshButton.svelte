<script lang="ts">
  // A square refresh button that sits beside a search field and matches its
  // height. It dims and ignores taps while `busy`.
  let { busy = false, label, onclick }: { busy?: boolean; label: string; onclick: () => void } = $props();
</script>

<button class="iconbtn refresh" aria-label={label} title={label} aria-busy={busy} disabled={busy} {onclick}>
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M20 12a8 8 0 1 1-2.34-5.66" /><path d="M20 4v5h-5" />
  </svg>
</button>

<style>
  .refresh { height: auto; align-self: stretch; }
</style>
