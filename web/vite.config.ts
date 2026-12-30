import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// In development the server runs on its own port; the page talks to it through this proxy.
const server = `http://127.0.0.1:${process.env.FENNEC_PORT ?? 4780}`;

export default defineConfig({
  plugins: [react()],
  // The first ones that know light-dark(). For older ones the build rewrites it, and a theme set by a script is ignored.
  build: { cssTarget: ["chrome123", "firefox120", "safari17.5"] },
  server: { proxy: { "/api": { target: server, changeOrigin: true, headers: { origin: server } } } },
  test: { environment: "jsdom", globals: true, restoreMocks: true, setupFiles: "src/testing.ts" },
});
