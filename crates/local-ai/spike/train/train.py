"""Fine-tunes FunctionGemma on the rendered examples: every weight, since
270M parameters fit an 8 GB GPU, and the loss only on what the model writes.

python train.py <base model dir> <segments.jsonl> <out dir>
"""

import json
import math
import os
import random
import sys
import time

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

MAX_TOKENS = 2048
EPOCHS = int(os.environ.get("EPOCHS", 3))
BATCH = int(os.environ.get("BATCH", 4))
ACCUMULATE = int(os.environ.get("ACCUMULATE", 4))
LEARNING_RATE = float(os.environ.get("LR", 5e-5))
WARMUP = 30


def encode(tokenizer, pieces):
    ids, labels = [], []
    for piece in pieces:
        part = tokenizer(piece["text"], add_special_tokens=False)["input_ids"]
        ids += part
        labels += part if piece["learn"] else [-100] * len(part)
    return ids, labels


def learned_loss(model, ids, mask, labels):
    # The whole vocabulary at every position would not fit the GPU: the
    # logits are worked out only where the model writes.
    inner = model.get_base_model() if hasattr(model, "get_base_model") else model
    hidden = inner.model(input_ids=ids, attention_mask=mask).last_hidden_state[:, :-1]
    targets = labels[:, 1:]
    learned = targets != -100
    logits = inner.lm_head(hidden[learned]).float()
    softcap = getattr(model.config, "final_logit_softcapping", None)
    if softcap:
        logits = torch.tanh(logits / softcap) * softcap
    return torch.nn.functional.cross_entropy(logits, targets[learned])


def main():
    base, data, out = sys.argv[1:4]
    tokenizer = AutoTokenizer.from_pretrained(base)
    examples = [encode(tokenizer, json.loads(line)["pieces"]) for line in open(data)]
    too_long = sum(1 for ids, _ in examples if len(ids) > MAX_TOKENS)
    examples = [e for e in examples if len(e[0]) <= MAX_TOKENS]
    lengths = sorted(len(ids) for ids, _ in examples)
    print(f"{len(examples)} examples ({too_long} too long left out), tokens median {lengths[len(lengths) // 2]}, max {lengths[-1]}", flush=True)

    model = AutoModelForCausalLM.from_pretrained(base, torch_dtype=torch.bfloat16, attn_implementation=os.environ.get("ATTN", "eager")).cuda()
    model.gradient_checkpointing_enable()
    lora = os.environ.get("LORA")
    if lora:
        # A model too big to train whole on this GPU learns low-rank
        # changes to every linear layer, merged back before saving.
        from peft import LoraConfig, get_peft_model
        model.enable_input_require_grads()
        model = get_peft_model(model, LoraConfig(r=int(lora), lora_alpha=2 * int(lora), lora_dropout=0.0, target_modules=os.environ.get("LORA_TARGETS", "q_proj,k_proj,v_proj,o_proj,gate_proj,up_proj,down_proj").split(",")))
        model.print_trainable_parameters()
    if os.environ.get("FREEZE_EMBEDDINGS"):
        # 168M of the 270M weights: left alone, the words the examples don't
        # use keep meaning what they did.
        model.enable_input_require_grads()
        model.get_input_embeddings().weight.requires_grad_(False)
    model.config.use_cache = False
    optimizer = torch.optim.AdamW([p for p in model.parameters() if p.requires_grad], lr=LEARNING_RATE, weight_decay=0.0)
    steps = EPOCHS * math.ceil(len(examples) / (BATCH * ACCUMULATE))
    schedule = torch.optim.lr_scheduler.LambdaLR(
        optimizer,
        lambda s: min(1.0, (s + 1) / WARMUP) * 0.5 * (1 + math.cos(math.pi * min(s, steps) / steps)),
    )
    pad = tokenizer.pad_token_id
    rnd = random.Random(0)
    step, started = 0, time.time()
    model.train()
    for epoch in range(EPOCHS):
        # Batches of similar lengths pad little.
        order = sorted(range(len(examples)), key=lambda i: len(examples[i][0]) + rnd.random() * 200)
        batches = [order[i : i + BATCH] for i in range(0, len(order), BATCH)]
        rnd.shuffle(batches)
        running = []
        for b, batch in enumerate(batches):
            width = max(len(examples[i][0]) for i in batch)
            ids = torch.full((len(batch), width), pad)
            labels = torch.full((len(batch), width), -100)
            mask = torch.zeros((len(batch), width), dtype=torch.long)
            for row, i in enumerate(batch):
                e_ids, e_labels = examples[i]
                ids[row, : len(e_ids)] = torch.tensor(e_ids)
                labels[row, : len(e_labels)] = torch.tensor(e_labels)
                mask[row, : len(e_ids)] = 1
            loss = learned_loss(model, ids.cuda(), mask.cuda(), labels.cuda())
            (loss / ACCUMULATE).backward()
            running.append(loss.item())
            if (b + 1) % ACCUMULATE == 0 or b == len(batches) - 1:
                torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
                optimizer.step()
                schedule.step()
                optimizer.zero_grad()
                step += 1
                if step % 10 == 0:
                    print(f"epoch {epoch} step {step}/{steps} loss {sum(running) / len(running):.4f} ({time.time() - started:.0f}s)", flush=True)
                    running = []
    if lora:
        model = model.merge_and_unload()
    model.config.use_cache = True
    model.save_pretrained(out, safe_serialization=True)
    tokenizer.save_pretrained(out)
    print(f"saved to {out} in {time.time() - started:.0f}s", flush=True)


if __name__ == "__main__":
    main()
