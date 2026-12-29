<script setup lang="ts">
import { computed } from 'vue'
import { dollars } from '../../format'
import { bank, day, falls, fundIcon, percent, withFund } from './bank'
import Face from './Face.vue'
import Spark from './Spark.vue'
import Top from './Top.vue'

const props = defineProps<{ id: number }>()
const f = computed(() => bank.funds?.find((x) => x.id === props.id))
const RISKS = ['', 'Très calme', 'Calme', 'Agité', 'Très agité']
const price = (cents: number): string => `${(cents / 100).toLocaleString('fr-FR', { minimumFractionDigits: 2, maximumFractionDigits: 2 })} $`
</script>

<template>
  <div v-if="f" class="scroll">
    <Top :title="f.name" />
    <div class="total">
      <Face :icon="fundIcon(f)" /><strong>{{ price(f.price) }}</strong
      ><span>{{ day(f) }} sur un jour</span>
    </div>
    <div class="glass chart">
      <Spark :line="f.line" filled />
      <small><span>Il y a un jour</span><span>Maintenant</span></small>
    </div>
    <div class="white facts">
      <template v-if="f.worth || f.paid">
        <p>
          <span>Tu as</span><b>{{ dollars(f.worth) }}</b>
        </p>
        <p>
          <span>Payé</span><b>{{ dollars(f.paid) }}</b>
        </p>
        <p>
          <span>{{ falls(percent(f.worth, f.paid)) ? 'Perte' : 'Gain' }}</span
          ><b class="change" :class="{ down: falls(percent(f.worth, f.paid)) }">{{ percent(f.worth, f.paid) }}</b>
        </p>
      </template>
      <p>
        <span>Activité</span><b>{{ f.about }}</b>
      </p>
      <p>
        <span>Risque</span
        ><b class="risk">{{ RISKS[f.risk] }}<i v-for="n in 4" :key="n" :class="{ on: n <= f.risk }" /></b>
      </p>
    </div>
    <button class="black" @click="withFund(f, false)">Investir</button>
    <button v-if="f.worth" class="black pale" @click="withFund(f, true)">Vendre</button>
    <p class="empty">Le prix change toutes les 10 minutes. Il peut monter ou descendre.</p>
  </div>
</template>
