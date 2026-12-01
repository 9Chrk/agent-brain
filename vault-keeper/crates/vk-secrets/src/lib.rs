//! **SEUL** accès au trousseau de l'OS (Keychain macOS, Credential Manager
//! Windows, Secret Service Linux).
//!
//! Invariants :
//! * Une clé n'est jamais écrite sur disque en clair, jamais loguée, jamais
//!   renvoyée à l'UI : l'API publique n'expose que `set`, `delete`, `has`.
//!   La lecture (`get`) n'est accessible qu'à `vk-llm` via [`SecretStore::reveal_for_provider`].
//! * Les valeurs sont enveloppées dans [`Secret`] dont `Debug`/`Display` masquent le contenu.

use std::collections::HashMap;
use std::sync::Mutex;
use vk_types::{VkError, VkResult};

pub const SERVICE: &str = "vault-keeper";

/// Valeur secrète : impossible à afficher par accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
    /// Accès explicite à la valeur (à n'utiliser que pour construire l'en-tête HTTP).
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

impl std::fmt::Display for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        // Effacement best-effort (sans `unsafe`, interdit dans le workspace) :
        // on remplace les octets par des zéros avant libération.
        let zeros = "\0".repeat(self.0.len());
        self.0.replace_range(.., &zeros);
        self.0.clear();
    }
}

pub trait SecretStore: Send + Sync {
    fn set(&self, provider_id: &str, value: &str) -> VkResult<()>;
    fn delete(&self, provider_id: &str) -> VkResult<()>;
    fn has(&self, provider_id: &str) -> bool;
    /// Vérifie si une clé est présente sans jamais retourner ni loguer sa valeur.
    /// Distingue l'absence (`Ok(false)`) d'une erreur du trousseau (`Err`).
    fn check(&self, id: &str) -> VkResult<bool> {
        self.reveal_for_provider(id).map(|s| s.is_some())
    }
    /// Lecture : réservée au client HTTP de `vk-llm`.
    fn reveal_for_provider(&self, provider_id: &str) -> VkResult<Option<Secret>>;
}

fn check_id(id: &str) -> VkResult<()> {
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(VkError::Config(format!("id de fournisseur invalide : {id}")));
    }
    Ok(())
}

fn check_value(v: &str) -> VkResult<()> {
    if v.trim().is_empty() || v.len() > 4096 || v.contains(['\n', '\r', '\0']) {
        return Err(VkError::Config("clé vide, trop longue ou avec retour à la ligne".into()));
    }
    Ok(())
}

fn map_keyring_lookup(res: Result<String, keyring::Error>) -> VkResult<Option<Secret>> {
    match res {
        Ok(p) => Ok(Some(Secret::new(p))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(VkError::Other(format!("trousseau : {e}"))),
    }
}

/// Implémentation trousseau OS.
#[derive(Default)]
pub struct Keyring;

impl SecretStore for Keyring {
    fn set(&self, id: &str, value: &str) -> VkResult<()> {
        check_id(id)?;
        check_value(value)?;
        keyring::Entry::new(SERVICE, id).and_then(|e| e.set_password(value.trim())).map_err(|e| VkError::Other(format!("trousseau : {e}")))
    }
    fn delete(&self, id: &str) -> VkResult<()> {
        check_id(id)?;
        match keyring::Entry::new(SERVICE, id).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(VkError::Other(format!("trousseau : {e}"))),
        }
    }
    fn has(&self, id: &str) -> bool {
        self.check(id).unwrap_or(false)
    }
    fn check(&self, id: &str) -> VkResult<bool> {
        self.reveal_for_provider(id).map(|s| s.is_some())
    }
    fn reveal_for_provider(&self, id: &str) -> VkResult<Option<Secret>> {
        check_id(id)?;
        map_keyring_lookup(keyring::Entry::new(SERVICE, id).and_then(|e| e.get_password()))
    }
}

/// Implémentation mémoire (tests, CI sans trousseau, mode `VK_SECRETS=memory`).
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn set(&self, id: &str, value: &str) -> VkResult<()> {
        check_id(id)?;
        check_value(value)?;
        self.0.lock().unwrap_or_else(|p| p.into_inner()).insert(id.into(), value.trim().into());
        Ok(())
    }
    fn delete(&self, id: &str) -> VkResult<()> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).remove(id);
        Ok(())
    }
    fn has(&self, id: &str) -> bool {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).contains_key(id)
    }
    fn check(&self, id: &str) -> VkResult<bool> {
        Ok(self.0.lock().unwrap_or_else(|p| p.into_inner()).contains_key(id))
    }
    fn reveal_for_provider(&self, id: &str) -> VkResult<Option<Secret>> {
        Ok(self.0.lock().unwrap_or_else(|p| p.into_inner()).get(id).cloned().map(Secret::new))
    }
}

/// Store par défaut : trousseau, ou mémoire si `VK_SECRETS=memory`.
pub fn default_store() -> Box<dyn SecretStore> {
    if std::env::var("VK_SECRETS").as_deref() == Ok("memory") {
        Box::new(MemoryStore::default())
    } else {
        Box::new(Keyring)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_never_printed() {
        let s = Secret::new("sk-ant-supersecret");
        assert_eq!(format!("{s:?}"), "Secret(***)");
        assert_eq!(format!("{s}"), "***");
        assert_eq!(s.expose(), "sk-ant-supersecret");
    }

    #[test]
    fn memory_store_roundtrip_and_validation() {
        let m = MemoryStore::default();
        assert!(!m.has("anthropic"));
        assert!(!m.check("anthropic").unwrap());
        m.set("anthropic", "  key-123  ").unwrap();
        assert!(m.has("anthropic"));
        assert!(m.check("anthropic").unwrap());
        assert_eq!(m.reveal_for_provider("anthropic").unwrap().unwrap().expose(), "key-123");
        assert!(m.set("../evil", "x").is_err());
        assert!(m.set("ok", "a\nb").is_err());
        assert!(m.set("ok", "   ").is_err());
        m.delete("anthropic").unwrap();
        assert!(!m.has("anthropic"));
        assert!(!m.check("anthropic").unwrap());
    }

    struct StubStore {
        mode: &'static str,
    }

    impl SecretStore for StubStore {
        fn set(&self, _: &str, _: &str) -> VkResult<()> {
            Ok(())
        }
        fn delete(&self, _: &str) -> VkResult<()> {
            Ok(())
        }
        fn has(&self, id: &str) -> bool {
            self.check(id).unwrap_or(false)
        }
        fn reveal_for_provider(&self, _: &str) -> VkResult<Option<Secret>> {
            match self.mode {
                "present" => Ok(Some(Secret::new("secret-value"))),
                "missing" => Ok(None),
                _ => Err(VkError::Other("trousseau verrouillé".into())),
            }
        }
    }

    #[test]
    fn default_check_distinguishes_missing_present_and_error() {
        let present = StubStore { mode: "present" };
        assert!(present.check("openai").unwrap());
        assert!(present.has("openai"));

        let missing = StubStore { mode: "missing" };
        assert!(!missing.check("openai").unwrap());
        assert!(!missing.has("openai"));

        let locked = StubStore { mode: "locked" };
        assert!(matches!(locked.check("openai"), Err(VkError::Other(msg)) if msg.contains("verrouillé")));
        assert!(!locked.has("openai"));
    }

    #[test]
    fn keyring_lookup_distinguishes_no_entry_from_error() {
        assert!(map_keyring_lookup(Ok("tok".into())).unwrap().is_some());
        assert!(map_keyring_lookup(Err(keyring::Error::NoEntry)).unwrap().is_none());
        let err = map_keyring_lookup(Err(keyring::Error::NoStorageAccess(Box::new(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "keyring locked",
        )))));
        assert!(matches!(err, Err(VkError::Other(msg)) if msg.contains("trousseau")));
        assert!(matches!(Keyring.check("../bad"), Err(VkError::Config(_))));
    }
}
