<script lang="ts">
  // One section of a blocklist or source group: its apps, sites, or services,
  // each with a switch (unless `switches` is off), and a remove button for
  // entries the user added. Removing takes two taps: the first turns the ✕
  // into a "Remove" button, which goes back after a few seconds untouched.
  import Switch from "$core/components/Switch.svelte";
  import AppIcon from "./AppIcon.svelte";
  import { entryNote } from "$core/blocklists";

  type Row = { key: string; name: string; note: string | null; on: boolean; added: boolean; waiting?: string | null };
  let { title, rows, empty, onadd, ontoggle, onremove, switches = true, icons = false }: {
    title: string; rows: Row[]; empty: string; switches?: boolean;
    /** Rows are apps keyed by package: show each app's icon. */
    icons?: boolean;
    onadd?: () => void; ontoggle?: (key: string, on: boolean) => void; onremove?: (key: string) => void;
  } = $props();

  let arming = $state<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  function arm(key: string) {
    arming = key;
    clearTimeout(timer);
    timer = setTimeout(() => (arming = null), 4000);
  }
  function confirmRemove(key: string) {
    arming = null;
    clearTimeout(timer);
    onremove?.(key);
  }
  $effect(() => () => clearTimeout(timer));
</script>

<div class="section">
  <div class="head">
    <span class="cap">{title} · {rows.length}</span>
    {#if onadd}
      <button class="btn small" aria-label="Add to {title}" onclick={onadd}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>Add
      </button>
    {/if}
  </div>
  {#if rows.length}
    <div class="card">
      {#each rows as r, i (r.key)}
        {@const note = icons ? entryNote(r.key, r.note) : r.note}
        <div class="row" class:first={i === 0}>
          {#if icons}<AppIcon pkg={r.key} label={r.name} size={30} />{/if}
          <span class="text">
            <span class="name">{r.name}</span>
            {#if r.waiting}<span class="sub warn">{r.waiting}</span>{:else if note}<span class="sub">{note}</span>{/if}
          </span>
          {#if r.added && onremove}
            {#if arming === r.key}
              <button class="btn small danger" onclick={() => confirmRemove(r.key)}>Remove</button>
            {:else}
              <button class="iconbtn small bare" aria-label="Remove {r.name}" onclick={() => arm(r.key)}>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18" /></svg>
              </button>
            {/if}
          {/if}
          {#if switches}<Switch on={r.on} label={r.name} onchange={(on) => ontoggle?.(r.key, on)} />{/if}
        </div>
      {/each}
    </div>
  {:else}
    <p class="empty box">{empty}</p>
  {/if}
</div>

<style>
  .section { display: flex; flex-direction: column; gap: 4px; }
  .head { display: flex; align-items: center; justify-content: space-between; height: 32px; }
  .card { border-radius: 16px; background: var(--surface); border: 1px solid var(--line); padding: 0 14px; }
  .row { display: flex; align-items: center; gap: 10px; min-height: 52px; border-top: 1px solid var(--divider); }
  .row.first { border-top: 0; }
  .text { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .name { font-size: 14px; font-weight: 500; }
  .sub { font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub.warn { color: var(--goal); }
</style>
