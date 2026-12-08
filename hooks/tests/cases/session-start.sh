# shellcheck shell=sh disable=SC2034
# Cas de test de sy-session-start (sourcé par run.sh).
export AGENT_BRAIN_NO_PULL=1
printf 'x\n' >"$REPO/a.rs"
t "contexte de base" sy-session-start session-start.json 0 '"hookEventName":"SessionStart".*Branche : main.*a\.rs.*docs/plan/ absent.*DA : aucune'
mkdir -p "$REPO/docs/plan" "$REPO/docs/design"
printf -- '---\nphase: 3\n---\n' >"$REPO/docs/plan/phases.md"
printf -- '---\nstatus: brouillon\n---\n' >"$REPO/docs/design/DA.md"
t "phase et DA" sy-session-start session-start.json 0 'phase courante : 3.*statut « brouillon »'
printf -- '---\nphase: 1\nmode: leger\n---\n' >"$REPO/docs/plan/phases.md"
t "mode léger signalé" sy-session-start session-start.json 0 'phase courante : 1 .mode léger'
printf -- '---\nphase: 3\n---\n' >"$REPO/docs/plan/phases.md"
printf '#!/bin/sh\necho "Fiche Synapse : projet de test"\n' >"$SANDBOX/sy" && chmod +x "$SANDBOX/sy"
SY_BIN="$SANDBOX/sy" t "fiche Synapse incluse" sy-session-start session-start.json 0 "Fiche Synapse"
mkdir -p "$REPO/.agent-brain" && : >"$REPO/.agent-brain/exempt"
t "projet exempté signalé" sy-session-start session-start.json 0 "EXEMPTÉ"
rm -f "$REPO/.agent-brain/exempt"
printf 'EXEMPT_PATHS="*/%s/*"\n' "$(basename "$REPO")" >"$AGENTS_HOME/brain.conf"
t "exemption via brain.conf" sy-session-start session-start.json 0 "EXEMPTÉ"
rm -f "$AGENTS_HOME/brain.conf"
mkdir -p "$HOME/.config/agent-brain"
printf 'EXEMPT_PATHS=*/%s/*\n' "$(basename "$REPO")" >"$HOME/.config/agent-brain/hooks.conf"
t "exemption via ~/.config/agent-brain/hooks.conf" sy-session-start session-start.json 0 "EXEMPTÉ"
rm -f "$HOME/.config/agent-brain/hooks.conf"
SY_CHILD=1 t_not "agent enfant : silence" sy-session-start session-start.json "Branche"
# Sous le sh de macOS (bash 3.2), une affectation placée devant un appel de fonction
# persiste après l'appel : on remet donc à zéro les variables posées plus haut.
unset AGENT_BRAIN_NO_PULL SY_CHILD SY_BIN
git init -q --bare -b main "$SANDBOX/brain.git" && git clone -q "$SANDBOX/brain.git" "$SANDBOX/clone" 2>/dev/null
git -C "$SANDBOX/clone" -c user.email=t@e -c user.name=t commit -q --allow-empty -m one && git -C "$SANDBOX/clone" push -q origin HEAD:main 2>/dev/null
rm -rf "$AGENTS_HOME" && git clone -q -b main "$SANDBOX/brain.git" "$AGENTS_HOME" 2>/dev/null
git -C "$SANDBOX/clone" -c user.email=t@e -c user.name=t commit -q --allow-empty -m two && git -C "$SANDBOX/clone" push -q origin HEAD:main 2>/dev/null
t "pull silencieux" sy-session-start session-start.json 0 -
i=0
while [ "$(git -C "$AGENTS_HOME" log --oneline 2>/dev/null | wc -l | tr -d ' ')" != 2 ] && [ $i -lt 20 ]; do
  i=$((i + 1))
  sleep 1
done
assert "sy-session-start : ~/.agents mis à jour (ff-only)" test "$(git -C "$AGENTS_HOME" log --oneline | wc -l | tr -d ' ')" = 2
# Le pull a ramené le CLI brain : le hook délègue désormais à `brain update`, en arrière-plan.
printf "#!/bin/sh\nprintf '%%s\\n' \"\$*\" >'%s/brain-called'\n" "$SANDBOX" >"$SANDBOX/clone/brain"
git -C "$SANDBOX/clone" add brain && git -C "$SANDBOX/clone" -c user.email=t@e -c user.name=t commit -q -m three && git -C "$SANDBOX/clone" push -q origin HEAD:main 2>/dev/null
t "pull du CLI brain" sy-session-start session-start.json 0 -
i=0
while [ ! -f "$AGENTS_HOME/brain" ] && [ $i -lt 20 ]; do
  i=$((i + 1))
  sleep 1
done
t "délégation à brain update" sy-session-start session-start.json 0 -
i=0
while [ ! -f "$SANDBOX/brain-called" ] && [ $i -lt 20 ]; do
  i=$((i + 1))
  sleep 1
done
assert "sy-session-start : brain update lancé" grep -qx "update" "$SANDBOX/brain-called"
# Notes de la mise à jour précédente : dites une fois dans le contexte, puis effacées.
printf -- '- agent-brain à jour (abc1234) et réappliqué\n' >"$AB_STATE_DIR/update-note"
AGENT_BRAIN_NO_PULL=1 t "note de mise à jour signalée" sy-session-start session-start.json 0 "Mises à jour automatiques.*abc1234"
AGENT_BRAIN_NO_PULL=1 t_not "note dite une seule fois" sy-session-start session-start.json "abc1234"

# Note volumineuse (> 10 lignes) : consommation atomique, bornée à 10 lignes et nettoyée.
_i=1
: >"$AB_STATE_DIR/update-note"
while [ "$_i" -le 15 ]; do
  printf -- '- ligne-%s\n' "$_i" >>"$AB_STATE_DIR/update-note"
  _i=$((_i + 1))
done
AGENT_BRAIN_NO_PULL=1 t "note volumineuse bornée à 10 lignes" sy-session-start session-start.json 0 "ligne-1.*ligne-10"
assert "update-note consommé sans résidu temporaire" test ! -e "$AB_STATE_DIR/update-note"
AGENT_BRAIN_NO_PULL=1 t_not "ligne-15 tronquée et absente au tour suivant" sy-session-start session-start.json "ligne-15"

# Détachement de sync_brain : un `brain` lent ou lisant stdin ne bloque pas le hook.
cat <<'EOS' >"$AGENTS_HOME/brain"
#!/bin/sh
cat >/dev/null
sleep 2
EOS
chmod +x "$AGENTS_HOME/brain"
_t0=$(date +%s)
t "sync_brain détaché ne bloque pas session-start" sy-session-start session-start.json 0 "Branche : main"
_t1=$(date +%s)
assert "session-start non bloquant même avec brain lent" test "$((_t1 - _t0))" -lt 2
unset AGENT_BRAIN_NO_PULL
