import path from "node:path";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  resolve: {
    // the generated RPC runtime imports `@cratestack/cbor`; the web passes its own codec (src/lib/api/cratestack-cbor.ts)
    alias: {
      "@": path.resolve("src"),
      "@cratestack/cbor": path.resolve("src/lib/api/cratestack-cbor.ts"),
    },
  },
  test: {
    include: ["src/**/*.test.ts", "src/**/*.test.tsx", "mock/**/*.test.ts"],
    environment: "node",
    // cborg checks `instanceof Uint8Array`: run by vite-node it shares the realm of the jsdom tests (loaded by Node it would not)
    server: { deps: { inline: ["cborg"] } },
    setupFiles: ["src/test/setup.ts"],
    // the jsdom tests run the whole app against the mock orchestrator, and CI shares its cores
    testTimeout: 20_000,
  },
});
