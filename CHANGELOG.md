# Changelog

## [Unreleased]

## [0.12.0] - 2026-12-14

### Changed

- Moves to weirdnet-net 0.9, weirdnet-service 0.2, weirdnet-contacts 0.2 and weirdnet-collab 0.4. Their types in this crate's API are the new ones, so code that also depends on them needs those versions as well.

## [0.11.0] - 2026-12-03

### Added

- CA: who may listen, by network peer.
  - `Here::peer` and `Req::Here { peer }`: the app's network peer id, which the member's collab app vouches for when it reports a stage app on its machine (`client::here_as`). Older reports have none.
  - `service::Req::Peers { project, permission }` → `Resp::Peers(Vec<PeerRight>)`: each member app that reported its peer, with that member's decision for `permission` to the caller's audio. Members only, for `PEER_PERMISSIONS` (`route.connect`), without side effects. `client::peers`.
  - `local::Req::Peers` → `local::Resp::Peers`, and `local::peers_from`: the same question, asked through this machine's collab app.
  - `stage::PeerGate`: the last answer as a synchronous check for a stream authoriser. It fails closed: before the first answer, for a peer it does not name, and once the answer is older than its time to live (`CERT_TTL_MS` by default).
- `local::LocalView::host_addrs`: where the host can be reached, for a stage app that follows the session transport itself.

The new fields are left out of the encoding when empty, so 0.10 peers read 0.11 messages the same, and 0.11 reads theirs.

## [0.10.0] - 2026-12-03

### Added

- `transport` (S4): the session clock and transport, with the host as the clock master.
  - `TransportHost`: start a lead ahead, stop, locate, and tempo changes on the next bar boundary a lead ahead. It keeps the list of followers that reported themselves `Ready`.
  - `TransportFollower`: the clock offset from the exchange with the shortest round trip among the last 16, the `Plan` (beats against session time as `Segment`s), and conversion between beats and local time.
  - `TransportReq` / `TransportResp` on `/songnotes/transport`, with `service::{TransportService, authorizer, sync, control}`, plus `monotonic_ns`.
- `perm::TRANSPORT_CONTROL` (`transport.control`), held by the Host and the Editor.
- Example `metronome`: hosts the transport or follows it in a few lines.

## [0.9.0] - 2026-12-03

### Added

- `talk` (C6): the talkback policy. `TalkRoom` (the host's room per project: voices announced with their stream and whether the mic is open, mutes for one person or everyone but the host, a kick that removes and mutes, stale voices dropped), `TalkState` (`may_send`, `forced_mute`, `audible`), `stream_id` (stable per person) and `TALKBACK_KIND`, `talkback_param` and `is_talkback`: the stream parameter that marks talkback so a recorder asks for `mic.record` instead of `stream.record`.
- `service::Req::Talk`, `Req::Mic` and `Req::MuteMic`, answered with `Resp::Talk`.
- `local::Req::Talking` and `local::talking`: whether talkback is audible on this machine now, for ducking music in a stage app.

## [0.8.0] - 2026-12-03

### Added

- `local::Req::View` and `Resp::View(LocalView)`: a stage app asks the collab app for the fresh view of a project and the host's certificate (the collab app asks the host and reports the app's presence there), and `local::view_from`. The user's key stays in the collab app.
- `Stage::restore`: a stage started with the collab app closed, from the stored certificate.

### Changed

- `ControlService` handlers are async (`Fn(String, Req) -> impl Future<Output = Resp>`).

## [0.7.0] - 2026-12-03

### Added

- `stage`: the stage-app side of a collab-managed session (C5), shared by the drum machine, the monitor and the controller. `Stage` reads the host's view of the project, keeps a host-signed `Cert` (where you stand, your rights with their reasons, the people and their roles; a day by default), saves it owner-only, and answers `gate(permission)` with `Allowed`, `Locked` (reasons and an Open in Collab deep link) or `NeedsConsent`: from the fresh view while the host answers, from the stored certificate until it expires when it does not, and locked otherwise. `strip` and `status_line` are the thin presence strip. A stage app has no call that changes a role, a link or a grant.
- `Req::Cert` and `Resp::Cert` on `/songnotes/collab`, and `client::cert`.
- `local`: the registry of SongNotes apps on one machine (owner-only folder under the runtime folder, the same one the drum machine's instances use) and the local control channel `/songnotes/local` (`Open` a link at a panel, push a `Status` line), served by `ControlService` only to peers listed in the registry.

## [0.6.0] - 2026-12-03

### Added

- `live`: a live session between stage apps on `/songnotes/live`. One host holds the state (bytes the app defines) and members pull it every 0.5 s with their app and addresses, which gives presence. Members are read-only: the host refuses every proposed edit (`not-allowed` without `project.edit`, `read-only` with it, until co-editing ships). The host keeps a standby handover signed to the first online member by join time, sends that member a copy of the project, and the member takes over after 6 s without an answer; the others follow the standby handover to the new host. A host that leaves sends `TakeOver` to its successor and then answers `Moved`. A kicked or banned member's next pull is refused and its session ends. `Live` has no I/O, so tests wire nodes together in memory; `live::service` serves it and calls it over weirdnet-service.
- `Session::kick`, `ban`, `hand_over` and `accept_handover`.
- `audit_line` reads the new `HostHandedOver` entry.

### Changed

- Needs weirdnet-collab 0.3 (host handover).

## [0.5.0] - 2026-12-03

### Added

- Project chat in the protocol: `Say` (a signed `ChatMessage`), `React`, `Unsay` and `Chat` (changes after a sequence number, as a `ChatPage`), with `client::say`, `react`, `unsay` and `chat`. `chat_perms` names the SongNotes chat permissions (listeners read only). `mentions_in` resolves `@word` against people's ids.

### Changed

- Needs weirdnet-collab 0.2. `Grant` and `Revoke` carry an optional audit entry the owner signed, so consent given on the owner's node shows in the audit as theirs; `client::grant` and `client::revoke` take it as a new argument.

## [0.4.0] - 2026-12-03

### Added

- Consent and permissions in the protocol: `Can` (a decision with its reasons; with `act`, a once-only consent is used up; a "needs consent" answer queues the question for the owner), `Grant`, `Revoke` and `Decline`, with `client::can`, `grant`, `revoke` and `decline`.
- `ProjectView` carries the consent questions waiting for the caller, the live grants they gave or hold, and their own rights with reasons (`right`).
- `sign_grant` and `sign_revocation` let an owner sign on their own node with no copy of the project. Grant ids are 128 random bits.
- `why_lines`, `decision_word` and `streams_word` for "Why?" panels.
- `ConsentRequest` is `Serialize` and `Deserialize`.

### Changed

- `ProjectView` has three new fields (`consent_requests`, `grants`, `rights`; default empty on the wire). Building one by hand needs them, hence 0.4.

## [0.3.0] - 2026-12-02

### Added

- `service`: the `/songnotes/collab` protocol every SongNotes app speaks to a project's host. It covers `Join`, `Status`, `Sync` (a `ProjectView` with people, the apps each person is in, and the signed audit entries the caller may see) and `Here` (which app the person is in). `client` has async calls for each. `RE_AUTH_MS` (5 s) is how often a live app re-reads its standing; presence is refreshed every 20 s and lasts 60 s. `audit_line` renders an audit entry as text.
- `Standing`, `Activity`, `Here`, `Person` and `ProjectView` at the crate root.

## [0.2.0] - 2026-12-02

### Changed

- `JoinLink` can name the host (`host`, `with_host`) and carry dial hints (`addrs`, `with_addrs`); the token gains up to two more dot-separated parts, and two-part tokens from 0.1 still parse. The struct is now `#[non_exhaustive]`: build it with `JoinLink::new`. Breaking, hence 0.2.
- `Session::share_link` and `Session::quick_link` name this node as the host.

## [0.1.3] - 2026-12-02

### Added

- `Session::resume` picks up a saved project (or a member's copy) with this node's key, and `Session::into_project` hands the project back to save it.

### Changed

- Needs weirdnet-collab 0.1.1, whose invite ids are 128 bits from the OS random source, so join links cannot be guessed.

## [0.1.2] - 2026-12-02

Fixed the crate categories so the crate can be published; 0.1.0 and 0.1.1 were tagged but never reached crates.io.

## [0.1.1] - 2026-12-02

Fixed the crate keywords so the crate can be published; 0.1.0 was tagged but never reached crates.io.

## [0.1.0] - 2026-12-02

First release: the SongNotes roles, permission catalog and gates, join and deep links, and the `Session` facade with consent requests and standalone host mode.
