# weirdnet-songnotes

[![crates.io](https://img.shields.io/crates/v/weirdnet-songnotes.svg)](https://crates.io/crates/weirdnet-songnotes)
[![docs.rs](https://docs.rs/weirdnet-songnotes/badge.svg)](https://docs.rs/weirdnet-songnotes)

SongNotes collaboration: the roles, permissions, links and consent requests for a SongNotes session, built on weirdnet-collab.

Part of [Weirdnet](https://net.weirdbrains.com) by [Weird Brains](https://weirdbrains.com). BSD-3-Clause.

## What it gives you

- **Roles**: Host, Editor, Engineer, Viewer (the default for a new invitee) and Listener, with the permission catalog in `perm`. Recording someone's audio, connecting to it, and recording the talkback need that audio owner's consent; talking needs the local mic switch.
- **Links**: `weirdnet-songnotes://join/<token>` joins a session; `weirdnet-songnotes://collab/<project>/<panel>` opens a panel of a project. Both parse and print, and an unknown panel survives a round trip.
- **`Session`**: start a session, share a link, let people in (directly or after the host approves), ask `can` or `explain` (the reason chain), and turn a "needs consent" answer into a `ConsentRequest` the audio owner can accept.
- **Standalone host mode**: `Session::standalone` and `quick_link` give one host, Viewer as the default role, and host approval for each person.

The rules engine is [weirdnet-collab](https://crates.io/crates/weirdnet-collab); this crate fixes what SongNotes means by a role and a permission.

```sh
cargo run --example session
```
