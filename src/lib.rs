//! SongNotes collaboration on top of [`weirdnet_collab`]: the roles, permissions, links and
//! consent requests of a SongNotes session.
//!
//! * [`roles::roles`] is the role table: Host, Editor, Engineer, Viewer and Listener, with the
//!   gates (the audio owner's consent for recording and routing, a local switch for talking).
//! * [`perm`] lists the permission names.
//! * [`link`] parses and writes `weirdnet-songnotes://join/<token>` and
//!   `weirdnet-songnotes://collab/<project>/<panel>`.
//! * [`Session`] is the facade an app uses: start a session, share a link, join, ask "can I?",
//!   turn a "needs consent" answer into a request the audio owner can accept.
//! * [`service`] is the `/songnotes/collab` protocol every SongNotes app speaks to a host: join,
//!   standing, the project view with people, presence and audit, and "I am in this app".
//!
//! * [`stage`] is the stage-app side of a collab-managed session: the strip, gates with locked
//!   states and Open in Collab links, and a host-signed certificate to enforce from while the
//!   host is not answering. [`local`] is the registry of apps on one machine and the local
//!   control channel that opens the collab app at a panel.
//! * [`transport`] is the session clock and transport: the host is the clock master, followers
//!   learn their offset and the plan (start, tempo on bar boundaries), and may ask for changes.
//! * [`talk`] is the talkback policy: voices, host mutes and the stream kind that keeps talkback
//!   out of music takes.
//!
//! Standalone host mode is a [`Session`] with one host, the Viewer role as the default and host
//! approval on the link ([`Session::standalone`]).
#![forbid(unsafe_code)]

pub mod link;
pub mod live;
pub mod local;
pub mod perm;
pub mod roles;
pub mod service;
mod session;
pub mod stage;
pub mod talk;
pub mod transport;

pub use link::{AnyLink, DeepLink, JoinLink, LinkError, Panel};
pub use roles::{EDITOR, ENGINEER, HOST, LISTENER, VIEWER, roles};
pub use service::{Activity, Here, Person, ProjectView, Standing};
pub use session::{ConsentRequest, Joined, Session, SessionError};
pub use weirdnet_collab::{Approval, Ctx, Decision, Duration, Explained, GrantStreams, Permission, ProjectId, RoleId, Step};
pub use weirdnet_contacts::UserId;
pub use weirdnet_net::Keypair;
