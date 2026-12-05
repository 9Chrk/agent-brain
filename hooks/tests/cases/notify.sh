# shellcheck shell=sh disable=SC2034
# Cas de test de notify (sourcé par run.sh ; AGENT_BRAIN_NOTIFY_DRY=1 n'envoie rien).
TEXT=permission_prompt t "autorisation demandée" notify notification.json 0 "Claude Code attend ton autorisation.*phone=off"
TEXT=idle_prompt t "réponse attendue" notify notification.json 0 "attend ta réponse"
TEXT=auth_success t_not "type sans intérêt : silence" notify notification.json "notify"
AGENT_BRAIN_NTFY_TOPIC=test-topic TEXT=permission_prompt t "téléphone : texte générique" notify notification.json 0 "phone=Claude Code attend ton autorisation\\.$"
t "Codex : PermissionRequest" notify codex-permission.json 0 "Codex attend ton autorisation" --client codex
AGENT_BRAIN_NTFY_TOPIC=t t_not "Codex : la commande ne part jamais vers le téléphone" notify codex-permission.json "phone=.*rm -rf" --client codex
