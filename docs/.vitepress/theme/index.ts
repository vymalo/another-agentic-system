import type { Theme } from "vitepress";
import Md3Theme from "@vaam-apps/vitepress-md3";
import { Layout } from "./mermaid";
import DsPicture from "./DsPicture.vue";
import "virtual:group-icons.css";
import "./extras.css";
import "./datasheet.css";

const theme: Theme = {
  ...Md3Theme,
  Layout,
  async enhanceApp(ctx) {
    await Md3Theme.enhanceApp?.(ctx);
    ctx.app.component("DsPicture", DsPicture);
  },
};

export default theme;
