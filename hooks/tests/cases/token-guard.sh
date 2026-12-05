# shellcheck shell=sh disable=SC2034
# Cas de test de token-guard (sourcé par run.sh).
mkdir -p "$REPO/src/ui"
printf 'export const Btn = () => <button className="bg-[#ff0044] w-[37px] p-2" />;\n' >"$REPO/src/ui/Btn.tsx"
FILE=src/ui/Btn.tsx t "Tailwind arbitraire" token-guard post.json 0 "Btn.tsx:1"
printf '.card {\n  color: #1a1a1a;\n  margin: 13px;\n  border: 1px solid var(--border);\n}\n' >"$REPO/src/ui/card.css"
FILE=src/ui/card.css t "hex et px magiques" token-guard post.json 0 "card.css:2.*card.css:3"
FILE=src/ui/card.css t_not "1px toléré" token-guard post.json "card.css:4"
printf ':root {\n  --brand: #ff0044;\n  --space-3: 12px;\n}\n.a { color: var(--brand); }\n' >"$REPO/src/ui/vars.css"
FILE=src/ui/vars.css t_not "définitions de variables CSS" token-guard post.json "avertissement"
printf 'export const tokens = { brand: "#ff0044" };\n' >"$REPO/src/ui/tokens.ts"
FILE=src/ui/tokens.ts t_not "fichier de tokens / extension non front" token-guard post.json "avertissement"
printf 'const c = "rgb(10, 20, 30)";\n' >"$REPO/src/ui/theme.tsx"
FILE=src/ui/theme.tsx t_not "fichier theme exempté" token-guard post.json "avertissement"
