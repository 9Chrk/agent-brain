# shellcheck shell=sh
# Détection de secrets partagée (secret-guard, prompt-router). Ne renvoie jamais la
# valeur trouvée : seulement le type de secret, pour ne rien recopier dans les journaux.

# ab_secret_patterns : motifs ERE « nom<TAB>regex » des secrets à fort niveau de confiance.
# Chaque préfixe exige une frontière à gauche : « risk-… », « task-… » ou « EASTASIA… »
# sont des mots ordinaires, pas des clés.
ab_secret_patterns() {
  cat <<'EOF'
clé privée	-----BEGIN ([A-Z]+ )*PRIVATE KEY-----
clé AWS	(^|[^A-Za-z0-9_-])(AKIA|ASIA)[0-9A-Z]{16}([^0-9A-Za-z]|$)
token GitHub	(^|[^A-Za-z0-9_-])(gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{50,})
clé Anthropic	(^|[^A-Za-z0-9_-])sk-ant-[A-Za-z0-9_-]{20,}
clé OpenAI	(^|[^A-Za-z0-9_-])sk-(proj-|svcacct-)?[A-Za-z0-9_-]{32,}
token Slack	(^|[^A-Za-z0-9_-])xox[abprs]-[A-Za-z0-9-]{10,}
clé Google	(^|[^A-Za-z0-9_-])AIza[0-9A-Za-z_-]{35}
clé Stripe	(^|[^A-Za-z0-9_-])(sk|rk)_live_[0-9A-Za-z]{20,}
token GitLab	(^|[^A-Za-z0-9_-])glpat-[0-9A-Za-z_-]{20,}
token npm	(^|[^A-Za-z0-9_-])npm_[A-Za-z0-9]{36}
clé SendGrid	(^|[^A-Za-z0-9_-])SG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}
EOF
}

# ab_find_secret : lit un texte sur stdin et affiche le type du premier secret trouvé.
# Code de retour 0 si un secret est détecté, 1 sinon.
ab_find_secret() {
  _afs_text=$(cat)
  [ -n "$_afs_text" ] || return 1
  _afs_tab=$(printf '\t')
  _afs_found=$(ab_secret_patterns | while IFS="$_afs_tab" read -r _afs_name _afs_re; do
    if printf '%s\n' "$_afs_text" | grep -Eq -- "$_afs_re"; then
      printf '%s\n' "$_afs_name"
      break
    fi
  done)
  [ -n "$_afs_found" ] || return 1
  printf '%s\n' "$_afs_found"
}

# ab_generic_secret : repère une affectation littérale suspecte (password = "…", api_key: "…")
# en écartant les valeurs d'exemple. Sert d'avertissement, pas de blocage.
ab_generic_secret() {
  grep -Ei -- "(api[_-]?key|secret|passw(or)?d|access[_-]?token|auth[_-]?token)[\"']?[[:space:]]*[:=][[:space:]]*[\"'][^\"'[:space:]]{12,}[\"']" |
    grep -Eiv -- '(example|exemple|changeme|your[_-]|xxxx|placeholder|dummy|fake|test|<[^>]*>|\$\{|\{\{|process\.env|os\.environ|getenv)' |
    head -n 1 | grep -q .
}

# ab_sensitive_path : vrai si le chemin désigne un fichier secret (.env, clés privées,
# trousseaux). Les modèles d'exemple (.env.example, .sample, .template) sont permis.
ab_sensitive_path() {
  _asp=${1##*/}
  case "$_asp" in
    .env.example | .env.sample | .env.template | .env.dist | *.pub) return 1 ;;
    .env | .env.* | *.env) return 0 ;;
    id_rsa | id_dsa | id_ecdsa | id_ed25519 | ?*.pem | ?*.key | ?*.p12 | ?*.pfx | ?*.jks | ?*.keystore) return 0 ;;
    .netrc | .pgpass | credentials | credentials.json | service-account*.json) return 0 ;;
  esac
  case "$1" in */.ssh/config | */.ssh/known_hosts | */.ssh/known_hosts.old) return 1 ;; esac
  case "$1" in */.ssh/* | */.aws/credentials | */.gnupg/*) return 0 ;; esac
  return 1
}
