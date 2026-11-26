import { useEffect, useState } from "react";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";
import type { ScreenProps } from "../../nav";
import { TOUR_UI } from "../tour/steps";

/** Réglages : apparence, configuration guidée, profil TOML brut (avancé). L'annulation vit dans Historique. */
export function Settings({ ascii, setAscii, go }: ScreenProps) {
  const { b, toast, refresh, startTour } = useVk();
  const [toml, setToml] = useState("");
  const [theme, setTheme] = useState<string>(() => document.documentElement.dataset.theme ?? "auto");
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
        </div>
      </Panel>
      <Panel title="Visite guidée" tour="tour-restart">
        <div className="setting">
          <div>
            <b>Revoir la visite de l'interface</b>
            <p className="hint">Quelques étapes pour retrouver où est chaque chose. Tu peux la quitter à tout moment avec Échap.</p>
          </div>
          <div className="row">
            <button className="btn" onClick={() => go("howto")}>
              Comment ça marche
            </button>
            <button className="btn" onClick={startTour}>
              {TOUR_UI.restart}
            </button>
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
