<!-- Turtlebox setup step dots (docs/ONBOARDING.md): where the person is in a stage's steps.
     Svelte 5. Styles in css/setup.css. Shows nothing for a one-step stage. -->
<script lang="ts">
  let { count, at }: { count: number; /** The step showing, from 0. */ at: number } = $props();
</script>

{#if count > 1}
  <span class="tb-setup-dots" aria-label={`Step ${at + 1} of ${count}`}>
    {#each { length: count } as _, i (i)}<span class:past={i < at} class:on={i === at}></span>{/each}
  </span>
{/if}
