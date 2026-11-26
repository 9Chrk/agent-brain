import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Aucune ressource distante : tout est embarqué dans le binaire (CSP stricte côté Tauri).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // `presets/` : le test du backend simulé relit le vrai questionnaire (`?raw`).
  server: { port: 1420, strictPort: true, host: "127.0.0.1", fs: { allow: [".", "../../presets"] } },
  build: { target: "es2022", sourcemap: false, outDir: "dist", emptyOutDir: true },
  worker: { format: "es" },
  test: { environment: "jsdom", include: ["src/**/*.test.ts", "src/**/*.test.tsx"] },
} as never);
