import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./design/tokens.css";
import "./design/app.css";
import { App } from "./App";
import { VkProvider } from "./store";

// L'app est sombre uniquement : on oublie un éventuel ancien choix de thème.
try {
  localStorage.removeItem("vk.theme");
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
