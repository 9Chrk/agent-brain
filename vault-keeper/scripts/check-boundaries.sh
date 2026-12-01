#!/usr/bin/env bash
# Vérifie les frontières de sécurité qui ne sont pas couvertes par le compilateur.
# Complète : clippy (disallowed-methods/types), cargo-deny (wrappers), lints (unsafe = forbid).
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0
err() { echo "✗ $*"; fail=1; }

# 1. Les exceptions clippy (`allow`/`expect(clippy::disallowed_*)`) ne sont permises que dans
#    les crates propriétaires d'une frontière — ou dans le code de test (module `#[cfg(test)]` final).
owners="vk-vault vk-queue vk-config vk-onboarding vk-llm vk-agents"
while IFS= read -r f; do
  crate=$(echo "$f" | cut -d/ -f2)
  case " $owners " in *" $crate "*) continue;; esac
  case "$f" in */tests.rs|*/tests/*) continue;; esac
  # lignes d'exception situées hors d'un `mod tests` final précédé de #[cfg(test)]
  bad=$(awk '
    /#\[cfg\(test\)\]/ { in_cfg_test=1; next }
    in_cfg_test && /^[[:space:]]*(#\[.*\][[:space:]]*)*(pub(\([^)]*\))?[[:space:]]+)?mod[[:space:]]+tests([[:space:]]|\{|;|$)/ { exit }
    in_cfg_test && /^[[:space:]]*$/ { next }
    in_cfg_test && /^[[:space:]]*#\[/ { next }
    { in_cfg_test=0 }
    /(allow|expect)[[:space:]]*\([^)]*clippy::disallowed_/ { print FILENAME":"NR": "$0 }
  ' "$f")
  [ -n "$bad" ] && err "exception de frontière hors crate propriétaire : $bad"
done < <(find crates app/src-tauri/src -path '*/src/*.rs' -o -path '*/tests/*.rs' -o -path 'app/src-tauri/src/*.rs' 2>/dev/null | sort -u)

# 2. Seul vk-llm contient du code réseau (ureq / sockets) hors tests.
if grep -rn --include=*.rs -E '\bureq::|TcpStream|UdpSocket|TcpListener|UnixStream|UnixDatagram|tokio::net' crates app/src-tauri/src --exclude-dir=tests | grep -v '^crates/vk-llm/' | grep -v '/tests\.rs:' ; then
  err "code réseau hors vk-llm"
fi

# 2b. Seul vk-system interroge l'OS (thermique, CPU, batterie), en lecture seule.
if grep -rn --include=*.rs -E '\b(sysinfo|objc2_foundation|starship_battery)::' crates app/src-tauri/src | grep -v '^crates/vk-system/' ; then
  err "sonde système hors vk-system"
fi

# 3. Seul vk-agents lance des sous-process.
if grep -rn --include=*.rs -E '\b(process::Command|Command::new|tokio::process)\b' crates app/src-tauri/src | grep -v '^crates/vk-agents/' | grep -v -E '/tests(\.rs|/)' ; then
  err "sous-process hors vk-agents"
fi

# 4. Interface : pas de HTML brut, pas d'URL distante, pas d'eval.
if [ -d app/ui/src ]; then
  grep -rn -E 'dangerouslySetInnerHTML|innerHTML\s*=|eval\(|new Function\(' app/ui/src && err "HTML brut / eval dans l'UI"
  grep -rn -E "https?://" app/ui/src --include=*.ts --include=*.tsx --include=*.css | grep -v -E '127\.0\.0\.1|localhost|placeholder=|generated/.*ts-rs|mock\.ts' && err "URL distante dans l'UI"
  grep -rn --exclude-dir=node_modules --exclude-dir=dist -E "fonts\.googleapis|cdn\.|unpkg|jsdelivr" app/ui app/ui/index.html 2>/dev/null && err "ressource distante (CDN / polices)"
fi

# 5. CSP stricte et aucune permission réseau / shell exposée au front.
if [ -f app/src-tauri/tauri.conf.json ]; then
  grep -q "connect-src ipc: http://ipc.localhost" app/src-tauri/tauri.conf.json || err "CSP connect-src non conforme"
  grep -rn -E '"(http|shell|updater|opener):' app/src-tauri/capabilities && err "permission http/shell/updater exposée au front"
fi

# 6. Aucun secret commité.
if git ls-files -z 2>/dev/null | xargs -0 grep -n -I -E 'sk-(ant-|proj-)?[A-Za-z0-9_-]{24,}|gh[pousr]_[A-Za-z0-9]{30,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----' 2>/dev/null | grep -v -E '(tests?\.rs|/tests/|redact\.rs|check-boundaries\.sh|SECURITY\.md|docs/)'; then
  err "secret potentiel commité"
fi

# 7. Profil release : panic = "unwind" obligatoire (jamais "abort", sinon catch_unwind ne rattrape rien).
release_panic=$(awk '
  /^\[profile\.release\][[:space:]]*(#.*)?$/ { in_rel=1; next }
  /^\[/ { in_rel=0 }
  in_rel {
    sub(/#.*/, "")
    if ($0 ~ /^[[:space:]]*panic[[:space:]]*=/) {
      sub(/^[[:space:]]*panic[[:space:]]*=[[:space:]]*/, "")
      gsub(/[[:space:]]/, "")
      print
    }
  }
' Cargo.toml)
if [ "$release_panic" != '"unwind"' ]; then
  err "Cargo.toml [profile.release] doit définir panic = \"unwind\" (trouvé : ${release_panic:-absent})"
fi

[ $fail -eq 0 ] && echo "✓ frontières respectées"
exit $fail
