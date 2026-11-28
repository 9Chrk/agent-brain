#!/usr/bin/env bash
# Usage: run_lab.sh <label> <faults 0|1>
set -u
LAB=/home/antigravity/vk-lab
VK=/home/antigravity/9Chrk/agent-brain/vault-keeper/target/debug/vk
L=$1; F=$2
RES=$LAB/results/$L; rm -rf "$RES"; mkdir -p "$RES"
export VK_HOME=$LAB/home
pkill -f fake_llm.py 2>/dev/null; sleep 0.5
rm -rf "$VK_HOME/data" "$VK_HOME/logs"; rm -rf "$LAB/vault"; for d in 00-Inbox 01-Cours 02-Exercices 03-Examens 04-Administratif 05-Journal 06-Recettes 07-Pro; do mkdir -p "$LAB/vault/$d"; done
rm -f /tmp/fake_llm.jsonl
LOG=/tmp/fake_llm.jsonl FAULTS=$F nohup python3 $LAB/fake_llm.py >/dev/null 2>&1 &
sleep 1
cd $LAB
find corpus \( -type f -o -type l \) -print0 > $RES/files.lst
N=$(tr -cd '\0' < $RES/files.lst | wc -c); echo "fichiers: $N" | tee $RES/summary.txt
( time xargs -0 -n 50 $VK add < $RES/files.lst ) > $RES/add.log 2>&1
tail -n 4 $RES/add.log >> $RES/summary.txt
python3 -c "import subprocess,resource,time,sys;t=time.time();r=subprocess.run([sys.argv[1],'run','--max','5000'],stdout=open(sys.argv[2],'w'),stderr=subprocess.STDOUT);print('Elapsed s: %.1f exit=%d'%(time.time()-t,r.returncode));print('Maximum resident MB: %d'%(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss//1024))" $VK $RES/run.log > $RES/run.time 2>&1
grep -E "Elapsed|Maximum resident" $RES/run.time >> $RES/summary.txt
tail -n 3 $RES/run.log >> $RES/summary.txt
$VK queue --limit 5000 > $RES/queue.txt 2>&1
awk '{print $2}' $RES/queue.txt | sort | uniq -c | sort -rn >> $RES/summary.txt
cp /tmp/fake_llm.jsonl $RES/llm.jsonl 2>/dev/null
find vault -type f | sort > $RES/vault_files.txt
find vault -type f -name '*.md' | wc -l | sed 's/^/notes .md dans le coffre: /' >> $RES/summary.txt
pkill -f fake_llm.py
cat $RES/summary.txt
