#!/usr/bin/env bash
# eval.sh <model name> <set>...: the plan format's score on each set, routed as the engine would.
cd "$(dirname "$0")"
M=~/.cache/einesdebutxaca-models; B=../../../../target/spike-native/release/examples; name=$1; shift
mkdir -p runs
for set in "$@"; do
  ROUTE=1 SURE_TO_DECLINE=${SURE_TO_DECLINE:-0.9} EMBEDDER=$M/e5-small-twinsuns-q8_0.gguf THREADS=${THREADS:-8} VERBOSE=1 $B/plan_eval $set.jsonl $M/$name-${QUANT:-Q8_0}.gguf > runs/${name}_$set${TAG:-}.txt 2>&1
  echo "$name $set${TAG:-}: $(grep 'encerts' runs/${name}_$set${TAG:-}.txt | sed 's/^[^:]*: //; s/; càrrega[^,]*,/;/')"
done
