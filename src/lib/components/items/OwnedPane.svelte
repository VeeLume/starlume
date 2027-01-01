<script lang="ts">
  // The picked thing of My Items' pages beside its list: its figures, its
  // sections and where else it leads.
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import OreCube from "$lib/components/OreCube.svelte";
  import OwnedLine from "./OwnedLine.svelte";
  import QualityBars from "./QualityBars.svelte";
  import type { LinkView, PaneView } from "./view";

  let { view, back = undefined }: { view: PaneView; back?: { label: string; press: () => void } } = $props();

  const FIRST = 9;
  /** The sections shown whole. */
  let whole = $state<string[]>([]);
  $effect.pre(() => {
    void view.key;
    whole = [];
  });
</script>

{#snippet sub()}<span class="sub">{#each view.sub as s, i (i)}<span>{s}</span>{/each}</span>{/snippet}
{#snippet ore()}{#if view.ore}<OreCube hue={view.ore.hue} gem={view.ore.gem} size={view.ore.gem ? 27 : 44} />{/if}{/snippet}
{#snippet bars()}{#if view.qualities}<QualityBars hue={view.ore?.hue ?? view.hue} bars={view.qualities} />{/if}{/snippet}

{#snippet link(l: LinkView)}
  {#if l.off}<span class="off" data-tip={l.off}>{l.label}</span>
  {:else if l.href}<a class="link" href={l.href}>{l.label}</a>
  {:else}<button type="button" class="link" onclick={l.press}>{l.label}</button>{/if}
{/snippet}

<DetailPane label={view.title} title={view.title} {sub} icon={view.icon} mark={view.ore ? ore : undefined} hue={view.hue} figures={view.figures} top={view.qualities ? bars : undefined} of={view.key} {back}>
  {#each view.sections as s (s.title)}
    {@const cut = whole.includes(s.title) || s.lines.length <= FIRST + 1 ? s.lines.length : FIRST}
    <section>
      <h3>{s.title}{#if s.sum}<span>{s.sum}</span>{/if}</h3>
      {#each s.lines.slice(0, cut) as line, i (i)}<OwnedLine {line} />{/each}
      {#if cut < s.lines.length}<button type="button" class="link rest" onclick={() => (whole = [...whole, s.title])}>Show all {s.lines.length}</button>{/if}
      {#if s.link}<p>{@render link(s.link)}</p>{/if}
    </section>
  {/each}
  {#if view.links.length}<section class="links">{#each view.links as l (l.label)}{@render link(l)}{/each}</section>{/if}
</DetailPane>

<style>
  .sub > span {
    display: inline-block;
    margin-right: 14px;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 20px;
  }
  .rest {
    display: inline-block;
    padding-top: 6px;
  }
  p {
    margin: 6px 0 0;
  }
  a {
    text-decoration: none;
  }
  .off {
    color: var(--text-faint);
  }
</style>
