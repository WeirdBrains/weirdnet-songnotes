//! The stage-app side of a collab-managed session, shared by the drum machine, the monitor and
//! the controller (C5): a thin presence strip, gates that show a locked state with an Open in
//! Collab link, and enforcement that keeps working while the host or the collab app is closed,
//! from a [`Cert`] the host signed.
//!
//! A stage app never changes a role, a link or a grant: [`Stage`] has no call that could. It
//! reads where its person stands ([`Stage::apply_view`], every
//! [`RE_AUTH_MS`]), keeps the host's signed standing certificate
//! ([`Stage::apply_cert`], saved with [`Stage::save`]), and answers [`Stage::gate`]:
//!
//! * from the fresh view while the host answers;
//! * from the stored certificate, until it expires, when it does not;
//! * otherwise locked, with the reason.
use crate::link::{DeepLink, Panel};
use crate::service::{ProjectView, RE_AUTH_MS, Standing, why_lines};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use weirdnet_collab::{Decision, Explained, ProjectId, RoleId};
use weirdnet_contacts::UserId;
use weirdnet_net::Keypair;

/// How long a certificate lets a stage app enforce on its own by default: a day.
pub const CERT_TTL_MS: i64 = 24 * 60 * 60 * 1000;

/// A view older than this many re-authorisation intervals counts as stale.
pub const STALE_AFTER: i64 = 3;

/// The host's signed statement of where one person stands in a project and what they may do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cert {
    /// The project.
    pub project: ProjectId,
    /// Its title.
    pub title: String,
    /// The host who signed.
    pub host: UserId,
    /// Whom it is about.
    pub user: UserId,
    /// Where they stand.
    pub standing: Standing,
    /// Their rights, one decision per permission, with the reasons.
    pub rights: Vec<Explained>,
    /// The members and their roles when it was signed.
    pub people: Vec<(UserId, RoleId)>,
    /// When it was signed (the host's clock).
    pub issued_ms: i64,
    /// When it stops counting.
    pub expires_ms: i64,
    /// The host's public key, protobuf-encoded.
    pub key: Vec<u8>,
    /// The signature over everything above.
    pub sig: Vec<u8>,
}

/// Why a certificate was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CertError {
    /// The signature is not the host's.
    #[error("the certificate's signature is not the host's")]
    Signature,
    /// It is about another project, host or person.
    #[error("the certificate is for another project, host or person")]
    Mismatch,
    /// It has expired.
    #[error("the certificate has expired")]
    Expired,
    /// It is older than the one held.
    #[error("the certificate is older than the one held")]
    Older,
    /// It could not be signed.
    #[error("could not sign: {0}")]
    Sign(String),
}

impl Cert {
    fn signing_bytes(&self) -> Vec<u8> {
        let mut c = self.clone();
        c.sig = Vec::new();
        let mut b = b"songnotes-stage-cert-v1\0".to_vec();
        b.extend(serde_json::to_vec(&c).unwrap_or_default());
        b
    }

    /// Signs a certificate for the caller of `view` (as the host made it), valid for `ttl_ms`.
    pub fn issue(host: &Keypair, view: &ProjectView, user: &UserId, now: i64, ttl_ms: i64) -> Result<Cert, CertError> {
        let mut c = Cert {
            project: view.project.clone(),
            title: view.title.clone(),
            host: UserId::of_keypair(host),
            user: user.clone(),
            standing: view.standing.clone(),
            rights: view.rights.clone(),
            people: view.people.iter().map(|p| (p.user.clone(), p.role.clone())).collect(),
            issued_ms: now,
            expires_ms: now + ttl_ms,
            key: host.public().encode_protobuf(),
            sig: Vec::new(),
        };
        c.sig = host.sign(&c.signing_bytes()).map_err(|e| CertError::Sign(e.to_string()))?;
        Ok(c)
    }

    /// Whether the signature is the named host's.
    pub fn verify(&self) -> bool {
        UserId::of_key_bytes(&self.key).as_ref() == Some(&self.host)
            && weirdnet_net::PublicKey::try_decode_protobuf(&self.key).map(|pk| pk.verify(&self.signing_bytes(), &self.sig)).unwrap_or(false)
    }

    /// The decision for `permission`.
    pub fn right(&self, permission: &str) -> Option<&Explained> {
        self.rights.iter().find(|e| e.permission.as_str() == permission)
    }
}

/// What a stage app should show for an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Go ahead.
    Allowed,
    /// Show it locked, with the reasons and a link to the collab app.
    Locked {
        /// The reasons, one line each.
        why: Vec<String>,
        /// Where the person can change it (or ask).
        open: DeepLink,
    },
    /// The audio's owner has to say yes first; the shared inline prompt asks.
    NeedsConsent {
        /// Whose consent.
        owner: UserId,
        /// The reasons.
        why: Vec<String>,
        /// Where consent is managed.
        open: DeepLink,
    },
}

impl Gate {
    /// Whether it is a plain yes.
    pub fn allowed(&self) -> bool {
        matches!(self, Gate::Allowed)
    }
}

/// Where the gate's answer came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The host's answer, fresh.
    Host,
    /// The stored certificate (the host or the collab app is not answering).
    Stored,
    /// Nothing that counts.
    None,
}

/// One person in the strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripEntry {
    /// Who.
    pub user: UserId,
    /// Their role.
    pub role: RoleId,
    /// The apps they are in now (empty: offline or unknown).
    pub apps: Vec<String>,
    /// Whether it is you.
    pub me: bool,
}

/// What a stage app saves.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Saved {
    certs: Vec<Cert>,
}

/// A stage app's view of one collab-managed project.
#[derive(Clone, Debug)]
pub struct Stage {
    app: String,
    me: UserId,
    project: ProjectId,
    host: UserId,
    view: Option<(ProjectView, i64)>,
    cert: Option<Cert>,
}

impl Stage {
    /// The stage of `app` for `me` in `project`, hosted by `host`.
    pub fn new(app: &str, me: UserId, project: ProjectId, host: UserId) -> Stage {
        Stage { app: app.into(), me, project, host, view: None, cert: None }
    }

    /// The app's name.
    pub fn app(&self) -> &str {
        &self.app
    }

    /// The project.
    pub fn project(&self) -> &ProjectId {
        &self.project
    }

    /// The host.
    pub fn host(&self) -> &UserId {
        &self.host
    }

    /// The certificate held, if any.
    pub fn cert(&self) -> Option<&Cert> {
        self.cert.as_ref()
    }

    /// Takes the host's view of the project, received at `now`.
    pub fn apply_view(&mut self, view: ProjectView, now: i64) {
        if view.project == self.project {
            self.view = Some((view, now));
        }
    }

    /// Forgets the view (the host stopped answering); the certificate stays.
    pub fn lost_host(&mut self) {
        self.view = None;
    }

    /// Takes a certificate from the host, checked: the host's signature, this project, host and
    /// person, not expired, not older than the one held.
    pub fn apply_cert(&mut self, cert: Cert, now: i64) -> Result<(), CertError> {
        if !cert.verify() {
            return Err(CertError::Signature);
        }
        if cert.project != self.project || cert.host != self.host || cert.user != self.me {
            return Err(CertError::Mismatch);
        }
        if cert.expires_ms <= now {
            return Err(CertError::Expired);
        }
        if self.cert.as_ref().is_some_and(|c| c.issued_ms > cert.issued_ms) {
            return Err(CertError::Older);
        }
        self.cert = Some(cert);
        Ok(())
    }

    fn fresh_view(&self, now: i64) -> Option<&ProjectView> {
        self.view.as_ref().filter(|(_, at)| now - at <= RE_AUTH_MS * STALE_AFTER).map(|(v, _)| v)
    }

    fn valid_cert(&self, now: i64) -> Option<&Cert> {
        self.cert.as_ref().filter(|c| c.expires_ms > now)
    }

    /// Where answers come from now.
    pub fn source(&self, now: i64) -> Source {
        if self.fresh_view(now).is_some() {
            Source::Host
        } else if self.valid_cert(now).is_some() {
            Source::Stored
        } else {
            Source::None
        }
    }

    /// A link to `panel` of this project in the collab app.
    pub fn open(&self, panel: Panel) -> DeepLink {
        DeepLink { project: self.project.clone(), panel }
    }

    /// Where this person stands now.
    pub fn standing(&self, now: i64) -> Option<Standing> {
        match self.source(now) {
            Source::Host => self.fresh_view(now).map(|v| v.standing.clone()),
            Source::Stored => self.valid_cert(now).map(|c| c.standing.clone()),
            Source::None => None,
        }
    }

    /// Whether `permission` is allowed, and if not, why and where to go.
    pub fn gate(&self, permission: &str, now: i64, name: impl Fn(&UserId) -> String) -> Gate {
        let e = match self.source(now) {
            Source::Host => self.fresh_view(now).and_then(|v| v.right(permission)),
            Source::Stored => self.valid_cert(now).and_then(|c| c.right(permission)),
            Source::None => {
                return Gate::Locked {
                    why: vec!["the host has not been reached and no stored certificate is valid".into()],
                    open: self.open(Panel::Collab),
                };
            }
        };
        let Some(e) = e else {
            return Gate::Locked { why: vec![format!("the host gave no answer for {permission}")], open: self.open(Panel::Settings) };
        };
        let why = why_lines(e, &name);
        match &e.decision {
            Decision::Allowed => Gate::Allowed,
            Decision::Denied => Gate::Locked { why, open: self.open(Panel::Settings) },
            Decision::NeedsConsent { owner } => Gate::NeedsConsent { owner: owner.clone(), why, open: self.open(Panel::Stage) },
        }
    }

    /// The people for the strip, you first.
    pub fn strip(&self, now: i64) -> Vec<StripEntry> {
        let mut v: Vec<StripEntry> = match (self.fresh_view(now), self.valid_cert(now)) {
            (Some(view), _) => view
                .people
                .iter()
                .map(|p| StripEntry {
                    user: p.user.clone(),
                    role: p.role.clone(),
                    apps: p.apps.iter().map(|h| h.app.clone()).collect(),
                    me: p.user == self.me,
                })
                .collect(),
            (None, Some(c)) => {
                c.people.iter().map(|(u, r)| StripEntry { user: u.clone(), role: r.clone(), apps: vec![], me: *u == self.me }).collect()
            }
            _ => vec![],
        };
        v.sort_by_key(|e| !e.me);
        v
    }

    /// One line for the strip's end: your role and where the answers come from.
    pub fn status_line(&self, now: i64) -> String {
        let role = match self.standing(now) {
            Some(Standing::Member(r)) => r.to_string(),
            Some(Standing::Pending) => "waiting for the host".into(),
            Some(Standing::Out) => "not in the project".into(),
            Some(Standing::Banned) => "banned".into(),
            None => "not checked".into(),
        };
        match self.source(now) {
            Source::Host => format!("{role} · checked with the host"),
            Source::Stored => {
                let left = self.valid_cert(now).map_or(0, |c| (c.expires_ms - now) / 60_000);
                format!("{role} · host not answering; stored record valid {left} more min")
            }
            Source::None => format!("{role} · host not reached"),
        }
    }

    /// Saves the certificate to `path` (owner-only on Unix), next to any for other projects.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut saved: Saved = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if let Some(c) = &self.cert {
            saved.certs.retain(|x| !(x.project == c.project && x.user == c.user));
            saved.certs.push(c.clone());
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&saved).map_err(std::io::Error::other)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(&tmp, path)
    }

    /// Loads this project's stored certificate from `path`, checked as [`Stage::apply_cert`]
    /// does; returns why it was not taken, if it was not.
    pub fn load(&mut self, path: &Path, now: i64) -> Result<bool, CertError> {
        let saved: Saved = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        match saved.certs.into_iter().find(|c| c.project == self.project && c.user == self.me) {
            Some(c) => self.apply_cert(c, now).map(|()| true),
            None => Ok(false),
        }
    }
}

impl Stage {
    /// The stage of `app` for `project` rebuilt from the newest valid certificate stored in
    /// `path`, for a stage app started while the collab app is closed (who you are and who
    /// hosts come from the certificate). `None` when there is none.
    pub fn restore(app: &str, project: &ProjectId, path: &Path, now: i64) -> Option<Stage> {
        let saved: Saved = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let c = saved.certs.into_iter().filter(|c| &c.project == project && c.verify() && c.expires_ms > now).max_by_key(|c| c.issued_ms)?;
        let mut s = Stage::new(app, c.user.clone(), project.clone(), c.host.clone());
        s.apply_cert(c, now).ok()?;
        Some(s)
    }
}

/// The default file a stage app keeps its certificates in: `songnotes/<app>/stage.json` under
/// the data folder (`$XDG_DATA_HOME`, else `~/.local/share`).
pub fn default_store(app: &str) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))?;
    Some(base.join("songnotes").join(app).join("stage.json"))
}

/// Who may do one permission to this user's audio, by network peer, as the host last answered
/// [`crate::service::Req::Peers`]: a check a stream authoriser can make without waiting on the network.
///
/// It fails closed. A peer the answer does not name is refused, and so is everyone before the
/// first answer or once the last one is older than its time to live (by default [`CERT_TTL_MS`],
/// like the certificate). Refresh it every [`RE_AUTH_MS`]; a refusal from the host takes effect
/// at the next refresh.
#[derive(Clone, Debug)]
pub struct PeerGate {
    permission: String,
    ttl_ms: i64,
    peers: std::collections::BTreeMap<String, (UserId, Result<(), String>)>,
    at_ms: Option<i64>,
}

impl PeerGate {
    /// An empty gate for `permission`, which refuses everyone until [`PeerGate::apply`].
    pub fn new(permission: &str) -> PeerGate {
        PeerGate { permission: permission.into(), ttl_ms: CERT_TTL_MS, peers: Default::default(), at_ms: None }
    }

    /// The same gate with answers living `ttl_ms`.
    pub fn with_ttl(mut self, ttl_ms: i64) -> PeerGate {
        self.ttl_ms = ttl_ms;
        self
    }

    /// The permission it checks.
    pub fn permission(&self) -> &str {
        &self.permission
    }

    /// Takes the host's fresh answer, replacing the last. Entries for another permission are ignored.
    pub fn apply(&mut self, answer: &[crate::service::PeerRight], now: i64) {
        self.peers = answer
            .iter()
            .filter(|r| r.right.permission.as_str() == self.permission)
            .map(|r| {
                let ok = if r.right.allowed() {
                    Ok(())
                } else {
                    let why = why_lines(&r.right, |u| u.to_string());
                    Err(format!("{} may not {}: {}", r.user, self.permission, why.last().cloned().unwrap_or_else(|| "no reason given".into())))
                };
                (r.peer.clone(), (r.user.clone(), ok))
            })
            .collect();
        self.at_ms = Some(now);
    }

    /// Whether the last answer is still in force at `now`.
    pub fn fresh(&self, now: i64) -> bool {
        self.at_ms.is_some_and(|t| now - t <= self.ttl_ms)
    }

    /// Whether `peer` may do the permission now: the member it acts for, or why not.
    pub fn check(&self, peer: &str, now: i64) -> Result<UserId, String> {
        match self.at_ms {
            None => return Err("no answer from the host yet".into()),
            Some(_) if !self.fresh(now) => return Err("the host's last answer is too old".into()),
            Some(_) => {}
        }
        match self.peers.get(peer) {
            Some((user, Ok(()))) => Ok(user.clone()),
            Some((_, Err(why))) => Err(why.clone()),
            None => Err(format!("{peer} is not an app of a member of the project")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::Person;
    use weirdnet_collab::{Permission, Step};

    fn right(user: &UserId, p: &str, d: Decision) -> Explained {
        Explained { who: user.clone(), permission: Permission::new(p), decision: d, chain: vec![Step::DefaultDeny] }
    }

    fn view(host: &UserId, me: &UserId, edit: bool) -> ProjectView {
        ProjectView {
            project: ProjectId::new("p1"),
            title: "Jam".into(),
            host: host.clone(),
            standing: Standing::Member(RoleId::new("viewer")),
            people: vec![
                Person { user: host.clone(), role: RoleId::new("host"), apps: vec![] },
                Person { user: me.clone(), role: RoleId::new("viewer"), apps: vec![] },
            ],
            audit: vec![],
            consent_requests: vec![],
            grants: vec![],
            rights: vec![
                right(me, crate::perm::PROJECT_EDIT, if edit { Decision::Allowed } else { Decision::Denied }),
                right(me, crate::perm::STREAM_RECORD, Decision::NeedsConsent { owner: host.clone() }),
            ],
            at_ms: 0,
        }
    }

    #[test]
    fn gates_come_from_the_host_then_the_stored_cert_then_lock() {
        let host = Keypair::generate_ed25519();
        let me_kp = Keypair::generate_ed25519();
        let (h, me) = (UserId::of_keypair(&host), UserId::of_keypair(&me_kp));
        let name = |u: &UserId| u.as_str()[..6].to_string();
        let mut s = Stage::new("drummachine", me.clone(), ProjectId::new("p1"), h.clone());
        assert!(matches!(s.gate(crate::perm::PROJECT_EDIT, 0, name), Gate::Locked { .. }), "nothing checked yet");
        s.apply_view(view(&h, &me, true), 1_000);
        assert_eq!(s.source(1_000), Source::Host);
        assert!(s.gate(crate::perm::PROJECT_EDIT, 1_000, name).allowed());
        assert!(matches!(s.gate(crate::perm::STREAM_RECORD, 1_000, name), Gate::NeedsConsent { .. }));
        assert_eq!(s.strip(1_000)[0].user, me, "you first");
        // the host signs a certificate that says editing is denied
        let cert = Cert::issue(&host, &view(&h, &me, false), &me, 2_000, 60_000).unwrap();
        assert!(cert.verify());
        s.apply_cert(cert.clone(), 2_000).unwrap();
        // the host stops answering: the stored certificate decides
        let later = 1_000 + RE_AUTH_MS * STALE_AFTER + 1;
        assert_eq!(s.source(later), Source::Stored);
        match s.gate(crate::perm::PROJECT_EDIT, later, name) {
            Gate::Locked { why, open } => {
                assert_eq!(why, vec!["nothing allows it".to_string()]);
                assert_eq!(open.to_string(), "weirdnet-songnotes://collab/p1/settings");
            }
            g => panic!("{g:?}"),
        }
        assert!(s.status_line(later).contains("stored record"));
        // saved and loaded again (owner-only file)
        let path = std::env::temp_dir().join(format!("sn-stage-{}", std::process::id())).join("stage.json");
        s.save(&path).unwrap();
        let mut again = Stage::new("drummachine", me.clone(), ProjectId::new("p1"), h.clone());
        assert_eq!(again.load(&path, later), Ok(true));
        assert_eq!(again.source(later), Source::Stored);
        let restored = Stage::restore("drummachine", &ProjectId::new("p1"), &path, later).expect("restored from the file");
        assert_eq!((restored.host(), restored.source(later)), (&h, Source::Stored));
        assert!(Stage::restore("drummachine", &ProjectId::new("p2"), &path, later).is_none());
        // and when it expires, everything is locked
        assert_eq!(again.source(62_001), Source::None);
        assert!(!again.gate(crate::perm::PROJECT_EDIT, 62_001, name).allowed());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_forged_or_foreign_cert_is_refused() {
        let host = Keypair::generate_ed25519();
        let other = Keypair::generate_ed25519();
        let me_kp = Keypair::generate_ed25519();
        let (h, me) = (UserId::of_keypair(&host), UserId::of_keypair(&me_kp));
        let mut s = Stage::new("monitor", me.clone(), ProjectId::new("p1"), h.clone());
        let mut c = Cert::issue(&host, &view(&h, &me, false), &me, 0, 60_000).unwrap();
        // the person edits their stored certificate to allow themselves to edit
        c.rights[0].decision = Decision::Allowed;
        assert_eq!(s.apply_cert(c, 1), Err(CertError::Signature));
        // someone else's signature
        let c = Cert::issue(&other, &view(&h, &me, true), &me, 0, 60_000).unwrap();
        assert_eq!(s.apply_cert(c, 1), Err(CertError::Mismatch));
        // a certificate for someone else
        let c = Cert::issue(&host, &view(&h, &h, true), &h, 0, 60_000).unwrap();
        assert_eq!(s.apply_cert(c, 1), Err(CertError::Mismatch));
        let c = Cert::issue(&host, &view(&h, &me, true), &me, 0, 10).unwrap();
        assert_eq!(s.apply_cert(c, 11), Err(CertError::Expired));
        let new = Cert::issue(&host, &view(&h, &me, true), &me, 100, 60_000).unwrap();
        s.apply_cert(new, 101).unwrap();
        let old = Cert::issue(&host, &view(&h, &me, true), &me, 50, 60_000).unwrap();
        assert_eq!(s.apply_cert(old, 102), Err(CertError::Older));
    }
}
