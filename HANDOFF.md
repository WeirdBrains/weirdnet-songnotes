# Handoff

Running log for [weirdnet-songnotes](https://github.com/WeirdBrains/weirdnet-songnotes), newest first. Shared rules: the collective `AGENTS.md` and this repo's [AGENTS.md](AGENTS.md).

## 2026-12-02 - Released 0.1.0

Tag v0.1.0, release commit 326bcf2, published on crates.io after green CI on 5aafa51.

## 2026-12-02 - First version

**What changed:** the SongNotes role table (Host, Editor, Engineer, Viewer, Listener) with gates, the permission constants, `JoinLink`, `DeepLink` and `AnyLink`, and the `Session` facade (share a link, join, approve, can, explain, consent request and grant, standalone host mode) on weirdnet-collab 0.1.

**Checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (19 golden tests: each role's exact permissions, gates, who may invite whom, link round trips and malformed links, standalone host flow, consent request flow), `cargo run --example session`.

**Not tested:** sessions across two real nodes; the app screens that use this.

**What's left:** a client that sends these records over a weirdnet-service protocol (the SDK client planned for C3); join through a relay-hinted link.

**Next:** the collab app uses `Session` for its project list, people and consent prompts.
