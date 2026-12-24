<script lang="ts" module>
  import { wide } from "$core/wide.svelte";

  export type RulesTab = "limits" | "sources" | "distractions" | "extras";
  const TABS: { id: RulesTab; label: string; href: string }[] = [
    { id: "limits", label: "Limits", href: "/rules" },
    { id: "sources", label: "Sources", href: "/rules/sources" },
    { id: "distractions", label: "Distractions", href: "/rules/distractions" },
    { id: "extras", label: "Extras", href: "/rules/extras" },
  ];
  /** The tab a path shows, or null for Rules pages that aren't tabs (editors, Protection). */
  export function tabOf(path: string): RulesTab | null {
    return TABS.find((t) => t.href === path.replace(/\/$/, ""))?.id ?? null;
  }
  /** Where to go to show a tab: its own page on the phone, and Rules itself
   *  on a wide screen, where every panel shares one page. A phone tab's page
   *  on a wide screen draws its panel alone for a frame and then moves on to
   *  Rules, which cuts short the slide an editor leaves by. */
  export function tabHref(id: RulesTab): string {
    return wide.on ? "/rules" : TABS.find((t) => t.id === id)!.href;
  }
  /** Where the tab `way` along from the one at `path` is (Left and Right on
   *  the phone), or null at either end or off the tabs. */
  export function tabBeside(path: string, way: 1 | -1): string | null {
    const at = TABS.findIndex((t) => t.id === tabOf(path));
    return at < 0 ? null : TABS[at + way]?.href ?? null;
  }
</script>

<script lang="ts">
  // The phone's Rules tabs, with the page-wide notices under them. The Rules
  // layout keeps this mounted from tab to tab, so the highlight fades across.
  import { goto } from "$app/navigation";
  import ZoomSwitch from "$core/components/ZoomSwitch.svelte";
  import RulesNotices from "./RulesNotices.svelte";
  import { NOTICES_IN_HEADER } from "../notices";

  let { active }: { active: RulesTab } = $props();
</script>

<ZoomSwitch size="large" label="Rules" options={TABS} value={active} onchange={(id) => goto(TABS.find((t) => t.id === id)!.href)} />
{#if NOTICES_IN_HEADER}<RulesNotices />{/if}
