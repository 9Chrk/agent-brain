use super::*;

#[test]
fn legacy_jobs_recover_original_raw_before_requeue() {
    let env = env("review", "");
    let skipped = drop_file(&env, "ancien-ocr.md", "Original OCR");
    let failed = drop_file(&env, "ancien-echec.md", "Original déjà relancé");
    force(&env, &skipped.id, JobState::Skipped, Stage::Convert, Some(vk_agents::tools::OCR_MISSING));
    force(&env, &failed.id, JobState::Failed, Stage::Convert, Some("contenu brut manquant"));
    for id in [&skipped.id, &failed.id] {
        env.e.queue.delete_transient_artifacts(id).unwrap();
    }

    env.e.retry(&skipped.id).unwrap();
    assert_eq!(env.e.retry_failed().unwrap(), 1);
    for (id, expected) in [(&skipped.id, "Original OCR"), (&failed.id, "Original déjà relancé")] {
        let j = job(&env, id);
        assert_eq!((j.state, j.stage, j.attempts, j.last_error), (JobState::Queued, Stage::Convert, 0, None));
        assert_eq!(env.e.queue.get_artifact(id, "raw").unwrap().as_deref(), Some(expected.as_bytes()));
    }
}

#[test]
fn retry_keeps_unavailable_originals_in_place_and_requeues_other_jobs() {
    let env = env("review", "");
    let missing = drop_file(&env, "introuvable.md", "Original supprimé");
    let changed = drop_file(&env, "modifie.md", "Original remplacé");
    let intact = drop_file(&env, "disponible.md", "Original conservé");
    for id in [&missing.id, &changed.id, &intact.id] {
        force(&env, id, JobState::Skipped, Stage::Convert, Some(vk_agents::tools::OCR_MISSING));
        env.e.queue.delete_transient_artifacts(id).unwrap();
    }
    std::fs::remove_file(env.inbox.join("introuvable.md")).unwrap();
    std::fs::write(env.inbox.join("modifie.md"), "Remplacement").unwrap();

    let error = env.e.retry(&missing.id).unwrap_err().to_string();
    assert!(error.contains("Source d'origine indisponible"), "{error}");
    assert_eq!(env.e.retry_failed().unwrap(), 1);
    assert_eq!(job(&env, &intact.id).state, JobState::Queued);
    for (id, reason) in [(&missing.id, "Source d'origine indisponible"), (&changed.id, "Le contenu de la source a changé")] {
        let j = job(&env, id);
        assert_eq!((j.state, j.stage, j.attempts), (JobState::Skipped, Stage::Convert, 3));
        let error = j.last_error.unwrap();
        assert!(error.starts_with(vk_agents::tools::OCR_MISSING) && error.contains(reason), "{error}");
        assert_eq!(error.matches("Relance impossible.").count(), 1, "{error}");
        assert!(env.e.queue.get_artifact(id, "raw").unwrap().is_none());
    }

    std::fs::write(env.inbox.join("modifie.md"), "Original remplacé").unwrap();
    assert_eq!(env.e.retry_failed().unwrap(), 1);
    assert_eq!(job(&env, &changed.id).last_error, None);
}

#[test]
fn absent_transcriber_leaves_raw_available_across_runs() {
    if vk_agents::which("whisper-cli").is_some() {
        return;
    }
    let env = env("review", "");
    let sample = "Données audio de test";
    let audio = drop_file(&env, "audio.mp3", sample);
    let empty = drop_file(&env, "vide.md", "");
    std::fs::remove_file(env.inbox.join("audio.mp3")).unwrap();

    for _ in 0..2 {
        env.e.run_until_idle(10).unwrap();
        let after = job(&env, &audio.id);
        assert_eq!((after.state, after.stage, after.attempts), (JobState::Skipped, Stage::Convert, 0));
        assert!(after.last_error.unwrap().starts_with("transcription indisponible"));
        assert_eq!(env.e.queue.get_artifact(&audio.id, "raw").unwrap().as_deref(), Some(sample.as_bytes()));
        assert_eq!(env.e.retry_failed().unwrap(), 1);
    }
    assert_eq!(job(&env, &empty.id).state, JobState::Skipped);
    assert!(env.e.queue.get_artifact(&empty.id, "raw").unwrap().is_none());
}

#[test]
fn a_stale_retry_cannot_restore_raw_after_cancellation() {
    let env = env("review", "");
    let original = drop_file(&env, "ancien.md", "Contenu à restaurer");
    force(&env, &original.id, JobState::Skipped, Stage::Convert, Some(vk_agents::tools::OCR_MISSING));
    env.e.queue.delete_transient_artifacts(&original.id).unwrap();
    let before = job(&env, &original.id);
    env.e.purge(&original.id).unwrap();

    assert!(env.e.queue.update_retry(&before, Some(b"Contenu a restaurer"), None).unwrap().is_none());
    assert_eq!(job(&env, &original.id).state, JobState::Cancelled);
    assert!(!env.e.queue.has_artifact(&original.id, "raw").unwrap());
}
