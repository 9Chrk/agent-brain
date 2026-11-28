import { describe, expect, it } from "vitest";
import { applyPlatformClass, isMacosWindow } from "./platform";

describe("platform", () => {
  it("détecte macOS uniquement dans la fenêtre Tauri", () => {
    const macUa = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15";
    const linuxUa = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15";
    const ipadUa = "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15";
    expect(isMacosWindow(macUa, true)).toBe(true);
    expect(isMacosWindow(macUa, false)).toBe(false);
    expect(isMacosWindow(linuxUa, true)).toBe(false);
    expect(isMacosWindow(ipadUa, true)).toBe(false);
  });

  it("pose et retire la classe platform-macos sur l'élément racine", () => {
    const el = document.createElement("html");
    const macUa = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15";
    applyPlatformClass(el, macUa, true);
    expect(el.classList.contains("platform-macos")).toBe(true);
    applyPlatformClass(el, macUa, false);
    expect(el.classList.contains("platform-macos")).toBe(false);
  });
});
