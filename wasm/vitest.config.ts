import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    environment: "node",
    include: ["tests/*.test.ts"],
    // Cases share HTTP counters and temporarily replace global Fetch.
    sequence: { concurrent: false },
    server: {
      deps: {
        // wasm-pack's Node loader uses require/fs to load its adjacent .wasm.
        external: [/[/\\]pkg[/\\]nijika_wasm\.js$/],
      },
    },
  },
});
