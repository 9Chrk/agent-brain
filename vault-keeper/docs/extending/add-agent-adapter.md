# Brancher un autre agent CLI

1. `crates/vk-agents/src/adapters.rs` : un `impl AgentAdapter` (`invocation` = arguments + stdin, `parse` = JSON + usage si disponible, `env_passthrough` = variables d'auth strictement nécessaires).
2. `by_name()` : l'enregistrer.
3. Test avec un faux binaire shell (`crates/vk-agents/src/tests.rs`, `fake_agent`).

Profil :
```toml
[[providers]]
id = "mon-agent"
kind = "agent"
command = "mon-agent"
adapter = "mon-agent"
```

**Checklist sécurité**
- [ ] Outils / écriture / exécution de l'agent **désactivés** par ses options (lecture seule au minimum).
- [ ] Jamais le chemin du coffre dans les arguments ni le prompt.
- [ ] Aucune variable d'environnement en plus du strict nécessaire.
- [ ] Usage marqué `measured: false` s'il est estimé.
