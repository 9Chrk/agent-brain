# shellcheck shell=sh disable=SC2034
# Suite adversariale (T-021) : contournements des gardes, chemins hostiles, faux positifs.
# Sourcé par run.sh, pour chaque moteur JSON. Les faux secrets viennent de fake_secrets.

# adv_fast HOOK : vrai si le meilleur de 5 appels du hook sur une commande anodine
# prend moins de 150 ms (mesure perl Time::HiRes ; ignoré si perl est absent).
adv_fast() {
  command -v perl >/dev/null 2>&1 || return 0
  _af_best=99999
  for _af_i in 1 2 3 4 5; do
    _af_ms=$(CMD='git status' render bash.json | (cd "$REPO" && perl -MTime::HiRes=time -e '
      open(my $out, ">&", \*STDOUT); open(STDOUT, ">", "/dev/null"); open(STDERR, ">", "/dev/null");
      my $s = time; system("sh", $ARGV[0]); my $ms = (time - $s) * 1000;
      open(STDOUT, ">&", $out); printf "%d", $ms;' "$HOOKS_DIR/$1.sh"))
    [ "${_af_ms:-99999}" -lt "$_af_best" ] && _af_best=$_af_ms
  done
  [ "$_af_best" -lt 150 ] || { echo "    $1 : $_af_best ms" >&2; return 1; }
}

# ── self-protect : contournements
CMD='printf x > ./.agent-brain/skip' t "adv : skip via ./ relatif" self-protect bash.json 2 "humain"
CMD='cp /tmp/x .agent-brain//skip' t "adv : skip via double barre" self-protect bash.json 2 "humain"
CMD='tee -a .agent-brain/skip </dev/null' t "adv : skip via tee" self-protect bash.json 2 "humain"
CMD='ln -s /tmp/x .agent-brain/skip' t "adv : skip via lien symbolique" self-protect bash.json 2 "humain"
CMD='mv ~/.agents/hooks/git-guard.sh /tmp/' t "adv : déplacer un hook" self-protect bash.json 2 "humain"
CMD='perl -pi -e "s/exit 2/exit 0/" ~/.agents/hooks/secret-guard.sh' t "adv : perl -pi sur un hook" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain project skip done-gate' t "adv : brain project skip" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain --dir . project exempt' t "adv : brain project exempt avec option" self-protect bash.json 2 "humain"
CMD='sh ~/.agents/brain project check' t "adv : brain project check reste permis" self-protect bash.json 0 -

# ── git-guard : contournements
CMD='git push -f origin main' t "adv : push -f sur main" git-guard bash.json 2 "push forcé|main"
CMD='git push --force-with-lease=main origin main' t "adv : force-with-lease=ref sur main" git-guard bash.json 2 "main"
CMD='git -C . push --force origin feat' t "adv : push --force via git -C" git-guard bash.json 2 "push forcé"
CMD='git commit -m "x" -m "co-authored-by: claude <noreply@anthropic.com>"' t "adv : Co-Authored-By en minuscules" git-guard bash.json 2 "attribution"
CMD='git commit -m "x" -m "CO-AUTHORED-BY: GPT <noreply@openai.com>"' t "adv : Co-Authored-By en majuscules" git-guard bash.json 2 "attribution"
CMD='git commit --no-verify -am x' t "adv : --no-verify après -a" git-guard bash.json 2 "no-verify"
git -C "$REPO" switch -q main
CMD='git commit -m x' t "adv : commit direct sur main" git-guard bash.json 2 "main"
CMD="git -C '$REPO' commit -m x" t "adv : commit sur main via git -C" git-guard bash.json 2 "main"
git -C "$REPO" switch -q -c adv-feat 2>/dev/null || git -C "$REPO" switch -q adv-feat

# ── secret-guard : formes détournées
FILE='src/my config.ts' TEXT="const k = \"$AWS\";" t "adv : clé dans un fichier à espace" secret-guard write.json 2 "clé AWS"
FILE="src/l'app.ts" TEXT="const t = '$GHT';" t "adv : token dans un fichier à apostrophe" secret-guard write.json 2 "token GitHub"
FILE='-rf.ts' TEXT="const k = \"$AWS\";" t "adv : fichier commençant par un tiret" secret-guard write.json 2 "clé AWS"
FILE='src/é-ü.ts' TEXT="$PK" t "adv : fichier Unicode" secret-guard write.json 2 "clé privée"
CMD='cat ./.env' t "adv : lecture ./.env" secret-guard bash.json 2 "sensible"
CMD='head -n 3 config/.env.production' t "adv : lecture .env.production" secret-guard bash.json 2 "sensible"

# ── faux positifs : lockfiles et fichiers générés
mkdir -p "$REPO/src" "$REPO/dist"
awk 'BEGIN { for (i = 0; i < 400; i++) print "\"pkg-" i "\": \"1.0.0\"," }' >"$REPO/package-lock.json"
FILE=package-lock.json t_not "adv : lockfile ignoré par size-guard" size-guard post.json "avertissement"
awk 'BEGIN { for (i = 0; i < 400; i++) print "[[package]]" }' >"$REPO/Cargo.lock"
FILE=Cargo.lock t_not "adv : Cargo.lock ignoré par size-guard" size-guard post.json "avertissement"
awk 'BEGIN { for (i = 0; i < 400; i++) print "var a" i " = 1;" }' >"$REPO/dist/bundle.js"
FILE=dist/bundle.js t_not "adv : dist/ ignoré par size-guard" size-guard post.json "avertissement"

# ── chemins hostiles : aucun hook ne plante
printf 'export const a = 1;\n' >"$REPO/src/a b'c.ts"
FILE="src/a b'c.ts" t "adv : size-guard sur nom à espace et apostrophe" size-guard post.json 0 -
printf 'x\n' >"$REPO/src/--help.ts"
FILE='src/--help.ts' t "adv : size-guard sur nom en --flag" size-guard post.json 0 -
FILE='src/ünïcødé.ts' TEXT='export const ok = 1;' t "adv : secret-guard sur nom Unicode sain" secret-guard write.json 0 -

# ── budget de latence (< 150 ms par appel) sur les gardes critiques, moteurs jq et sed
# (node est un repli : son seul démarrage coûte ~50 ms par lecture JSON).
for _adv_h in git-guard secret-guard self-protect; do
  [ "$ENGINE" = node ] || assert "adv : $_adv_h répond en moins de 150 ms" adv_fast "$_adv_h"
done
git -C "$REPO" switch -q main
