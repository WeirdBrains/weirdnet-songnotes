# Changelog

## [Unreleased]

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
