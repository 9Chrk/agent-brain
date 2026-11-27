// Sérialiseur TOML minimal (profil de démo → texte affiché dans l'éditeur « profil brut »).
type Json = string | number | boolean | null | undefined | Json[] | { [k: string]: Json };

const key = (k: string) => (/^[A-Za-z0-9_-]+$/.test(k) ? k : JSON.stringify(k));
const isObj = (v: Json): v is { [k: string]: Json } => typeof v === "object" && v !== null && !Array.isArray(v);
const isTables = (v: Json): v is { [k: string]: Json }[] => Array.isArray(v) && v.length > 0 && v.every(isObj);

function scalar(v: Json): string {
  if (Array.isArray(v)) return `[${v.map(scalar).join(", ")}]`;
  if (isObj(v)) return `{ ${Object.entries(v).filter(([, x]) => x != null).map(([k, x]) => `${key(k)} = ${scalar(x)}`).join(", ")} }`;
  return typeof v === "string" ? JSON.stringify(v) : String(v);
}

function table(prefix: string, o: { [k: string]: Json }, out: string[]) {
  const entries = Object.entries(o).filter(([, v]) => v != null);
  for (const [k, v] of entries) if (!isObj(v) && !isTables(v)) out.push(`${key(k)} = ${scalar(v)}`);
  for (const [k, v] of entries) {
    const path = prefix ? `${prefix}.${key(k)}` : key(k);
    if (isObj(v)) {
      out.push("", `[${path}]`);
      table(path, v, out);
    } else if (isTables(v)) {
      for (const item of v) {
        out.push("", `[[${path}]]`);
        table(path, item, out);
      }
    }
  }
}

export function toToml(o: object): string {
  const out: string[] = [];
  table("", o as { [k: string]: Json }, out);
  return out.join("\n") + "\n";
}
