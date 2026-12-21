// @ts-check
import { defineConfig } from "astro/config";

import react from "@astrojs/react";
import vercel from "@astrojs/vercel";

import { fileURLToPath } from "node:url";
const shim = (/** @type {string} */ f) => fileURLToPath(new URL(`./src/demo/${f}`, import.meta.url));

// https://astro.build/config
export default defineConfig({
  site: "https://ilao.yiliya.studio",
  adapter: vercel({ isr: { expiration: 600 } }),
  integrations: [react()],
  vite: {
    ssr: { noExternal: ["points-on-path", "points-on-curve", "path-data-parser"] },
    resolve: {
      alias: {
        "@tauri-apps/api/core": shim("tauri-core.ts"),
        "@tauri-apps/api/event": shim("tauri-event.ts"),
      },
    },
  },
});
