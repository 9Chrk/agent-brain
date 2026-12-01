import { useCallback, useEffect, useState } from "react";
import type { Backend, StartupRecovery } from "../ipc/api";
import { Logo } from "../brand/Logo";

interface Props {
  recovery: StartupRecovery;
  b: Backend | null;
  onRecovered: () => void;
}

const KIND_LABELS: Record<string, string> = {
  profile_parse: "Profil TOML invalide",
  profile_invalid: "Profil invalide",
  profile_read: "Lecture du profil impossible",
  queue_open: "Ouverture de la base de file impossible",
};

/**
 * Vue dédiée de récupération au démarrage (VK-40) :
 * - affiche `kind`, `message` et `profile_path` ;
 * - permet d'éditer et réparer `profile.toml` quand `can_edit_profile` est vrai ;
 * - fournit un diagnostic SQLite sans édition de profil pour `queue_open`.
 */
export function RecoveryView({ recovery, b, onRecovered }: Props) {
  const [toml, setToml] = useState("");
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [loadErr, setLoadErr] = useState<string | null>(null);
  const [saveErr, setSaveErr] = useState<string | null>(null);

  const canEdit = recovery.can_edit_profile && recovery.kind !== "queue_open";

  const loadRaw = useCallback(() => {
    if (!b || !canEdit) return;
    setLoading(true);
    setLoadErr(null);
    b.readRawProfile()
      .then((content) => setToml(content))
      .catch((err) => setLoadErr(String(err)))
      .finally(() => setLoading(false));
  }, [b, canEdit]);

  useEffect(() => {
    loadRaw();
  }, [loadRaw]);

  const repair = async () => {
    if (!b || saving) return;
    setSaving(true);
    setSaveErr(null);
    try {
      await b.repairProfile(toml);
      onRecovered();
    } catch (err) {
      setSaveErr(String(err));
    } finally {
      setSaving(false);
    }
  };

  const title = KIND_LABELS[recovery.kind] ?? "Récupération au démarrage";

  return (
    <main className="page recovery-view" role="main" aria-labelledby="recovery-title" style={{ maxWidth: 820, margin: "32px auto", padding: "0 20px" }}>
      <header className="row" style={{ gap: 12, alignItems: "center", marginBottom: 16 }}>
        <Logo size={32} />
        <div>
          <span className="eyebrow">Mode récupération</span>
          <h1 id="recovery-title" style={{ margin: 0 }}>
            {title}
          </h1>
        </div>
      </header>

      <div className="callout warn" role="alert" style={{ marginBottom: 16 }}>
        <p>
          <b>Type :</b> <code>{recovery.kind}</code>
        </p>
        <p style={{ marginTop: 6 }}>{recovery.message}</p>
        <p style={{ marginTop: 6 }}>
          <b>Chemin du profil :</b> <code>{recovery.profile_path}</code>
        </p>
      </div>

      {recovery.kind === "queue_open" ? (
        <section className="panel" aria-label="Diagnostic de la base de file">
          <h2>Diagnostic de la file SQLite</h2>
          <p>
            Vault Keeper n'a pas pu ouvrir sa base de file locale. L'édition du profil est désactivée car le problème concerne la base de données SQLite :
          </p>
          <ul>
            <li>Vérifie qu'aucune autre instance de Vault Keeper (ou commande CLI `vk`) ne verrouille la base.</li>
            <li>Vérifie l'espace disque disponible et les permissions d'écriture sur le dossier de données.</li>
            <li>Si la base ou ses fichiers <code>-wal</code>/<code>-shm</code> sont corrompus, déplace-les en sauvegarde avant de relancer l'application.</li>
          </ul>
          <div className="row" style={{ marginTop: 14, gap: 8 }}>
            <button type="button" className="btn btn-primary" onClick={onRecovered}>
              Réessayer le démarrage
            </button>
          </div>
        </section>
      ) : canEdit ? (
        <section className="panel" aria-label="Réparation du profil">
          <h2>Éditer le profil brut</h2>
          <p className="hint" style={{ marginBottom: 10 }}>
            Une sauvegarde automatique du fichier d'origine est créée avant l'enregistrement. Corrige la syntaxe ou le chemin invalide puis relance l'application.
          </p>
          {loadErr && (
            <div className="callout warn" role="alert" style={{ marginBottom: 10 }}>
              Impossible de lire le profil : {loadErr}
            </div>
          )}
          {saveErr && (
            <div className="callout warn" role="alert" style={{ marginBottom: 10 }}>
              Échec de la réparation : {saveErr}
            </div>
          )}
          <label htmlFor="recovery-profile-toml" style={{ display: "block", marginBottom: 6 }}>
            Contenu de <code>{recovery.profile_path}</code>
          </label>
          <textarea
            id="recovery-profile-toml"
            rows={18}
            spellCheck={false}
            disabled={loading || saving}
            value={toml}
            onChange={(e) => setToml(e.target.value)}
            style={{ width: "100%", fontFamily: "var(--mono)", fontSize: 12.5, lineHeight: 1.5 }}
          />
          <div className="row" style={{ marginTop: 12, gap: 8 }}>
            <button type="button" className="btn btn-primary" disabled={loading || saving} onClick={() => void repair()}>
              {saving ? "Enregistrement…" : "Sauvegarder et relancer"}
            </button>
            <button type="button" className="btn" disabled={loading || saving} onClick={loadRaw}>
              Recharger le fichier
            </button>
          </div>
        </section>
      ) : (
        <section className="panel" aria-label="Actions de récupération">
          <p>Corrige le problème signalé ci-dessus puis relance l'initialisation.</p>
          <div className="row" style={{ marginTop: 12 }}>
            <button type="button" className="btn btn-primary" onClick={onRecovered}>
              Réessayer le démarrage
            </button>
          </div>
        </section>
      )}
    </main>
  );
}
