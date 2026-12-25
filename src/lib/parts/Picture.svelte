<script lang="ts">
  // A cover that fills its parent. One of another shape, such as the square of an album, is shown whole over its own blurred copy: cut, it would lose its title.
  const { src, onerror }: { src: string; onerror: () => void } = $props();
  let whole = $state(false);
  const measure = (img: HTMLImageElement) => (whole = Math.abs(Math.log((img.naturalWidth * img.clientHeight) / (img.naturalHeight * img.clientWidth))) > 0.2);
</script>

<span class:whole style:--img={whole ? `url(${JSON.stringify(src)})` : undefined}>
  <img {src} alt="" loading="lazy" decoding="async" onload={(e) => measure(e.currentTarget as HTMLImageElement)} {onerror} />
</span>

<style>
  span,img{display:block;width:100%;height:100%}
  span{position:relative;overflow:hidden}
  img{position:relative;object-fit:cover}
  .whole img{object-fit:contain}
  .whole::before{content:"";position:absolute;inset:-15%;background:var(--img) center/cover;filter:blur(14px) brightness(.55)}
</style>
