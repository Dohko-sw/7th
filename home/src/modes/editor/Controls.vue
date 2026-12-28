<script setup lang="ts">
// Once: what the hands do in the editor.
import { controls } from '@/store'
</script>

<template>
  <section class="card" data-own>
    <header>
      <h2>Les commandes</h2>
      <p class="soft">Les quatre à retenir pour dessiner.</p>
    </header>
    <ul>
      <li>
        <svg viewBox="0 0 48 48"><path class="lit" d="M25 5c8 0 13 6 13 13v2H25z" /><rect x="10" y="5" width="28" height="38" rx="14" /><path d="M10 20h28M24 5v15" /></svg>
        <span><b>Clic droit maintenu</b>tourner la vue</span>
      </li>
      <li>
        <svg viewBox="0 0 48 48"><rect x="10" y="5" width="28" height="38" rx="14" /><rect class="lit" x="20.5" y="11" width="7" height="12" rx="3.5" /></svg>
        <span><b>Molette</b>zoomer</span>
      </li>
      <li>
        <span class="keys"><kbd>Z</kbd><kbd>Q</kbd><kbd>S</kbd><kbd>D</kbd></span>
        <span><b>Z Q S D</b>se déplacer</span>
      </li>
      <li>
        <kbd class="one">R</kbd>
        <span><b>R</b>tourner le meuble</span>
      </li>
    </ul>
    <button class="button main" @click="controls.learn()">J'ai compris</button>
  </section>
</template>

<style scoped>
.card {
  position: absolute;
  left: 50%;
  bottom: calc(var(--shelf) + 6.75rem);
  translate: -50% 0;
  width: 27rem;
  padding: 1.5rem;
  border-radius: 1.25rem;
  background: var(--panel);
}
header p {
  margin-top: 0.125rem;
}
ul {
  display: grid;
  gap: 0.875rem;
  margin: 1.25rem 0 1.5rem;
}
li {
  display: grid;
  grid-template-columns: 5rem 1fr;
  align-items: center;
  justify-items: start;
}
li > :first-child {
  justify-self: center;
}
b {
  display: block;
  font-weight: 650;
}
li span:last-child {
  color: var(--soft);
  line-height: 1.3;
}
li b {
  color: var(--paper);
}
svg {
  width: 2.75rem;
  height: 2.75rem;
  fill: none;
  stroke: var(--soft);
  stroke-width: 2;
}
.lit {
  fill: var(--blue);
  stroke: var(--sky);
}
kbd {
  display: grid;
  place-items: center;
  width: 1.375rem;
  height: 1.375rem;
  border-radius: 0.3125rem;
  background: var(--chosen);
  font: inherit;
  font-size: 0.8125rem;
  font-weight: 700;
}
.keys {
  display: grid;
  grid-template: repeat(2, auto) / repeat(3, auto);
  gap: 0.1875rem;
}
.keys kbd:first-child {
  grid-column: 2;
}
.keys kbd:nth-child(n + 2) {
  grid-row: 2;
}
.one {
  width: 2.375rem;
  height: 2.375rem;
  border-radius: 0.5rem;
  font-size: 1.125rem;
}
.button {
  width: 100%;
}
</style>
