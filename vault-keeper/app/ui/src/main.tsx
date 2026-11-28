import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./design/tokens.css";
import "./design/app.css";
import "./design/liquid-glass.css";
import { App } from "./App";
import { VkProvider } from "./store";
import { isTauri } from "./ipc/api";
import { applyPlatformClass } from "./platform";
import { applyLiquidGlass, readLiquidGlass } from "./design/material";

// L'app est sombre uniquement : on oublie un éventuel ancien choix de thème.
try {
  localStorage.removeItem("vk.theme");
} catch {
  /* stockage indisponible */
}

applyPlatformClass(document.documentElement, navigator.userAgent, isTauri());
applyLiquidGlass(readLiquidGlass());

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <VkProvider>
      <App />
    </VkProvider>
  </StrictMode>,
);
