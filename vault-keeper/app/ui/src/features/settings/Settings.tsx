import { useEffect, useState } from "react";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";
import type { ScreenProps } from "../../App";

/** Réglages : animation, thème, profil TOML brut (avancé), annulation par période. */
export function Settings({ ascii, setAscii }: ScreenProps) {
  const { b, toast, refresh } = useVk();
  const [toml, setToml] = useState("");
  const [theme, setTheme] = useState<string>(() => document.documentElement.dataset.theme ?? "auto");
  useEffect(() => {
    b?.getProfile().then(setToml);
  }, [b]);
  useEffect(() => {
    if (theme === "auto") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
  }, [theme]);

  return (
    <div className="stack">
      <Panel title="Apparence">
        <label className="row">
          <input type="checkbox" checked={ascii} onChange={(e) => setAscii(e.target.checked)} /> Fond ASCII animé (s'arrête fenêtre masquée, respecte « réduire les animations »)
        </label>
        <label className="row">
          Thème
          <select value={theme} onChange={(e) => setTheme(e.target.value)}>
            <option value="auto">système</option>
            <option value="light">clair</option>
            <option value="dark">sombre</option>
          </select>
        </label>
      </Panel>
      <Panel title="Annuler des écritures">
        <div className="row">
          {[1, 24, 24 * 7].map((h) => (
            <button
              key={h}
              className="btn"
              onClick={() =>
                b!.undoHours(h).then(([n, c]) => {
                  toast(`${n} écriture(s) annulée(s)`, "ok");
                  if (c.length) toast(`${c.length} fichier(s) modifié(s) depuis : à vérifier à la main`, "warn");
                })
              }
            >
              Dernière{h > 1 ? "s" : ""} {h === 1 ? "heure" : h === 24 ? "24 h" : "7 jours"}
            </button>
          ))}
        </div>
      </Panel>
      <Panel
        title="Profil (TOML, avancé)"
        actions={
          <button
            className="btn btn-sm btn-primary"
            onClick={() =>
              b!
                .saveProfile(toml)
                .then(() => (toast("Profil enregistré et validé", "ok"), refresh()))
                .catch((e) => toast(String(e), "error"))
            }
          >
            Valider et enregistrer
          </button>
        }
      >
        <p className="hint">Sans aucun secret : les clés API sont dans le trousseau. Le profil est validé avant d'être enregistré.</p>
        <textarea className="code" rows={24} spellCheck={false} value={toml} onChange={(e) => setToml(e.target.value)} aria-label="Profil TOML" />
      </Panel>
    </div>
  );
}
