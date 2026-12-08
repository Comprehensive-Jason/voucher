<script lang="ts">
  // Every keyboard shortcut, from Extras > Keyboard shortcuts or ?. The list
  // is $lib/shortcuts' KEYS, for the layout on screen. On Windows it ends
  // with the one shortcut that works from any program, Open Voucher: off
  // until switched on, and Change records new keys.
  import Sheet from "$core/components/Sheet.svelte";
  import Switch from "$core/components/Switch.svelte";
  import { wide } from "$core/wide.svelte";
  import { canOpenFromAnywhere, KEYS, keyLabels, openShortcut, recorded, setOpenShortcut, type OpenShortcut } from "$lib/shortcuts.svelte";

  let { onclose }: { onclose: () => void } = $props();
  const id = "shortcuts-sheet";
  const layout = $derived(wide.on ? "wide" : "narrow");
  const groups = $derived(KEYS.map((g) => ({ ...g, rows: g.rows.filter((r) => !r.only || r.only === layout) })));

  let open = $state<OpenShortcut | null>(null);
  let recording = $state(false);
  let busy = $state(false);
  let problem = $state<string | null>(null);
  $effect(() => { if (canOpenFromAnywhere) openShortcut().then((s) => { open = s; problem = s.error; }).catch((e) => (problem = String(e))); });

  async function change(keys: string, on: boolean) {
    busy = true;
    try { open = await setOpenShortcut(keys, on); problem = null; }
    catch (e) { problem = String(e).replace(/^Error: /, ""); }
    busy = false;
  }

  /** While recording, every key is the recorder's: Escape stops it without
   *  closing the sheet, and the first key with Ctrl or Alt is the new shortcut. */
  function record(e: KeyboardEvent) {
    if (!recording) return;
    if (e.key === "Tab") { recording = false; return; }
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") { recording = false; return; }
    const keys = recorded(e);
    if (!keys || !open) return;
    // Without Ctrl or Alt it would take that key from every program: keep listening.
    if (!e.ctrlKey && !e.altKey) return;
    recording = false;
    change(keys, true);
  }
</script>

{#snippet combo(keys: string[])}<span class="combo">{#each keys as k (k)}<kbd class="mono">{k}</kbd>{/each}</span>{/snippet}

<Sheet {onclose} label={id}>
  <h2 {id}>Keyboard shortcuts</h2>
  {#each groups as g (g.title)}
    <section>
      <div class="cap">{g.title}</div>
      <div class="rows">
        {#each g.rows as r (r.what)}
          <div class="row">
            <span class="what">{r.what}</span>
            <span class="keys">{#each r.keys as k, i (i)}{#if i}<span class="or">or</span>{/if}{@render combo(k)}{/each}</span>
          </div>
        {/each}
      </div>
    </section>
  {/each}
  {#if canOpenFromAnywhere && open}
    <section>
      <div class="cap">Anywhere on this PC</div>
      <div class="rows">
        <div class="row anywhere">
          <span class="text">
            <span class="what">Open Voucher</span>
            <span class="sub">Brings its window up from any program, or from the tray</span>
          </span>
          <Switch on={open.on} label="Open Voucher from anywhere" onchange={(on) => open && change(open.keys, on)} />
        </div>
        <div class="row">
          <span class="text">
            <span class="what">Keys</span>
            {#if recording}<span class="sub">With Ctrl or Alt · Esc stops</span>{/if}
          </span>
          <button class="btn small recorder" class:recording disabled={busy} aria-label="Change the keys"
            onclick={() => { recording = !recording; problem = null; }} onkeydown={record} onblur={() => (recording = false)}>
            {#if recording}Press the new keys{:else}{@render combo(keyLabels(open.keys))}{/if}
          </button>
        </div>
        {#if problem}<div class="error" role="alert">{problem}</div>{/if}
      </div>
    </section>
  {/if}
</Sheet>

<style>
  section { display: flex; flex-direction: column; gap: 8px; }
  .rows { display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 14px; background: var(--ground); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 40px; padding: 6px 14px; }
  .row + .row { border-top: 1px solid var(--line); }
  .what { font-size: 14px; font-weight: 700; }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .sub { font-size: 12px; color: var(--muted); line-height: 1.35; }
  .anywhere { padding: 10px 14px; }
  .keys { flex: none; display: flex; align-items: center; gap: 6px; }
  .or { font-size: 12px; color: var(--muted); }
  .combo { display: inline-flex; gap: 4px; }
  kbd { min-width: 26px; height: 26px; padding: 0 7px; display: inline-flex; align-items: center; justify-content: center; border-radius: 7px; border: 1px solid var(--line-strong); border-bottom-width: 2px; background: var(--raised); color: var(--ink); font-size: 12px; font-weight: 600; }
  .recorder { min-width: 160px; }
  .recorder.recording { border-color: var(--voucher); color: var(--voucher); }
  .recorder .combo kbd { height: 22px; min-width: 22px; }
  .error { padding: 0 14px 10px; font-size: 13px; color: var(--danger-text); line-height: 1.4; }
</style>
