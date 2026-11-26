import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./design/tokens.css";
import "./design/app.css";
import { App } from "./App";
import { VkProvider } from "./store";

// thème mémorisé, appliqué avant le premier rendu (pas de flash)
try {
  const t = localStorage.getItem("vk.theme");
  if (t === "dark" || t === "light") document.documentElement.dataset.theme = t;
} catch {
  /* stockage indisponible */
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <VkProvider>
      <App />
    </VkProvider>
  </StrictMode>,
);
