//! Commandes `vk search` et `vk reindex` (index plein texte local).

use anyhow::Result;
use vk_engine::Engine;
use vk_queue::SearchHit;

/// Même présentation que `format_search_results` de `kb/search.py`.
pub fn format_results(hits: &[SearchHit]) -> String {
    if hits.is_empty() {
        return "Aucune connaissance trouvée dans la mémoire locale.".into();
    }
    let mut out = vec![format!("=== Résultats mémoire ({} note(s)) ===", hits.len())];
    for (i, h) in hits.iter().enumerate() {
        out.push(format!("\n[{}] {} ({}/{})", i + 1, h.title, h.vault, h.path));
        out.push(format!("    score: {:.2}", h.score));
        let snippet = h.snippet.trim().replace('\n', " ");
        if !snippet.is_empty() {
            out.push(format!("    Extrait : {snippet}"));
        }
    }
    out.join("\n")
}

pub fn cmd_search(e: &Engine, json: bool, query: &[String], vault: Option<String>, limit: usize) -> Result<()> {
    let hits = e.search(&query.join(" "), vault.as_deref(), limit)?;
    crate::out(json, &hits, || println!("{}", format_results(&hits)));
    Ok(())
}

pub fn cmd_reindex(e: &Engine, json: bool, vault: Option<String>) -> Result<()> {
    let n = e.reindex(vault.as_deref())?;
    crate::out(json, &serde_json::json!({ "changed": n }), || println!("{n} note(s) (ré)indexée(s) ou retirée(s)"));
    Ok(())
}
