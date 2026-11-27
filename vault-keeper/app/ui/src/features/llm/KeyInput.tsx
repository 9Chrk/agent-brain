import { useState } from "react";
import { useVk } from "../../store";

/** Champ ÉCRITURE SEULE : la clé part au trousseau de l'OS et ne revient jamais à l'interface. */
export function KeyInput({ provider, onSaved }: { provider: string; onSaved?: () => void }) {
  const { b, toast, refresh } = useVk();
  const [v, setV] = useState("");
  return (
    <form
      className="llm-key"
      onSubmit={(e) => {
        e.preventDefault();
        if (!b || !v) return;
        b.setSecret(provider, v)
          .then(() => {
            setV("");
            toast("Clé enregistrée dans le trousseau de l'OS", "ok");
            onSaved?.();
            refresh();
          })
          .catch((err) => toast(String(err), "error"));
      }}
    >
      <input
        type="password"
        autoComplete="off"
        spellCheck={false}
        placeholder="clé API (écriture seule)"
        value={v}
        onChange={(e) => setV(e.target.value)}
        aria-label={`Clé API ${provider}`}
      />
      <button className="btn btn-sm" disabled={!v}>
        Enregistrer
      </button>
    </form>
  );
}
