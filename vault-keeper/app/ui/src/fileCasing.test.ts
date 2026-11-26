import { describe, expect, it } from "vitest";

// macOS et Windows ont des systèmes de fichiers insensibles à la casse : deux fichiers
// d'un même dossier qui ne diffèrent que par la casse (ex. `Tour.tsx` / `tour.ts`) y
// entrent en collision. Ce test l'attrape dès Linux.
const files = Object.keys(import.meta.glob("./**/*.{ts,tsx,css}"));

describe("noms de fichiers", () => {
  it("aucun module ne diffère d'un autre seulement par la casse", () => {
    const seen = new Map<string, string>();
    const clashes: string[] = [];
    for (const f of files) {
      const key = f.replace(/\.(tsx?|css)$/, "").toLowerCase() + (f.endsWith(".css") ? ".css" : "");
      const prev = seen.get(key);
      if (prev && prev !== f) clashes.push(`${prev} ↔ ${f}`);
      seen.set(key, f);
    }
    expect(clashes).toEqual([]);
  });
});
