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
# Pull qui ramène des commits + profil présent : brain apply --no-hooks est relancé.
printf "#!/bin/sh\nprintf '%%s\\n' \"\$*\" >'%s/brain-called'\n" "$SANDBOX" >"$SANDBOX/clone/brain"
: >"$SANDBOX/profile.conf"
git -C "$SANDBOX/clone" add brain && git -C "$SANDBOX/clone" -c user.email=t@e -c user.name=t commit -q -m three && git -C "$SANDBOX/clone" push -q origin HEAD:main 2>/dev/null
BRAIN_PROFILE="$SANDBOX/profile.conf" t "pull puis apply" sy-session-start session-start.json 0 -
i=0
while [ ! -f "$SANDBOX/brain-called" ] && [ $i -lt 20 ]; do
  i=$((i + 1))
  sleep 1
done
assert "sy-session-start : brain apply --no-hooks relancé après un pull" grep -qx "apply --no-hooks" "$SANDBOX/brain-called"
# Rien de nouveau : pas de second apply.
rm -f "$SANDBOX/brain-called"
BRAIN_PROFILE="$SANDBOX/profile.conf" t "pull sans nouveauté" sy-session-start session-start.json 0 -
sleep 2
assert "sy-session-start : pas d'apply sans nouveau commit" test ! -f "$SANDBOX/brain-called"
unset BRAIN_PROFILE
