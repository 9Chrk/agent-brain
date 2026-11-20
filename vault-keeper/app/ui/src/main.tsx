import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./design/tokens.css";
import "./design/app.css";
import { App } from "./App";
import { VkProvider } from "./store";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <VkProvider>
      <App />
    </VkProvider>
  </StrictMode>,
);
