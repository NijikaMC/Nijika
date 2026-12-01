import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { preview } from "@vitest/browser-preview";
import { defineConfig } from "vitest/config";

const projectRoot = fileURLToPath(new URL("..", import.meta.url));
const metadataXml = readFileSync(new URL("./tests/fixtures/repository.xml", import.meta.url), "utf8");

export default defineConfig({
  server: {
    host: "127.0.0.1",
    fs: { allow: [projectRoot] },
  },
  plugins: [{
    name: "nijika-browser-fixtures",
    configureServer(server) {
      // Serve one local Maven fixture; this is not a repository or CORS proxy.
      server.middlewares.use((request, response, next) => {
        if (request.method !== "GET" || request.url?.split("?")[0] !== "/__nijika_fixtures__/org/example/demo/maven-metadata.xml") {
          next();
          return;
        }
        response.setHeader("Content-Type", "application/xml; charset=utf-8");
        response.end(metadataXml);
      });
    },
  }],
  test: {
    name: "browser-preview",
    include: ["tests/browser/**/*.test.ts"],
    browser: {
      enabled: true,
      headless: false,
      provider: preview(),
      instances: [{ browser: "chromium" }],
    },
  },
});
