#!/usr/bin/env bash
# Usage: run_lab.sh <label> <faults 0|1> [522|1500]
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 || ! $1 =~ ^[[:alnum:]_-]+$ || ! $2 =~ ^[01]$ || ! ${3:-522} =~ ^(522|1500)$ ]]; then
    echo "Usage : $0 <label> <faults 0|1> [522|1500]" >&2
    exit 2
fi

scripts=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
run=$(mktemp -d "${VK_LAB_ROOT:-${TMPDIR:-/tmp}}/vk-lab-$1.XXXXXXXX")
echo "Résultats : $run"
python3 "$scripts/gen_corpus.py" "$run/corpus" --count "${3:-522}"
exec python3 "$scripts/run_lab.py" "$run" "$2" "${3:-522}"
