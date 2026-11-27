<script lang="ts">
  /** the Locus "L" mark, filled with the brand gold (or `color`) */
  let { size = 24, color = '' }: { size?: number; color?: string } = $props()
</script>
<span class="lm" style="width:{size}px;height:{size}px;{color ? 'background:' + color : ''}" aria-label="Locus" role="img"></span>
<style>
  .lm { display: inline-block; flex: none; background: #e4c17d;
    -webkit-mask: url('/locus-logo.png') center / contain no-repeat; mask: url('/locus-logo.png') center / contain no-repeat; }
</style>
