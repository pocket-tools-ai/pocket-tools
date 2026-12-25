"""Writes a fine-tuned model as GGUF: the original GGUF's metadata, tokenizer
and tensor names, with the new weights. Which of the original's weights each
GGUF tensor is, and how llama.cpp's converter changed it (Gemma's norms are
stored plus one, some shapes lose an axis), is found by comparing values, so
it holds for architectures this script never heard of. A GGUF tensor that
matches none keeps its original values, which is only right if training left
it alone: the script fails when a changed weight found no place.

python to_gguf.py <original hf dir> <original BF16.gguf> <tuned hf dir> <out BF16.gguf>
"""

import glob
import sys

import gguf
import numpy as np
from safetensors.torch import load_file

TEXT_MODEL_PREFIXES = ["model.language_model.", "language_model."]


def weights(directory):
    tensors = {}
    for path in sorted(glob.glob(f"{directory}/*.safetensors")):
        for name, value in load_file(path).items():
            if "visual" in name or "vision" in name:
                continue
            for prefix in TEXT_MODEL_PREFIXES:
                if name.startswith(prefix):
                    name = "model." + name[len(prefix):]
            tensors[name] = value.float().numpy()
    return tensors


def as_f32(tensor):
    data = np.asarray(tensor.data)
    if tensor.tensor_type == gguf.GGMLQuantizationType.BF16:
        data = (data.view(np.uint16).astype(np.uint32) << 16).view(np.float32)
    return data.reshape([int(x) for x in reversed(tensor.shape)])


def to_bf16(array):
    bits = np.ascontiguousarray(array, dtype=np.float32).view(np.uint32)
    return ((bits + 0x7FFF + ((bits >> 16) & 1)) >> 16).astype(np.uint16)


def rounded(array):
    """As the GGUF stores it, to compare with what it holds."""
    return (to_bf16(array).astype(np.uint32) << 16).view(np.float32)


CHANGES = {
    "same": lambda x: x,
    "plus one": lambda x: x + 1.0,
    "minus exp": lambda x: -np.exp(x),
    "exp": lambda x: np.exp(x),
}


def main():
    original_dir, original_gguf, tuned_dir, out = sys.argv[1:5]
    reader = gguf.GGUFReader(original_gguf)
    original = weights(original_dir)
    tuned = weights(tuned_dir)
    arch = reader.fields["general.architecture"].contents()

    by_start = {}
    for name, value in original.items():
        # A weight the tuned model doesn't save is tied to another that it does.
        if name not in tuned:
            continue
        for change, apply in CHANGES.items():
            flat = rounded(apply(value).reshape(-1))
            by_start.setdefault((flat.size, flat[:16].tobytes()), []).append((name, change))

    writer = gguf.GGUFWriter(out, arch)
    for key, field in reader.fields.items():
        if key.startswith("GGUF.") or key == "general.architecture":
            continue
        kind = field.types[0]
        if kind == gguf.GGUFValueType.ARRAY:
            writer.add_key_value(key, field.contents(), kind, sub_type=field.types[-1])
        else:
            writer.add_key_value(key, field.contents(), kind)

    placed, kept = set(), []
    for tensor in reader.tensors:
        before = as_f32(tensor)
        is_bf16 = tensor.tensor_type == gguf.GGMLQuantizationType.BF16
        flat = before.reshape(-1) if is_bf16 else rounded(before.reshape(-1))
        found = None
        for name, change in by_start.get((flat.size, flat[:16].tobytes()), []):
            was = CHANGES[change](original[name]).reshape(-1)
            if np.array_equal(rounded(was), flat) or np.allclose(was, before.reshape(-1), atol=1e-6):
                found = (name, change)
                break
        if found is None:
            kept.append(tensor.name)
            after = before
        else:
            name, change = found
            placed.add(name)
            after = CHANGES[change](tuned[name]).reshape(before.shape)
        if is_bf16:
            writer.add_tensor(tensor.name, to_bf16(after), raw_dtype=gguf.GGMLQuantizationType.BF16)
        else:
            writer.add_tensor(tensor.name, after.astype(np.float32))

    lost = [n for n in tuned if n in original and n not in placed and not np.array_equal(tuned[n], original[n])]
    if lost:
        raise SystemExit(f"{len(lost)} trained weights found no place in the GGUF, e.g. {lost[:3]}")
    writer.write_header_to_file()
    writer.write_kv_data_to_file()
    writer.write_tensors_to_file()
    writer.close()
    print(f"written {out}: {len(placed)} weights placed, {len(kept)} tensors kept as they were {kept[:4]}")


if __name__ == "__main__":
    main()
