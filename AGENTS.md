# weirdnet-songnotes agents

The collective `AGENTS.md` in `WeirdBrains/agent-rules` is mandatory and wins on conflict.
- This crate is SongNotes-specific; the generic parts live in weirdnet-collab. Keep logic pure and I/O-free here too.
- Public repo: the public-content rules apply (no host names, home paths or IPs; the owner is m3talsmith; clickable links).
- Build outside the source checkout, with `CARGO_TARGET_DIR` on a scratch disk; clean targets afterwards.
