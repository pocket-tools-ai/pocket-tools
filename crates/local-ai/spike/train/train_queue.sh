#!/usr/bin/env bash
# The three base models on the masked examples, once process $1 (a training
# already on the GPU) has ended.
set -uo pipefail
cd "$(dirname "$0")"
source env.sh
while [ -n "${1:-}" ] && kill -0 "$1" 2> /dev/null; do sleep 30; done
train() { # name base reference-gguf pieces extra-env...
  local name=$1 base=$2 ref=$3 pieces=$4; shift 4
  [[ -z "${ONLY:-}" || " $ONLY " == *" $name "* ]] || return 0
  local out=$M/$name
  env "$@" $PY train.py $base $pieces $out > train_$name.log 2>&1 \
    && $PY to_gguf.py $base $ref $out $out-BF16.gguf >> train_$name.log \
    && LD_LIBRARY_PATH= $LLAMA/llama-quantize $out-BF16.gguf $out-Q8_0.gguf Q8_0 >> train_$name.log 2>&1 \
    && echo "trained $name" || echo "FAILED $name"
}
# Others train this model 1-3 epochs at 1e-5 to 5e-5; ours at 12 and 1e-4
# knew its examples by heart by the fifth. The same with and without masking.
SHORT="EPOCHS=3 LR=5e-5 FREEZE_EMBEDDINGS=1"
train fg-short $M/functiongemma-270m-it $M/functiongemma-270m-it-BF16.gguf train_pieces_jq_ab.jsonl $SHORT
train fg-short-masked $M/functiongemma-270m-it $M/functiongemma-270m-it-BF16.gguf train_pieces_jq_masked.jsonl $SHORT
train qwen-short-masked $M/qwen3-0.6b $M/Qwen3-0.6B-BF16.gguf train_pieces_jq_masked_qwen.jsonl EPOCHS=2 LR=1e-4 LORA=64 ATTN=sdpa
train lfm-short-masked $M/lfm2.5-350m $M/LFM2.5-350M-BF16.gguf train_pieces_jq_masked_lfm.jsonl $SHORT ATTN=sdpa
