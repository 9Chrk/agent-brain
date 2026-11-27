import { useEffect, useState } from "react";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";
import type { ScreenProps } from "../../nav";
import { TINTS } from "../search/Search";
import type { Tint } from "../search/EngravingBackground";
import { readPref, writePref } from "../../components/collapse";

/** Réglages : apparence, configuration guidée, profil TOML brut (avancé). L'annulation vit dans Historique. */
export function Settings({ ascii, setAscii, go }: ScreenProps) {
  const { b, toast, refresh } = useVk();
  const [toml, setToml] = useState("");
  const [theme, setTheme] = useState<string>(() => document.documentElement.dataset.theme ?? "auto");
  const [tint, setTint] = useState<Tint>(() => readPref<Tint>("vk.search.tint", "theme"));
  const pickTint = (t: Tint) => {
    setTint(t);
    writePref("vk.search.tint", t);
  };
  useEffect(() => {
    b?.getProfile().then(setToml);
  }, [b]);
  useEffect(() => {
    if (theme === "auto") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem("vk.theme", theme);
    } catch {
      /* préférence non mémorisée */
    }
  }, [theme]);

  return (
    <div className="stack">
      <Panel title="Apparence">
        <div className="settings-rows">
          <div className="setting">
            <div>
              <b>Fond ASCII animé</b>
              <p className="hint">Réagit à la souris et à l'activité. S'arrête fenêtre masquée et respecte « réduire les animations ».</p>
            </div>
            <button className="switch" role="switch" aria-checked={ascii} aria-label="Fond ASCII animé" onClick={() => setAscii(!ascii)} />
          </div>
          <div className="setting">
            <div>
              <b>Thème</b>
              <p className="hint">Obsidienne est pensée sombre d'abord ; le thème clair garde les mêmes contrastes.</p>
            </div>
            <div className="segmented" role="group" aria-label="Thème">
              {(["auto", "dark", "light"] as const).map((t) => (
                <button key={t} aria-pressed={theme === t} onClick={() => setTheme(t)}>
                  {t === "auto" ? "Système" : t === "dark" ? "Sombre" : "Clair"}
                </button>
              ))}
            </div>
          </div>
          <div className="setting">
            <div>
              <b>Gravure de la Recherche</b>
              <p className="hint">Teinte du fond gravé en ASCII derrière la barre de recherche.</p>
            </div>
            <div className="segmented" role="group" aria-label="Teinte de la gravure">
              {TINTS.map(([id, label]) => (
                <button key={id} aria-pressed={tint === id} onClick={() => pickTint(id)}>
                  {label}
                </button>
              ))}
            </div>
          </div>
        </div>
      </Panel>
      <Panel title="Configuration guidée">
        <div className="setting">
          <div>
            <b>Refaire le questionnaire</b>
            <p className="hint">Quelques questions pour régénérer dossiers, règles et modèles selon ton usage. Ton profil actuel est conservé jusqu'à validation.</p>
          </div>
          <button className="btn" onClick={() => go("onboarding")}>
            Lancer ✦
          </button>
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
