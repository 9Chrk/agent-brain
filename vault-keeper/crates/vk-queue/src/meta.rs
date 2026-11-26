//! Clés/valeurs persistantes (table `meta`) : curseurs de capture de session
//! (`capture:<session_id>` = nombre de lignes de transcript consommées), etc.
//! Les clés réservées par la base (`schema`) sont refusées en écriture.

use super::{e, Queue};
use rusqlite::{params, OptionalExtension};
use vk_types::{VkError, VkResult};

impl Queue {
    pub fn get_meta(&self, key: &str) -> VkResult<Option<String>> {
        self.c().query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0)).optional().map_err(e)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> VkResult<()> {
        if key == "schema" {
            return Err(VkError::Other("clé meta réservée : schema".into()));
        }
        self.c().execute("INSERT OR REPLACE INTO meta(key,value) VALUES(?1,?2)", params![key, value]).map_err(e)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_roundtrip_and_injection_safe() {
        let q = Queue::open_in_memory().unwrap();
        assert_eq!(q.get_meta("capture:s1").unwrap(), None);
        q.set_meta("capture:s1", "12").unwrap();
        q.set_meta("capture:s1", "30").unwrap();
        assert_eq!(q.get_meta("capture:s1").unwrap().as_deref(), Some("30"));
        q.set_meta("k'; DROP TABLE meta;--", "v").unwrap();
        assert_eq!(q.get_meta("k'; DROP TABLE meta;--").unwrap().as_deref(), Some("v"));
        assert!(q.set_meta("schema", "99").is_err());
        assert!(q.get_meta("schema").unwrap().is_some());
    }
}
