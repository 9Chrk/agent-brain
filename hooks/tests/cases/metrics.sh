# shellcheck shell=sh disable=SC2034
# Cas de test des compteurs locaux des hooks (hooks-metrics.log, T-020), sourcé par run.sh.
_met="$AB_STATE_DIR/hooks-metrics.log"
rm -f "$_met"
git -C "$REPO" switch -q -c feat-metrics 2>/dev/null || git -C "$REPO" switch -q feat-metrics
CMD='git push --force origin feat-metrics' t "métriques : blocage git-guard" git-guard bash.json 2 "push forcé"
FILE=src/config.ts TEXT="export const key = \"$AWS\";" t "métriques : blocage secret-guard" secret-guard write.json 2 "clé AWS"
mkdir -p "$REPO/src"
awk 'BEGIN { for (i = 0; i < 320; i++) print "// l" i }' >"$REPO/src/metrics-big.ts"
FILE=src/metrics-big.ts t "métriques : avertissement size-guard" size-guard post.json 0 "320 lignes"
assert "métriques : blocage compté" grep -q "hook=git-guard result=block" "$_met"
assert "métriques : avertissement compté" grep -q "hook=size-guard result=warn" "$_met"
assert "métriques : format strict date/hook/résultat" sh -c '! grep -Ev "^[0-9]{4}-[0-9]{2}-[0-9]{2} hook=[a-z-]+ result=(warn|block)$" "$1"' _ "$_met"
assert "métriques : aucun secret ni chemin" sh -c '! grep -Eq "AKIA|config\.ts|metrics-big|/" "$1"' _ "$_met"
rm -f "$_met"
# Préfixe d'une fonction : en sh la variable persiste après l'appel, d'où export puis unset.
export AGENT_BRAIN_NO_METRICS=1
CMD='git push --force origin feat-metrics' t "métriques désactivées" git-guard bash.json 2 "push forcé"
unset AGENT_BRAIN_NO_METRICS
assert "métriques : AGENT_BRAIN_NO_METRICS=1 n'écrit rien" test ! -s "$_met"
git -C "$REPO" switch -q main
