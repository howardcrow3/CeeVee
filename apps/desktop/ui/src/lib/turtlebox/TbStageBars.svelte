<!-- Turtlebox setup stage bars (docs/ONBOARDING.md): one bar per stage across the top of setup.
     Past stages are full and green, the stage under way fills as its steps go by.
     Svelte 5. Copy with tb-setup.js; styles in css/setup.css. -->
<script lang="ts">
  import { stageBar, type SetupStage } from './tb-setup.js';

  let {
    stages,
    current,
    done = false,
    currentFill = 0.05,
    label = 'Setup stages',
  }: {
    stages: SetupStage[];
    /** The stage under way. */
    current: number;
    /** Setup finished or skipped: each bar shows how much of its stage is answered. */
    done?: boolean;
    /** How full the stage under way is, 0 to 1 (stageFill in tb-setup.js). */
    currentFill?: number;
    label?: string;
  } = $props();
</script>

<ol class="tb-setup-bars" aria-label={label} style={`--tb-stages: ${stages.length}`}>
  {#each stages as s (s.n)}
    {@const b = stageBar(s, { current, done, currentFill })}
    <li class:on={b.on} class:past={b.past} aria-current={b.on ? 'step' : undefined}>
      <span class="tb-setup-bar" style={`--fill: ${Math.round(b.fill * 100)}%`} aria-hidden="true"></span>
      <span class="tb-setup-bl">{s.n} · {s.title}<span class="tb-setup-sr">{b.past ? ', done' : b.on ? ', under way' : ''}</span></span>
    </li>
  {/each}
</ol>
