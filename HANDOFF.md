# Handoff

Running log for [weirdnet-songnotes](https://github.com/WeirdBrains/weirdnet-songnotes), newest first. Shared rules: the collective `AGENTS.md` and this repo's [AGENTS.md](AGENTS.md).

## 2026-12-14 - v0.12.0 released

- What changed: released v0.12.0 with the release tool from [44c92d0](https://github.com/WeirdBrains/weirdnet-songnotes/commit/44c92d01be775aedc60cf26ad1017d5ddafa44ee): release commit [27e67c7](https://github.com/WeirdBrains/weirdnet-songnotes/commit/27e67c750648729ef1318d25715e425e8f83fedb), tag [v0.12.0](https://github.com/WeirdBrains/weirdnet-songnotes/releases/tag/v0.12.0), on [crates.io](https://crates.io/crates/weirdnet-songnotes/0.12.0) and [docs.rs](https://docs.rs/weirdnet-songnotes/0.12.0).
- Checks run: the release tool checks before the commit; CI on the release commit passed (CI run 49378323634).
- Not tested: live networks and devices.
- What's left and next: nothing for this release; the Weirdnet site lists v0.12.0.

## 2026-12-14 - weirdnet-net 0.9 (release 0.12.0)

- What changed: weirdnet-net 0.8.2 → 0.9.0, weirdnet-service 0.1 → 0.2.0, weirdnet-contacts 0.1 → 0.2.0, weirdnet-collab 0.3 → 0.4.0; no code changes were needed. Commit: the one that adds this entry.
- Checks run: `cargo fmt --check`, `cargo clippy --locked --all-targets --all-features -- -D warnings`, `cargo test --locked --all-features` and `cargo test --locked`, against the published weirdnet-net 0.9 crates.
- Not tested: live networks and devices.
- What's left and next: release v0.12.0 with the release tool from this commit once CI is green, then update the version on the Weirdnet site.

## 2026-12-03 - Released 0.10.0: the session transport (S4)

- Released `weirdnet-songnotes` 0.10.0 (tag v0.10.0) after green CI on 4b71605 (Linux, macOS, Windows). On [crates.io](https://crates.io/crates/weirdnet-songnotes/0.10.0); docs at [docs.rs](https://docs.rs/weirdnet-songnotes/0.10.0/weirdnet_songnotes/).
- A new permission is in the catalog and a new module, which is why this is 0.10.

## 2026-12-03 - The session clock and transport (S4)

- What changed: the `transport` module, `perm::TRANSPORT_CONTROL` (Host and Editor), and the `metronome` example.
  - The plan is musical: segments of beat, session time and tempo. A start is a lead (1 s) ahead. A tempo change lands on the first bar boundary at least a lead ahead.
  - A follower keeps the exchange with the shortest round trip among the last 16, as an NTP-style offset.
- Why: S4 in the drum machine plan. The host is the clock master (question 17), and transport and tempo travel on the session's protocol, not as routed audio (question 22).
- Checks:
  - fmt, clippy `-D warnings`, doc `-D warnings`, tests.
  - tests/transport.rs covers the arithmetic, tempo on bar boundaries, stop and locate, the shortest round trip winning, and the control right.
  - tests/transport_net.rs runs over loopback nodes: the offset is within half the round trip, a refused and then an allowed start, and the tempo reaching the follower.
- By hand: one metronome host and two followers, as three processes. The host ran at 100 bpm, then 150 from bar 3. Both followers printed every beat 0.01 to 1.98 ms after its due time (median 0.98, 46 beats; that is the print loop's 1 ms sleep), and both switched tempo at bar 3. Round trip 0.10 to 0.12 ms.
- Next: the drum machine and the controller's test source follow it (the S4 proof), then release.

## 2026-12-03 - Released 0.9.0: talkback policy (C6)

- Released `weirdnet-songnotes` 0.9.0 (tag v0.9.0) after green CI on 0cd0b6b. On [crates.io](https://crates.io/crates/weirdnet-songnotes/0.9.0); docs at [docs.rs](https://docs.rs/weirdnet-songnotes/0.9.0/weirdnet_songnotes/).
- The release run was interrupted after the tag push and before the upload; I finished it with `scripts/weirdnet-release/run crates --tag v0.9.0 --yes`.
- What changed: `talk` (`TalkRoom`, `TalkState`, `Speaker`, `stream_id`, `KIND_PARAM`/`TALKBACK_KIND`, `talkback_param`, `is_talkback`); `service::Req::{Talk, Mic, MuteMic}` answered with `Resp::Talk`; `local::Req::Talking`, `Resp::Talking` and `local::talking` for ducking.
- Checks run: fmt, clippy `-D warnings`, docs `-D warnings`, 36 tests (talk room mutes, kicks and stale voices; stream ids; `talking` over loopback).
- Next: the collab app serves the talk requests and carries the voices; the drum machine ducks.

## 2026-12-03 - Released 0.8.0: stage views through the collab app

**What changed:** `local::Req::View` / `Resp::View(LocalView)` and `local::view_from`. A stage app asks the collab app on its machine for the fresh view of a project and the host's certificate. The collab app asks the host, or answers itself if it is the host, and reports the stage app's presence there. `ControlService` handlers are now async. `Stage::restore` rebuilds a stage from the stored certificate, for a stage app started while the collab app is closed. One new test on loopback (33 in all). The `Resp` enum gained a variant, which is why this is 0.8.

**Why:** C5. The user's identity key stays in the collab app. A stage app runs under its own instance key and is trusted through the owner-only registry, so two processes never share one peer id.

**Release:** tag v0.8.0, published on crates.io after green CI on 377fafa.

## 2026-12-03 - Released 0.7.0: the stage-app component and the local control channel

**What changed:** a `stage` module that the drum machine, the monitor and the controller all use for their collab controls. `Stage` gates each action. With a fresh host view (re-auth every `RE_AUTH_MS`) the view decides. Without one, a host-signed `Cert` stored on disk decides until it expires (24 h). With neither, the action is locked. `Gate::Locked` and `Gate::NeedsConsent` carry the reasons and an Open in Collab deep link. `strip()` and `status_line()` give the thin presence strip. `Cert` can be issued, verified, and saved and loaded owner-only. Editing the stored file breaks the signature. The protocol gains `Req::Cert` / `Resp::Cert` and `client::cert`. A `local` module holds the per-user registry of running SongNotes apps (it also reads the drum machine's instance entries) and the `/songnotes/local` protocol: `Open` a link in the collab app and push a `Status` line. Only peers in the registry are served. Three new tests (31 in all). The protocol gained a request kind, which is why this is 0.7.

**Why:** C5. Stage apps drop their own collaboration controls, and enforcement keeps working with the collab app closed.

**Release:** tag v0.7.0, published on crates.io after green CI on 92a20cb. The first CI run on 3bb32b6 failed on macOS: the registry test assumed `/proc` for detecting ended processes. It was fixed in 92a20cb before the release.

## 2026-12-03 - Released 0.6.0: live sessions for stage apps

**What changed:** a `live` module and the `/songnotes/live` protocol. One host holds the state and members pull it every 0.5 s, which also gives presence (app and addresses). Members are read-only: proposals are refused (`not-allowed`, or `read-only` for an Editor until co-editing ships). The host keeps a standby handover to the first online member by join time and sends them the project. That member takes over after 6 s without the host; the others follow the standby to the new host. A host that leaves sends `TakeOver` and answers `Moved`. A kick or ban ends the member's session on its next pull. `Live` has no I/O; `live::service` puts it on weirdnet-service. `Session` gains `kick`, `ban`, `hand_over`, `accept_handover`. Needs weirdnet-collab 0.3, which is why this is 0.6. Three new tests (28 in all): two in memory, one on loopback.

**Why:** the drum machine's P6b (join a session read-only, host handover, kick).

**Release:** tag v0.6.0, published on crates.io after green CI on 9c8a84c. The first CI run on 5386697 failed on a broken doc link, fixed in 9c8a84c before the release.

## 2026-12-03 - Released 0.5.0: project chat, and consent audited as the owner's

**What changed:** the protocol gains `Say`, `React`, `Unsay` and `Chat`, built on weirdnet-collab 0.2's chat log, with a client call for each. `chat_perms` maps the chat permissions; listeners read only. `mentions_in` resolves `@word` to the one person whose id starts or ends with it. `Grant` and `Revoke` now carry the owner-signed audit entry, and `client::grant` and `revoke` take it, which is why this is 0.5. One new test (25 in all).

**Why:** C4b (chat in the collab app and stage apps), and the C4 audit gap.

**Release:** tag v0.5.0, published on crates.io after green CI on 34a77b0.

## 2026-12-02 - Released 0.4.0: consent and permissions in the protocol

**What changed:** the protocol gains `Can`, `Grant`, `Revoke` and `Decline`, with a client call for each. `Can` returns the decision and its reasons. With `act` set, it uses up a once-only consent. A "needs consent" answer queues the question for the owner. `ProjectView` now carries the caller's pending consent questions, the grants they gave or hold, and their rights with reasons. Because of those three fields this is 0.4. `sign_grant` and `sign_revocation` sign on the owner's own node; grant ids are 128 random bits. `why_lines`, `decision_word` and `streams_word` render the reasons. One new test (24 in all) covers sign, accept, revoke, a forged revoke and a member override named in the reasons.

**Why:** C4: the collab app's Permissions tab and stage apps' consent prompts.

**Release:** tag v0.4.0, published on crates.io after green CI on 5f72b5f.

## 2026-12-02 - Released 0.3.0: the collab protocol

**What changed:** a new `service` module with the `/songnotes/collab` protocol. `Join` and `Status` cover joining. `Sync` returns a `ProjectView`: people with roles, the apps each is in, and the signed audit entries the caller may see. `Here` reports which app a person is in. `client` has an async call for each. `RE_AUTH_MS` is 5 s; presence refreshes every 20 s and lasts 60 s. `audit_line` renders an entry as text. One new test (23 in all) covers the protocol id, the audit lines, a view whose audit verifies and a forged entry that does not.

**Why:** C3. Stage apps read presence and their standing through this crate, and the collab app serves it.

**Release:** tag v0.3.0, published on crates.io after green CI on 7aa4e0c.

## 2026-12-02 - Released 0.2.0: links name the host

**What changed:** `JoinLink` gains `host` and `addrs` (dial hints) with `with_host` and `with_addrs`; tokens are `project.invite[.host[.addr~addr]]` and 0.1 two-part tokens still parse. `JoinLink` is `#[non_exhaustive]`. `Session` links name this node as the host. Two new tests (22 in all).

**Why:** the collab app joins over weirdnet-service, so a link must say whom to ask.

**Release:** tag v0.2.0, published on crates.io after green CI on c6090d9.

## 2026-12-02 - Released 0.1.3: resume a session

**What changed:** `Session::resume(project, key)` picks up a saved project, or a member's copy, and `Session::into_project` hands it back to save. The crate now needs weirdnet-collab 0.1.1 (128-bit random invite ids). One new test saves a session with a member, a pending person and a live link, resumes it and checks all three (20 tests in all).

**Release:** tag v0.1.3, published on crates.io after green CI on bdba7be. Additive, so a patch release rather than 0.2.

## 2026-12-02 - Released 0.1.2

Tag v0.1.2, release commit cba1419, published on crates.io after green CI on f9dc1cf. This is the first version on crates.io (0.1.0 and 0.1.1 are tags only).

## 2026-12-02 - Categories fixed

The v0.1.1 tag (release commit aae1b0b) was not published either: crates.io refused the categories, which the scaffold had joined into one string. Fixed on main; released as 0.1.2.

## 2026-12-02 - Keywords fixed

The v0.1.0 tag (release commit 326bcf2) was never published to crates.io: it listed six keywords and crates.io allows five. The keywords are fixed on main and the crate is released as 0.1.1.

## 2026-12-02 - First version

**What changed:** the SongNotes role table (Host, Editor, Engineer, Viewer, Listener) with gates, the permission constants, `JoinLink`, `DeepLink` and `AnyLink`, and the `Session` facade (share a link, join, approve, can, explain, consent request and grant, standalone host mode) on weirdnet-collab 0.1.

**Checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (19 golden tests: each role's exact permissions, gates, who may invite whom, link round trips and malformed links, standalone host flow, consent request flow), `cargo run --example session`.

**Not tested:** sessions across two real nodes; the app screens that use this.

**What's left:** a client that sends these records over a weirdnet-service protocol (the SDK client planned for C3); join through a relay-hinted link.

**Next:** the collab app uses `Session` for its project list, people and consent prompts.
