<script setup lang="ts">
import { question as asked, type Question } from '@/store'

defineProps<{ question: Question }>()
const choose = (go: () => unknown): void => {
  asked.value = null
  go()
}
</script>

<template>
  <div class="veil" data-own>
    <div class="ask" role="alertdialog">
      <h1>{{ question.title }}</h1>
      <p class="soft">{{ question.text }}</p>
      <div class="ways">
        <button
          v-for="(way, i) in question.ways"
          :key="way.label"
          class="button"
          :class="{ main: i === 0 && !way.bad, bad: way.bad }"
          @click="choose(way.go)"
        >
          {{ way.label }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.veil {
  position: absolute;
  inset: 0;
  z-index: 8;
  display: grid;
  place-items: center;
  background: radial-gradient(circle, rgb(4 6 11 / 55%), rgb(4 6 11 / 85%));
}
.ask {
  width: 40rem;
  padding: 2rem;
  border-radius: 1.25rem;
  background: var(--panel);
}
p {
  margin: 0.625rem 0 1.75rem;
  max-width: 34rem;
}
.ways {
  display: flex;
  flex-wrap: wrap;
  gap: 0.625rem;
}
</style>
