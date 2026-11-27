import { describe, expect, it } from "vitest";
import { isMacosWindow } from "./platform";

const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)";
const WIN = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Edg/120.0";
const IPAD = "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15";

describe("isMacosWindow", () => {
  it("macOS dans Tauri : oui", () => expect(isMacosWindow(MAC, true)).toBe(true));
  it("macOS dans un navigateur : non (la barre de titre native est là)", () => expect(isMacosWindow(MAC, false)).toBe(false));
  it("Windows / iPad : non", () => {
    expect(isMacosWindow(WIN, true)).toBe(false);
    expect(isMacosWindow(IPAD, true)).toBe(false);
  });
});
