#!/usr/bin/env bash
# train_one.sh <name> <base dir> <reference BF16 gguf> <pieces.jsonl> [ENV=value...]
set -uo pipefail
cd "$(dirname "$0")"
source env.sh
name=$1 base=$2 ref=$3 pieces=$4; shift 4
out=$M/$name
env "$@" $PY train.py $M/$base $pieces $out > train_$name.log 2>&1 \
  && $PY to_gguf.py $M/$base $M/$ref $out $out-BF16.gguf >> train_$name.log \
  && LD_LIBRARY_PATH= $LLAMA/llama-quantize $out-BF16.gguf $out-Q8_0.gguf Q8_0 >> train_$name.log 2>&1 \
  && echo "trained $name" || echo "FAILED $name"
