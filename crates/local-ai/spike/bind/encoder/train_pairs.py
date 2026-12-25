"""train_pairs.py <base model dir> <pairs.jsonl> <out dir> [epochs]: fine-tunes an NLI encoder on {a, b, label}
pairs (entailment = yes, contradiction = no). score_pairs.py reads the result."""
import json, random, sys, torch
from transformers import AutoTokenizer, AutoModelForSequenceClassification
base, train_path, out = sys.argv[1:4]; epochs = int(sys.argv[4]) if len(sys.argv) > 4 else 1
random.seed(0); torch.manual_seed(0)
rows = [json.loads(l) for l in open(train_path)]
tok = AutoTokenizer.from_pretrained(base); m = AutoModelForSequenceClassification.from_pretrained(base).float().cuda()
ids = {v.lower(): k for k, v in m.config.id2label.items()}
# The word table is most of the weights; training it would not fit an 8 GB card.
for p in m.get_input_embeddings().parameters(): p.requires_grad = False
opt = torch.optim.AdamW([p for p in m.parameters() if p.requires_grad], lr=2e-5, weight_decay=0.01)
steps = epochs * ((len(rows) + 15) // 16); sched = torch.optim.lr_scheduler.OneCycleLR(opt, 2e-5, total_steps=steps, pct_start=0.06, anneal_strategy="linear")
m.train(); step = 0
for epoch in range(epochs):
    random.shuffle(rows)
    for i in range(0, len(rows), 16):
        batch = rows[i:i + 16]
        enc = tok([r["a"] for r in batch], [r["b"] for r in batch], return_tensors="pt", padding=True, truncation=True, max_length=160).to("cuda")
        with torch.autocast("cuda", dtype=torch.bfloat16):
            z = m(**enc).logits[:, [ids["entailment"], ids["contradiction"]]].float()
        loss = torch.nn.functional.cross_entropy(z, torch.tensor([0 if r["label"] == "yes" else 1 for r in batch]).cuda())
        loss.backward(); torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0); opt.step(); sched.step(); opt.zero_grad(); step += 1
        if step % 100 == 0: print("step %d/%d loss %.4f" % (step, steps, loss.item()), flush=True)
m.save_pretrained(out); tok.save_pretrained(out); print("trained on", len(rows))
