<script lang="ts">
  // What a sick Day can tear, as small slots: gray once torn, green while
  // left, and salmon for any past the most it allows.
  let { most, torn }: { most: number; torn: number } = $props();
</script>

<span class="slots" aria-hidden="true">{#each { length: Math.max(most, torn) }, i}<i class:torn={i < torn} class:over={i >= most}></i>{/each}</span>

<style>
  .slots { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 3px; min-width: 0; }
  i { width: 11px; height: 14px; border-radius: 3px; background: var(--voucher); transition: background-color var(--t-base); }
  i.torn { background: var(--line-strong); }
  i.over { background: var(--spend); }
</style>
