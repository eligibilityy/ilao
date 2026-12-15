// @ts-check
import { defineConfig } from "astro/config";

import react from "@astrojs/react";

import { fileURLToPath } from "node:url";
const shim = (/** @type {string} */ f) =>
  fileURLToPath(new URL(`./src/demo/${f}`, import.meta.url));

// https://astro.build/config
export default defineConfig({
  site: "https://ilao.yiliya.studio",
  integrations: [react()],
  vite: {
    resolve: {
      alias: {
        "@tauri-apps/api/core": shim("tauri-core.ts"),
        "@tauri-apps/api/event": shim("tauri-event.ts"),
      },
    },
  },
});
