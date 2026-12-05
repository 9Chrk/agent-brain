# shellcheck shell=sh disable=SC2034
# Cas de test de subagent-log (sourcé par run.sh).
t "départ enregistré" subagent-log subagent-start.json 0 - --start
TEXT='Résultat confidentiel XYZZY' t "arrêt journalisé" subagent-log subagent-stop.json 0 -
assert "subagent-log : ligne écrite" grep -Eq 'type=Explore model=haiku duration=[0-9]+s status=completed' "$AB_STATE_DIR/subagents.log"
assert "subagent-log : aucun contenu de conversation" sh -c "! grep -q XYZZY '$AB_STATE_DIR/subagents.log'"
i=0
while [ $i -lt 520 ]; do printf 'old\n'; i=$((i + 1)); done >>"$AB_STATE_DIR/subagents.log"
TEXT='' t "journal borné" subagent-log subagent-stop.json 0 -
assert "subagent-log : 500 lignes au plus" test "$(wc -l <"$AB_STATE_DIR/subagents.log" | tr -d ' ')" -le 500
assert "subagent-log : statut empty" grep -q 'status=completed,empty' "$AB_STATE_DIR/subagents.log"
