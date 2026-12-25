# Sourced before running the venv's Python: the PyTorch wheels expect the
# libraries a usual Linux has where NixOS has none, and the GPU driver's.
export LD_LIBRARY_PATH=/run/opengl-driver/lib:$(nix build nixpkgs#stdenv.cc.cc.lib --no-link --print-out-paths)/lib:$(nix build nixpkgs#zlib --no-link --print-out-paths)/lib
LLAMA=$(nix build nixpkgs#llama-cpp --no-link --print-out-paths)/bin
PY=$(git rev-parse --show-toplevel)/target/spike-venv/bin/python
M=~/.cache/einesdebutxaca-models
# transformers would fetch GPU kernels from the Hub and compile them, which
# looks for /sbin/ldconfig.
export USE_HUB_KERNELS=NO
