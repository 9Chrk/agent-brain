//! Contrat commun des fournisseurs LLM (API HTTP et locaux dans `vk-llm`,
//! agents CLI dans `vk-agents`). Défini ici pour que les deux crates
//! l'implémentent sans dépendre l'un de l'autre. Aucune IO.

use crate::{LlmRequest, ProviderKind, TokenEstimate, Usage, VkError, VkResult};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Caps {
    /// Sortie contrainte par schéma JSON côté fournisseur.
    pub json_schema: bool,
    pub max_context: u32,
    /// Le contenu ne quitte pas la machine.
    pub local: bool,
    /// La consommation est mesurée (sinon estimée).
    pub measured_usage: bool,
}

/// Jeton d'annulation partagé (pause globale / par fournisseur, bouton « annuler »).
/// Un jeton dérivé ([`CancelToken::child_of`]) est annulé si lui-même OU l'un
/// de ses parents l'est.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    own: Arc<AtomicBool>,
    parents: Arc<Vec<Arc<AtomicBool>>>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn child_of(parents: &[&CancelToken]) -> Self {
        let mut ps = vec![];
        for p in parents {
            ps.push(p.own.clone());
            ps.extend(p.parents.iter().cloned());
        }
        Self { own: Arc::new(AtomicBool::new(false)), parents: Arc::new(ps) }
    }
    pub fn cancel(&self) {
        self.own.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.own.load(Ordering::SeqCst) || self.parents.iter().any(|p| p.load(Ordering::SeqCst))
    }
}

pub trait Provider: Send + Sync {
    fn id(&self) -> &str;
    fn kind(&self) -> ProviderKind;
    fn caps(&self) -> Caps;
    /// Modèle utilisé pour une tâche (affiché dans l'UI et l'usage).
    fn model_for(&self, req: &LlmRequest) -> String;
    fn estimate(&self, req: &LlmRequest) -> TokenEstimate {
        TokenEstimate {
            input_tokens: crate::estimate_tokens(&req.system) + crate::estimate_tokens(&req.prompt),
            output_tokens: req.max_output_tokens as u64 / 2,
        }
    }
    /// Appel bloquant ; doit rendre la main rapidement si `cancel` est déclenché.
    fn call_json(&self, req: &LlmRequest, schema: &serde_json::Value, cancel: &CancelToken) -> VkResult<(serde_json::Value, Usage)>;
}

/// Exécute `f` dans un thread et rend la main dès que `cancel` est déclenché
/// (vérifié toutes les 50 ms) : la pause coupe un appel en < 1 s. Le résultat
/// d'un appel abandonné est ignoré.
pub fn run_cancellable<T: Send + 'static>(cancel: &CancelToken, f: impl FnOnce() -> VkResult<T> + Send + 'static) -> VkResult<T> {
    if cancel.is_cancelled() {
        return Err(VkError::Cancelled);
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(r) => return r,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if cancel.is_cancelled() {
                    return Err(VkError::Cancelled);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(VkError::Other("appel interrompu".into())),
        }
    }
}

/// Extrait le premier objet JSON d'une sortie texte (tolère les clôtures ```json).
pub fn extract_json_object(text: &str) -> VkResult<serde_json::Value> {
    let t = text.trim();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(t) {
        if v.is_object() {
            return Ok(v);
        }
    }
    let start = t.find('{').ok_or_else(|| VkError::InvalidOutput("aucun objet JSON".into()))?;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (i, c) in t[start..].char_indices() {
        if in_str {
            match (esc, c) {
                (true, _) => esc = false,
                (false, '\\') => esc = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return serde_json::from_str(&t[start..start + i + 1]).map_err(|e| VkError::InvalidOutput(e.to_string()));
                }
            }
            _ => {}
        }
    }
    Err(VkError::InvalidOutput("objet JSON incomplet".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_fenced_json() {
        let v = extract_json_object("Voici :\n```json\n{\"a\": \"}\", \"b\": {\"c\": 1}}\n```").unwrap();
        assert_eq!(v["b"]["c"], 1);
        assert!(extract_json_object("pas de json").is_err());
        assert!(extract_json_object("{\"a\": ").is_err());
    }

    #[test]
    fn child_token_follows_parents() {
        let g = CancelToken::new();
        let p = CancelToken::new();
        let c = CancelToken::child_of(&[&g, &p]);
        assert!(!c.is_cancelled());
        p.cancel();
        assert!(c.is_cancelled() && !g.is_cancelled());
    }

    #[test]
    fn cancellation_is_fast() {
        let c = CancelToken::new();
        let c2 = c.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            c2.cancel();
        });
        let t = std::time::Instant::now();
        let r: VkResult<()> = run_cancellable(&c, || {
            std::thread::sleep(Duration::from_secs(5));
            Ok(())
        });
        assert!(matches!(r, Err(VkError::Cancelled)));
        assert!(t.elapsed() < Duration::from_secs(1));
    }
}
