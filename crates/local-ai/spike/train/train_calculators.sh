#!/usr/bin/env bash
# Trains a filler per calculator on the same examples, and writes its GGUF.
set -euo pipefail
cd "$(dirname "$0")"
source env.sh
for c in ${CALCULATORS:-functions jq sql}; do
  out=$M/fg-eines-$c
  EPOCHS=12 LR=1e-4 $PY train.py $M/functiongemma-270m-it train_pieces_$c.jsonl $out > train_$c.log 2>&1
  $PY to_gguf.py $M/functiongemma-270m-it $M/functiongemma-270m-it-BF16.gguf $out $out-BF16.gguf >> train_$c.log
  LD_LIBRARY_PATH= $LLAMA/llama-quantize $out-BF16.gguf $out-Q8_0.gguf Q8_0 >> train_$c.log 2>&1
  echo "trained $c"
done
