# Analyse heuristique des fonctions d'un fichier source (utilisée par size-guard).
# Variables : lang = py | brace | sh ; words = mots français (séparés par des espaces).
# Sortie : « func <nom> <ligne> <longueur> <documentée 0|1> » et « fr <identifiant> <ligne> ».

function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }

# is_comment : vrai si la ligne (déjà nettoyée) est un commentaire ou une fin de docstring.
function is_comment(s) {
  return s ~ /^(\/\/|\/\*|\*|#[^!\[]|#$|"""|''')/ || s ~ /\*\/$/
}

# strip_code : retire chaînes et commentaires de fin de ligne avant de compter les accolades.
function strip_code(s) {
  gsub(/"([^"\\]|\\.)*"/, "\"\"", s); gsub(/'([^'\\]|\\.)*'/, "''", s); gsub(/`[^`]*`/, "``", s)
  sub(/\/\/.*$/, "", s)
  if (lang == "sh") sub(/(^|[ \t])#.*$/, "", s)
  return s
}

# fn_name : nom de la fonction déclarée sur la ligne, ou chaîne vide.
function fn_name(s, m) {
  if (lang == "py") { if (match(s, /^(async[ \t]+)?def[ \t]+[A-Za-z_][A-Za-z0-9_]*/)) { m = substr(s, RSTART, RLENGTH); sub(/.*def[ \t]+/, "", m); return m } return "" }
  if (lang == "sh") { if (match(s, /^(function[ \t]+)?[A-Za-z_][A-Za-z0-9_]*[ \t]*\(\)/)) { m = substr(s, RSTART, RLENGTH); sub(/^function[ \t]+/, "", m); sub(/[ \t]*\(\)$/, "", m); return m } return "" }
  if (match(s, /(^|[^A-Za-z0-9_])fn[ \t]+[A-Za-z_][A-Za-z0-9_]*/)) { m = substr(s, RSTART, RLENGTH); sub(/.*fn[ \t]+/, "", m); return m }
  if (match(s, /^func[ \t]+(\([^)]*\)[ \t]*)?[A-Za-z_][A-Za-z0-9_]*/)) { m = substr(s, RSTART, RLENGTH); sub(/.*[ \t)]/, "", m); return m }
  if (match(s, /function[ \t]*\*?[ \t]*[A-Za-z_$][A-Za-z0-9_$]*/)) { m = substr(s, RSTART, RLENGTH); sub(/function[ \t]*\*?[ \t]*/, "", m); return m }
  if (match(s, /(const|let|var)[ \t]+[A-Za-z_$][A-Za-z0-9_$]*[ \t]*(:[^=]+)?=[ \t]*(async[ \t]*)?(\([^)]*\)|[A-Za-z_$][A-Za-z0-9_$]*)[ \t]*(:[^=]+)?=>/)) {
    m = substr(s, RSTART, RLENGTH); sub(/^(const|let|var)[ \t]+/, "", m); sub(/[^A-Za-z0-9_$].*$/, "", m); return m }
  if (s ~ /^((public|private|protected|static|async|override|readonly|get|set)[ \t]+)*[A-Za-z_$][A-Za-z0-9_$]*[ \t]*(<[^>]*>)?\([^;]*\)[ \t]*(:[^{;]+)?\{[ \t]*$/) {
    m = s; sub(/^((public|private|protected|static|async|override|readonly|get|set)[ \t]+)*/, "", m); sub(/[^A-Za-z0-9_$].*$/, "", m)
    if (m !~ /^(if|for|while|switch|catch|return|else|function|do|try|with)$/) return m }
  return ""
}

# check_french : signale un identifiant accentué ou composé de mots français courants.
function check_french(id, n, parts, i, w) {
  if (id in seen) return
  seen[id] = 1
  if (id ~ /[àâäçéèêëîïôöùûüÿœæÀÂÇÉÈÊËÎÏÔÖÙÛÜ]/) { print "fr " id " " NR; return }
  w = id; gsub(/[A-Z]/, "_&", w); w = tolower(w)
  n = split(w, parts, /[_0-9]+/)
  for (i = 1; i <= n; i++) if (parts[i] != "" && (" " words " ") ~ (" " parts[i] " ")) { print "fr " id " " NR; return }
}

# close_py : ferme les fonctions Python dont l'indentation est ≥ à celle de la ligne.
function close_py(ind, end) {
  while (top > 0 && ind <= sind[top]) { emit(top, end); top-- }
}

function emit(i, end) { print "func " sname[i] " " sline[i] " " (end - sline[i] + 1) " " sdoc[i] }

BEGIN { top = 0; depth = 0; prevdoc = 0; lastline = 0 }
{
  raw = $0; line = trim(raw)
  if (line == "") next
  ind = match(raw, /[^ \t]/) - 1
  if (lang == "py") {
    close_py(ind, lastline)
    if (pending) { sdoc[top] = sdoc[top] || (line ~ /^("""|''')/); pending = 0 }
  }
  name = fn_name(line)
  if (name != "") {
    check_french(name)
    top++; sname[top] = name; sline[top] = NR; sdoc[top] = prevdoc; sind[top] = ind; sbase[top] = depth; sopen[top] = 0
    if (lang == "py") pending = 1
  }
  if (match(line, /(let|const|var|struct|class|enum|interface|type|trait)[ \t]+(mut[ \t]+)?[A-Za-z_$][^ \t=:;(<{,]*/)) {
    id = substr(line, RSTART, RLENGTH); sub(/^[a-z]+[ \t]+(mut[ \t]+)?/, "", id); check_french(id)
  }
  if (lang != "py") {
    code = strip_code(line)
    depth += gsub(/\{/, "{", code) - gsub(/\}/, "}", code)
    for (i = top; i > 0; i--) if (depth > sbase[i]) sopen[i] = 1
    while (top > 0 && sopen[top] && depth <= sbase[top]) { emit(top, NR); top-- }
    while (top > 0 && !sopen[top] && NR - sline[top] > 2) top--
  }
  if (line !~ /^(@|#\[)/) prevdoc = is_comment(line) ? 1 : 0
  lastline = NR
}
END { if (lang == "py") close_py(-1, lastline) }
