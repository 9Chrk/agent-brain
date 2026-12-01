import { useEffect, useState } from "react";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";
import type { ScreenProps } from "../../nav";
import { TINTS } from "../search/Search";
import type { Tint } from "../search/EngravingBackground";
import { readPref, writePref } from "../../components/collapse";
import { TOUR_UI } from "../tour/steps";

/** Réglages : apparence, configuration guidée, profil TOML brut (avancé). L'annulation vit dans Historique. */
export function Settings({ ascii, setAscii, liquidGlass = false, setLiquidGlass, go }: ScreenProps) {
  const { b, toast, refresh, startTour } = useVk();
  const [toml, setToml] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [tint, setTint] = useState<Tint>(() => readPref<Tint>("vk.search.tint", "theme"));
  const pickTint = (t: Tint) => {
    setTint(t);
    writePref("vk.search.tint", t);
  };
  useEffect(() => {
    if (!b) return;
    let cancelled = false;
    setLoaded(false);
    setLoadError(null);
    b.getProfile()
      .then((text) => {
        if (cancelled) return;
        setToml(text);
        setLoaded(true);
      })
      .catch((e) => {
        if (cancelled) return;
        setLoadError(String(e));
        toast(String(e), "error");
      });
    return () => {
      cancelled = true;
    };
  }, [b, toast]);

  const canSave = loaded && !loadError && toml.trim().length > 0;

  return (
    <div className="stack">
      <Panel title="Apparence">
        <div className="settings-rows">
          <div className="setting">
            <div>
              <b>Liquid Glass (Apple)</b>
              <p className="hint">
                Surfaces en verre translucide façon macOS, reflets spéculaires et barres flottantes. Désactivé par défaut ; respecte « Réduire la transparence ».
              </p>
            </div>
            <button
              className="switch"
              role="switch"
              aria-checked={liquidGlass}
              aria-label="Liquid Glass (Apple)"
              onClick={() => setLiquidGlass?.(!liquidGlass)}
            />
          </div>
          <div className="setting">
            <div>
              <b>Fond ASCII animé</b>
              <p className="hint">Réagit à la souris et à l'activité. S'arrête fenêtre masquée et respecte « réduire les animations ».</p>
            </div>
            <button className="switch" role="switch" aria-checked={ascii} aria-label="Fond ASCII animé" onClick={() => setAscii(!ascii)} />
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
            disabled={!canSave}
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
        {loadError && (
          <div className="callout warn" role="alert">
            Impossible de charger le profil : {loadError}
          </div>
        )}
        <textarea className="code" rows={24} spellCheck={false} value={toml} onChange={(e) => setToml(e.target.value)} aria-label="Profil TOML" />
      </Panel>
    </div>
  );
}
