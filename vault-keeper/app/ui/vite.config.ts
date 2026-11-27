import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Aucune ressource distante : tout est embarqué dans le binaire (CSP stricte côté Tauri).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // `presets/` : le test du backend simulé relit le vrai questionnaire (`?raw`).
  server: { port: 1420, strictPort: true, host: "127.0.0.1", fs: { allow: [".", "../../presets"] } },
  build: {
    target: "es2022",
    sourcemap: false,
    outDir: "dist",
    emptyOutDir: true,
    // three.js (chargé seulement par le Cortex) est livré en deux fichiers : le cœur
    // (`three.core.js` : maths, géométries, matériaux) et le moteur WebGL (`three.module.js`).
    // Un chunk chacun : ils restent sous le seuil de 500 Ko et se mettent en cache à part du code de l'app.
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: "three-core", test: /node_modules[\\/]three[\\/]build[\\/]three\.core\.js$/ },
            { name: "three-webgl", test: /node_modules[\\/]three[\\/](build[\\/]three\.module\.js|examples)[\\/]?/ },
          ],
        },
      },
    },
  },
  worker: { format: "es" },
  test: { environment: "jsdom", include: ["src/**/*.test.ts", "src/**/*.test.tsx"] },
} as never);
