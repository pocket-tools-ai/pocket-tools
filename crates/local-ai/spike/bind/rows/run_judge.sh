#!/usr/bin/env bash
# run_judge.sh <name> <train.jsonl> <epochs>: fine-tunes the small multilingual encoder as a row judge, then
# reports how it agrees with the reference judgements on the new phones' rows and how many of the 166 blind
# asks come out right with it deciding (glue from the richer declarations, names confirmed, no rules).
set -u
name=$1; train=$2; epochs=$3
here=$(cd "$(dirname "$0")" && pwd); bind=$(dirname "$here"); root=$(git -C "$here" rev-parse --show-toplevel)
S=/tmp/claude-1000/-home-guillem-projects-einesdebutxaca/d0446ed0-5799-4822-9b22-2eaf20827f04/scratchpad/bind; D=$S/../jev
source "$root/crates/local-ai/spike/train/env.sh"; export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1
py=$D/venv/bin/python; out=$D/rows/$name; mkdir -p "$out"
start=$(date +%s)
$py -I "$bind/encoder/train_pairs.py" $D/models/mdeberta-nli "$train" "$out/model" "$epochs" > "$out/train.log" 2>&1 || { echo "$name: training failed: $(tail -1 "$out/train.log")" >> "$here/results.txt"; exit 1; }
$py -I "$bind/encoder/score_pairs.py" "$out/model" "$here/test_new.jsonl" > "$out/probs.txt" 2> "$out/score.err"
unset LD_LIBRARY_PATH
{ echo "=== $name ($(wc -l < "$train") training rows, $epochs epochs, $(( $(date +%s) - start )) s)"
  node "$bind/encoder/fits_eval.cjs" "$here/test_new.keys" "$out/probs.txt" "$here/test_new_reference.json" "$out/judged.json" "$name as row judge, new phones"
  (cd "$bind" && FITS=model:$out/judged.json REFERS=model:$here/names_confirmed_new.json WHO=$here/who_new.json node glue_run.cjs $S sqle multi_4 multi_5 multi_6 multi_7 multi_8 | tail -1)
} >> "$here/results.txt" 2>&1
