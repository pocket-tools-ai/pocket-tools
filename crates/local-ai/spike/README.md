# Spike: local AI engine

Answers "IA local a Eines de Butxaca" (the design doc): can a FunctionGemma
270M, inside half a gigabyte with the embedding model, fill schemas from
other tools' queries well and fast enough on a phone? Results are in the
doc; this says how to run each experiment again.

Models live in `~/.cache/einesdebutxaca-models` (not in git):

- `e5-small-twinsuns-q8_0.gguf`: multilingual-e5-small, from
  `TwinSunsLLC/multilingual-e5-small-gguf` (the other conversions on Hugging
  Face load wrong or not at all).
- `functiongemma-270m-it-{Q8_0,Q4_K_M,BF16}.gguf` from
  `unsloth/functiongemma-270m-it-GGUF`, and the weights from
  `unsloth/functiongemma-270m-it` for fine-tuning.

## E1: routing

    cargo run --release -p local-ai --example e1_routing -- <embedding.gguf>...

`e1_routing.json` are 20 instructions written with the design,
`e1_heldout.json` 30 written apart by another model; `catalog.json` the ten
tools. `K=4` changes how many tools count.

## E2: filling

    cargo run --release -p local-ai --example e2_fill -- spike/e2_fill.json <filler.gguf>...

`VERBOSE=1` prints every case, `LIMIT=n` takes the first n, `THREADS=n`,
`EMBEDDER=<e5.gguf>` loads the router's model too and counts its time.

On x86 llama.cpp builds for plain x86-64 unless rustc targets the CPU:
`RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=target/spike-native`.

## E3: fine-tuning

In `train/`:

1. `specs.py` makes examples (data, schema, right answer) from the catalog's
   tools and the 50 invented ones (`invented_{a,b}.json`); 6 invented tools
   are kept for `test_unseen` only:
   `python specs.py train.jsonl 2000 1 seen`, `test_seen.jsonl 250 2 seen`,
   `test_unseen.jsonl 150 3 unseen`.
2. The instructions were written by Sonnet from each example's `spec`
   (`batches/b*.jsonl` → `b*.out.jsonl`), merged into `*_full.jsonl`.
3. `cargo run --example render_training < train_full.jsonl > train_pieces.jsonl`
   writes each example exactly as the engine prompts the model.
4. `source env.sh; EPOCHS=6 LR=1e-4 $PY train.py $M/functiongemma-270m-it train_pieces.jsonl $M/fg-eines-v3`
   (about 12 minutes on an RTX 4060).
5. `$PY to_gguf.py $M/functiongemma-270m-it $M/functiongemma-270m-it-BF16.gguf $M/fg-eines-v3 $M/fg-eines-v3-BF16.gguf`
   then `$LLAMA/llama-quantize … Q8_0`.

The venv is `target/spike-venv`, made with uv from the PyTorch CUDA wheels
(`uv venv -p <nix python3.12>`, `uv pip install torch --index-url
https://download.pytorch.org/whl/cu126`, then `transformers safetensors
sentencepiece protobuf numpy gguf`): nixpkgs' `torch-bin` builds NVSHMEM
from source, which takes hours. `env.sh` gives the wheels the libraries
NixOS keeps elsewhere.

## E4: in the app's code

    LOCAL_AI_MODELS=~/.cache/einesdebutxaca-models cargo test --release -p local-ai --test two_devices

Two devices on the real `templates/app`, its `queries/list-items.js`, and
`Engine::ask` from another tool. `LOCAL_AI_FILLER` picks the filler GGUF.

## E5: on a phone

    nix develop .#androidDev --command bash -c \
      'GGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16 CARGO_TARGET_DIR=target/spike-android \
       cargo build --release --target aarch64-linux-android -p local-ai --example e2_fill'

Without `GGML_CPU_ARM_ARCH` llama.cpp builds for plain armv8-a and is 1.7×
slower; after changing it, `cargo clean -p llama-cpp-sys-2` (its CMake cache
keeps the old value). Push the binary, the NDK's `libc++_shared.so`,
`e2_fill.json` and the models to `/data/local/tmp/localai`, then
`LD_LIBRARY_PATH=. THREADS=4 EMBEDDER=e5-small-twinsuns-q8_0.gguf ./e2_fill e2_fill.json <filler.gguf>`.
