//! Régressions de la file et de la pause fournisseur observées au labo d'usage.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use super::*;

#[test]
fn invalid_llm_output_does_not_stop_the_rest_of_the_queue() {
    let env = env("review", "");
    let cloud = Mock::new("cloud", ProviderKind::Api, distill_reply("dossier-hors-schema"));
    env.e.set_provider_override("cloud", cloud.clone());

    let invalid = drop_file(&env, "sortie-invalide.md", "# Premier document");
    env.e.set_priority(&invalid.id, 1).unwrap();
    let (next, _) = env.e.submit_text("Deuxième document", "Contenu indépendant", None, Some("archive-only")).unwrap();

    assert_eq!(env.e.run_until_idle(10).unwrap(), 4);
    let rejected = job(&env, &invalid.id);
    assert_eq!((rejected.state, rejected.stage, rejected.attempts), (JobState::Failed, Stage::Distill, 3));
    assert!(rejected.last_error.unwrap().contains("dossier-hors-schema"));
    assert_eq!(cloud.calls(), 6); // La validation interne donne deux réponses par tentative de job.
    assert_eq!(job(&env, &next.id).state, JobState::NeedsReview);
    assert!(env.e.queue.paused_scopes().unwrap().is_empty());
}

#[test]
fn connection_refused_pauses_the_provider_and_resume_drains_the_jobs() {
    let env = env("review", "");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);

    let mut profile = env.e.profile();
    profile.llm.policy = vk_config::LlmPolicy::LocalOnly;
    profile.llm.routing.insert("distill".into(), "local".into());
    profile.providers.iter_mut().find(|p| p.id == "local").unwrap().base_url = Some(format!("http://{addr}"));
    env.e.set_profile(profile).unwrap();
    let first = drop_file(&env, "premiere.md", "# Première note");
    env.e.set_priority(&first.id, 1).unwrap();
    let second = drop_file(&env, "seconde.md", "# Deuxième note");
    let scope = PauseScope::Provider("local".into());

    assert_eq!(env.e.run_until_idle(10).unwrap(), 2);
    assert!(env.e.queue.is_paused(&scope).unwrap());
    assert!(job(&env, &first.id).last_error.unwrap().contains("fournisseur local injoignable"));
    for id in [&first.id, &second.id] {
        let paused = job(&env, id);
        assert_eq!((paused.state, paused.stage, paused.attempts), (JobState::Paused, Stage::Distill, 0));
    }

    let local = Mock::new("local", ProviderKind::Local, distill_reply("01-Cours"));
    env.e.set_provider_override("local", local.clone());
    assert_eq!(env.e.run_until_idle(10).unwrap(), 0);
    env.e.set_pause(scope.clone(), false).unwrap();
    assert!(!env.e.queue.is_paused(&scope).unwrap());
    assert_eq!(env.e.run_until_idle(10).unwrap(), 2);
    assert_eq!(job(&env, &first.id).state, JobState::NeedsReview);
    assert_eq!(job(&env, &second.id).state, JobState::NeedsReview);
    assert_eq!(local.calls(), 2);
}
