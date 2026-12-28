<script lang="ts">
  // What a sick Day can tear, as small slots: gray once torn, green while
  // left, and salmon for any past the most it allows. `line` keeps them on one
  // line, each narrower when there are many; without it they wrap.
  let { most, torn, line = false }: { most: number; torn: number; line?: boolean } = $props();
</script>

<span class="slots" class:line aria-hidden="true">{#each { length: Math.max(most, torn) }, i}<i class:torn={i < torn} class:over={i >= most}></i>{/each}</span>

<style>
  .slots { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 3px; min-width: 0; }
  i { width: 11px; height: 14px; border-radius: 3px; background: var(--voucher); transition: background-color var(--t-base); }
  .line { flex-wrap: nowrap; }
  .line i { flex: 0 1 11px; }
  i.torn { background: var(--line-strong); }
  i.over { background: var(--spend); }
</style>
