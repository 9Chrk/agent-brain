# shellcheck shell=sh
# brain stats : synthèse des compteurs locaux des hooks (hooks-metrics.log).
# Module de brain : sourcé par le script brain, pas exécuté seul.

# stats_since N : date UTC (AAAA-MM-JJ) d'il y a N jours (BSD ou GNU date) ; vide si inconnue.
stats_since() {
  date -u -v-"$1"d +%Y-%m-%d 2>/dev/null || date -u -d "$1 days ago" +%Y-%m-%d 2>/dev/null || true
}

# cmd_stats [--days N] : blocages et avertissements par hook sur les N derniers jours (30 par défaut).
cmd_stats() {
  _cs_days=30
  while [ $# -gt 0 ]; do
    case "$1" in
      --days) [ $# -ge 2 ] || die "--days attend un nombre de jours"; _cs_days=$2; shift ;;
      --days=*) _cs_days=${1#--days=} ;;
      *) die "argument inconnu : $1 (brain stats [--days N])" ;;
    esac
    shift
  done
  case "$_cs_days" in '' | *[!0-9]*) die "--days attend un entier positif : $_cs_days" ;; esac
  _cs_log="${AB_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/agent-brain}/hooks-metrics.log"
  title "Compteurs des hooks · $_cs_days derniers jours"
  if [ ! -s "$_cs_log" ]; then
    say "  aucun compteur enregistré ($(tilde "$_cs_log"))."
    stats_footer
    return 0
  fi
  _cs_since=$(stats_since "$_cs_days")
  awk -v since="$_cs_since" '
    $1 >= since {
      h = $2; sub(/^hook=/, "", h); r = $3; sub(/^result=/, "", r)
      seen[h] = 1; if (r == "block") b[h]++; else if (r == "warn") w[h]++
      tb += (r == "block"); tw += (r == "warn")
    }
    END {
      if (!length(seen)) { print "  aucun événement sur la période."; exit }
      printf "  %-18s %9s %15s\n", "hook", "blocages", "avertissements"
      for (h in seen) printf "  %-18s %9d %15d\n", h, b[h], w[h] | "sort"
      close("sort")
      printf "  %-18s %9d %15d\n", "total", tb, tw
    }' "$_cs_log"
  stats_footer
}

# stats_footer : rappelle ce qui est compté et comment couper les compteurs.
stats_footer() {
  say ""
  say "  Compteurs locaux uniquement (date, hook, résultat ; ni contenu ni chemin), 2000 lignes au plus."
  say "  Pour les couper : export AGENT_BRAIN_NO_METRICS=1"
}
