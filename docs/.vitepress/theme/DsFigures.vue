<script setup lang="ts">
// The three figures of the README, on the home page. Each is one <picture>: a phone gets the narrow variant.
import { withBase } from "vitepress";
const figures = [
  { name: "arch", caption: "Fig. 1. Stateless processes over one event log. Everything drawn is built.", alt: "Architecture: you and other systems, an edge proxy, the orchestrator replicas, and what they reach: Postgres, any A2A agent, tools over MCP and a model endpoint." },
  { name: "flow", caption: "Fig. 2. A job as built today: a chat message, one transaction, an A2A task, checks, and a pull request in the chat.", alt: "From a chat message to a pull request: start a job, runAgent, one transaction in Postgres, an A2A task, updates, verification, AG-UI frames and the pull request." },
  { name: "matrix", caption: "Table 1. Protocols in and out. A2A as a server is planned.", alt: "AG-UI, A2A, MCP, signed webhooks and timers, each as driven by and as driving. A2A in is planned and outgoing webhooks are not built." },
];
const src = (name: string, variant: string) => withBase(`/brand/${name}${variant}.svg`);
</script>

<template>
  <section class="ds-figures" aria-label="Figures">
    <h2>How it works</h2>
    <figure v-for="f in figures" :key="f.name" style="margin: 0; display: grid; gap: 10px">
      <picture>
        <source media="(max-width: 600px) and (prefers-color-scheme: dark)" :srcset="src(f.name, '-narrow-dark')" />
        <source media="(max-width: 600px)" :srcset="src(f.name, '-narrow-light')" />
        <source media="(prefers-color-scheme: dark)" :srcset="src(f.name, '-dark')" />
        <img :alt="f.alt" :src="src(f.name, '-light')" loading="lazy" />
      </picture>
      <p>{{ f.caption }}</p>
    </figure>
  </section>
</template>
