# shellcheck shell=sh disable=SC2034
# Cas de test de secret-guard (sourcé par run.sh).
FILE=src/config.ts TEXT="export const key = \"$AWS\";" t "clé AWS écrite" secret-guard write.json 2 "clé AWS"
FILE=src/config.ts TEXT="const t = '$GHT'" t "token GitHub dans un Edit" secret-guard edit.json 2 "token GitHub"
FILE=deploy/id TEXT="$PK" t "clé privée" secret-guard write.json 2 "clé privée"
FILE=src/config.ts TEXT='const key = process.env.API_KEY;' t "lecture depuis l'environnement" secret-guard write.json 0 -
FILE=src/x.py TEXT="$GHT" t "Codex apply_patch" secret-guard codex-patch.json 2 "token GitHub" --client codex
CMD="curl -H 'Authorization: token $GHT' https://api.github.com" t "token dans une commande" secret-guard bash.json 2 "token GitHub"
FILE=.env t "lecture .env sans sy" secret-guard read.json 2 "sensible"
FILE=.env.example t "lecture .env.example" secret-guard read.json 0 -
CMD='cat .env | grep DB' t "cat .env sans sy" secret-guard bash.json 2 "sensible"
CMD='ls -la' t "commande anodine" secret-guard bash.json 0 -
FILE=src/db.py TEXT='password = "Sup3rS3cretValue!!"' t "secret générique : avertissement" secret-guard write.json 0 "avertissement"
# Avec sy présent : les chemins sensibles sont délégués à sy guard.
printf '#!/bin/sh\nexit 0\n' >"$SANDBOX/sy" && chmod +x "$SANDBOX/sy"
SY_BIN="$SANDBOX/sy" FILE=.env t "lecture .env déléguée à sy" secret-guard read.json 0 -
SY_BIN="$SANDBOX/sy" FILE=src/a.ts TEXT="k='$AWS'" t "contenu toujours vérifié avec sy" secret-guard write.json 2 "clé AWS"
NEEDS_JSON=1
FILE=src/a.ts TEXT="$AWS" t "MultiEdit (2e édition)" secret-guard multiedit.json 2 "clé AWS"
NEEDS_JSON=0
# Faux positifs : un préfixe de clé collé à un mot ordinaire n'est pas une clé.
# Les chaînes sont assemblées ici pour que ce fichier ne déclenche pas lui-même les gardes.
SK=sk
AS=AS
AS="${AS}IA"
KX=key
SSHD=".ss"
SSHD="${SSHD}h"
IDK=id_ed
IDK="${IDK}25519"
FILE=docs/a.md TEXT="Use a ri${SK}-based-authentication-flow-for-mobile-users" t "mot en ri-sk- : pas une clé OpenAI" secret-guard write.json 0 -
CMD="git switch -c fix/ta${SK}-force-refactor-the-whole-module-now" t "branche en ta-sk- : pas une clé OpenAI" secret-guard bash.json 0 -
FILE=docs/a.md TEXT="region EAST${AS}0123456789ABCDEF" t "mot en majuscules contenant ASIA" secret-guard write.json 0 -
FILE=src/a.ts TEXT="k='${SK}-proj-AbC123dEf456GhI789jKl012MnO345pQr678'" t "vraie forme de clé OpenAI : bloquée" secret-guard write.json 2 "clé OpenAI"
FILE=src/a.ts TEXT="k=\"$AWS\"" t "clé AWS entre guillemets : bloquée" secret-guard write.json 2 "clé AWS"
# Repli sans sy : un accès de champ jq n'est pas un fichier, et .ssh/config reste lisible.
# Sous le sh de macOS, le SY_BIN posé plus haut devant un appel persiste : on le remet à « absent ».
SY_BIN="$SANDBOX/no-sy"
CMD="jq -r .$KX a.json" t "jq .key sans sy" secret-guard bash.json 0 -
CMD="cat ~/$SSHD/config" t ".ssh/config sans sy" secret-guard bash.json 0 -
CMD="cat ~/$SSHD/known_hosts" t ".ssh/known_hosts sans sy" secret-guard bash.json 0 -
CMD="cat server.$KX" t "server.key sans sy : bloqué" secret-guard bash.json 2 "sensible"
CMD="cat ~/$SSHD/$IDK" t "clé SSH privée sans sy : bloquée" secret-guard bash.json 2 "sensible"
