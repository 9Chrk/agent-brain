// Recherche simulée (backend hors Tauri) : petit corpus et imitation de FTS5
// (termes ≥ 2 caractères, préfixes, ET logique, extrait `>>> terme <<<`).
import type { SearchHit } from "./api";

interface MockNote {
  vault: string;
  path: string;
  title: string;
  tags: string[];
  body: string;
}

const NOTES: MockNote[] = [
  { vault: "etude", path: "01-Cours/Algèbre/Théorie des groupes", title: "Théorie des groupes", tags: ["algebre", "cours"], body: "Un sous-groupe distingué est stable par conjugaison. Le noyau d'un morphisme de groupes est toujours un sous-groupe distingué, et le quotient hérite d'une structure de groupe." },
  { vault: "etude", path: "01-Cours/Algèbre/Anneaux et idéaux", title: "Anneaux et idéaux", tags: ["algebre"], body: "Un idéal bilatère permet de former l'anneau quotient. Dans un anneau commutatif, un idéal premier correspond à un quotient intègre ; un idéal maximal à un corps." },
  { vault: "etude", path: "01-Cours/Crypto/Chiffrement RSA", title: "Chiffrement RSA", tags: ["crypto", "cours"], body: "RSA repose sur la difficulté de factoriser n = pq. La clé publique (n, e) chiffre, la clé privée d se calcule via l'inverse modulaire de e modulo φ(n). Lien avec la théorie des groupes : le groupe des inversibles." },
  { vault: "etude", path: "01-Cours/Crypto/Courbes elliptiques", title: "Courbes elliptiques", tags: ["crypto"], body: "Les points d'une courbe elliptique forment un groupe abélien ; le logarithme discret y est difficile, ce qui permet des clés bien plus courtes qu'avec RSA." },
  { vault: "dev", path: "01-Projets/Vault Keeper/Architecture", title: "Vault Keeper — architecture", tags: ["projet", "architecture"], body: "Le moteur Rust orchestre l'ingestion ; seule la crate vk-vault écrit dans un coffre, via un plan d'écriture atomique et annulable. La recherche plein texte vit dans la base interne." },
  { vault: "dev", path: "03-Debug-Runbooks/Index de recherche vide", title: "Index de recherche vide", tags: ["debug"], body: "Si la recherche ne renvoie rien, lancer une réindexation : l'index est construit à la demande puis mis à jour après chaque écriture appliquée." },
  { vault: "perso", path: "00-Inbox/Idées lecture", title: "Idées lecture", tags: [], body: "Relire Gödel, Escher, Bach. Noter les passages sur les groupes de symétrie et les fugues." },
  { vault: "ulb", path: "Q1/Analyse/Séries entières", title: "Séries entières", tags: ["analyse"], body: "Le rayon de convergence se calcule par la règle de d'Alembert ou de Cauchy-Hadamard. Une série entière est dérivable terme à terme dans son disque de convergence." },
  { vault: "ulb", path: "Q1/Algèbre linéaire/Réduction des endomorphismes", title: "Réduction des endomorphismes", tags: ["algebre"], body: "Un endomorphisme est diagonalisable si son polynôme minimal est scindé à racines simples. Le groupe linéaire agit par conjugaison sur les matrices." },
  { vault: "ulb", path: "Q2/Physique/Mécanique quantique", title: "Mécanique quantique", tags: ["physique"], body: "L'équation de Schrödinger décrit l'évolution de la fonction d'onde ; les observables sont des opérateurs auto-adjoints, et le groupe des rotations agit sur les états de spin." },
];

const fold = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

function terms(q: string): string[] {
  return q
    .split(/\s+/)
    .map((w) => fold(w.replace(/[^\p{L}\p{N}_-]/gu, "")))
    .filter((w) => w.length >= 2);
}

/** Extrait de ~25 mots autour du premier terme trouvé, termes balisés. */
function snippet(body: string, ts: string[]): string {
  const words = body.split(/\s+/);
  const isHit = (w: string) => ts.some((t) => fold(w.replace(/^[^\p{L}\p{N}]+/u, "")).startsWith(t));
  const first = Math.max(0, words.findIndex(isHit));
  const start = Math.max(0, first - 8);
  const slice = words.slice(start, start + 25).map((w) => {
    if (!isHit(w)) return w;
    const m = /^([^\p{L}\p{N}]*)(.*?)([^\p{L}\p{N}]*)$/u.exec(w);
    return m ? `${m[1]}>>> ${m[2]} <<<${m[3]}` : w;
  });
  return (start > 0 ? "..." : "") + slice.join(" ") + (start + 25 < words.length ? "..." : "");
}

export function mockSearch(query: string, vault: string | undefined, limit: number): SearchHit[] {
  const ts = terms(query);
  if (!ts.length) return [];
  const hits: SearchHit[] = [];
  for (const n of NOTES) {
    if (vault && n.vault !== vault) continue;
    const title = fold(n.title), body = fold(n.body), tags = n.tags.map(fold);
    const words = (s: string) => s.split(/[^\p{L}\p{N}_-]+/u);
    let score = 0;
    const all = ts.every((t) => {
      const inTitle = words(title).some((w) => w.startsWith(t));
      const inTags = tags.some((w) => w.startsWith(t));
      const inBody = words(body).filter((w) => w.startsWith(t)).length;
      score += (inTitle ? 6 : 0) + (inTags ? 3 : 0) + inBody;
      return inTitle || inTags || inBody > 0;
    });
    if (all) hits.push({ vault: n.vault, path: n.path, title: n.title, snippet: snippet(n.body, ts), score: Math.round(score * 1.7 * 100) / 100 });
  }
  return hits.sort((a, b) => b.score - a.score).slice(0, limit);
}

export const MOCK_NOTE_COUNT = NOTES.length;
