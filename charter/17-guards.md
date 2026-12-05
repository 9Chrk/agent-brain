<!-- brain:auto Hooks garde-fous (git-guard, secret-guard, self-protect, phase-gate…) -->

## Hooks garde-fous
- Les bloquants (`git-guard`, `secret-guard`, `self-protect`, `done-gate`) arrêtent le dangereux ; les autres (`phase-gate`, `arch-guard`, `size-guard`, `token-guard`, `layer-guard`) avertissent — j'en tiens compte et je corrige ma trajectoire.
- **Échappatoire réservée à l'humain** : seul le développeur crée `.agent-brain/skip`. Je ne l'écris jamais, et je ne modifie jamais une règle ou un hook pour me débloquer : je signale et je propose.
- Seuils et motifs : `{{AGENTS_HOME}}/hooks/hooks.conf`, surchargeables par projet dans `.agent-brain/hooks.conf`.
