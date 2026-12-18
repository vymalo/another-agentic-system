<script setup lang="ts">
// One figure of docs/public/brand as a <picture>: light and dark, and a narrow variant for a phone.
// Use it in a page as <DsPicture name="strip" alt="..." />.
import { withBase } from "vitepress";
defineProps<{ name: string; alt: string }>();
const src = (name: string, variant: string) => withBase(`/brand/${name}${variant}.svg`);
</script>

<template>
  <picture>
    <source media="(max-width: 600px) and (prefers-color-scheme: dark)" :srcset="src(name, '-narrow-dark')" />
    <source media="(max-width: 600px)" :srcset="src(name, '-narrow-light')" />
    <source media="(prefers-color-scheme: dark)" :srcset="src(name, '-dark')" />
    <img :alt="alt" :src="src(name, '-light')" style="width: 100%" />
  </picture>
</template>
