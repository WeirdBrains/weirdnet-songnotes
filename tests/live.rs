//! P6b on an in-memory transport: a host and members of a live session, read-only members,
//! the host's changes reaching members, presence, a standby handover used when the host is
//! lost, a handover when the host leaves, and a kick ending a member's session.
use std::collections::BTreeMap;
use weirdnet_collab::{Approval, AuditKind};
use weirdnet_songnotes::live::{Failure, HOST_LOST_MS, Live, LiveEvent, LiveReq, LiveResp, PULL_MS};
use weirdnet_songnotes::{EDITOR, Keypair, UserId};

const T: i64 = 1_800_000_000_000;

/// Nodes by id; a node that is down is not in the map.
struct Mem(BTreeMap<UserId, Live>);

impl Mem {
    fn add(&mut self) -> UserId {
        let l = Live::new(Keypair::generate_ed25519(), "drummachine");
        let id = l.me().clone();
        self.0.insert(id.clone(), l);
        id
    }
    fn node(&mut self, u: &UserId) -> &mut Live {
        self.0.get_mut(u).unwrap()
    }
    fn send(&mut self, from: &UserId, to: &UserId, req: LiveReq, now: i64) -> Result<LiveResp, Failure> {
        match self.0.get_mut(to) {
            Some(n) => n.handle(from, req, now).map_err(Failure::Refused),
            None => Err(Failure::Unreachable),
        }
    }
    /// One round for `u`: tick, then its call and the answer.
    fn step(&mut self, u: &UserId, now: i64) -> Vec<LiveEvent> {
        let mut ev: Vec<LiveEvent> = self.node(u).tick(now).into_iter().collect();
        if let Some((to, req)) = self.node(u).next_call() {
            let r = self.send(u, &to, req, now);
            ev.extend(self.node(u).on_answer(r, now));
        }
        ev
    }
    fn state(&self, u: &UserId) -> Option<(Vec<u8>, u64)> {
        self.0[u].state().map(|(s, r)| (s.to_vec(), r))
    }
}

#[test]
fn read_only_members_follow_the_host_and_the_host_role_moves_on() {
    let mut net = Mem(BTreeMap::new());
    let (h, a, b, c) = (net.add(), net.add(), net.add(), net.add());
    let mut t = T;
    net.node(&h).host("jam", b"v1".to_vec(), t).unwrap();
    let link = net.node(&h).share_link(t).unwrap();
    assert_eq!(link.host.as_ref(), Some(&h));

    // Ana and Bob join by link; the host approves them
    for u in [&a, &b] {
        net.node(u).join(link.clone(), t).unwrap();
        assert_eq!(net.step(u, t), vec![LiveEvent::Waiting]);
        net.node(&h).session_mut().unwrap().approve(u, t).unwrap();
        t += 1;
        assert_eq!(net.step(u, t), vec![LiveEvent::Updated(1)]);
        assert_eq!(net.state(u), Some((b"v1".to_vec(), 1)));
    }
    // Cleo comes in on an Editor link that lets people in at once
    let elink = net.node(&h).session_mut().unwrap().share_link(EDITOR, 60_000, None, Approval::Auto, t).unwrap();
    net.node(&c).join(elink, t).unwrap();
    assert!(matches!(net.step(&c, t).as_slice(), [LiveEvent::Joined(r)] if r.as_str() == EDITOR));
    net.step(&c, t + 1);

    // presence: everyone online, in the drum machine, the host first
    let people = net.node(&h).people(t + 2);
    assert_eq!(people.iter().map(|p| &p.user).collect::<Vec<_>>(), vec![&h, &a, &b, &c]);
    assert!(people.iter().all(|p| p.online && p.app.as_deref() == Some("drummachine")));
    net.step(&a, t + 2);
    assert_eq!(net.node(&a).people(0).len(), 4, "members see the roster too");

    // members are read-only: a Viewer may not edit, and an Editor waits for co-editing
    let (to, req) = net.node(&a).propose(b"mine".to_vec()).unwrap();
    assert_eq!(net.send(&a, &to, req, t).unwrap_err(), Failure::Refused("not-allowed".into()));
    let (to, req) = net.node(&c).propose(b"mine".to_vec()).unwrap();
    assert_eq!(net.send(&c, &to, req, t).unwrap_err(), Failure::Refused("read-only".into()));
    assert_eq!(net.state(&h).unwrap().0, b"v1");

    // the host's change reaches the members
    assert_eq!(net.node(&h).publish(b"v2".to_vec()), Some(2));
    t += PULL_MS;
    for u in [&a, &b, &c] {
        assert_eq!(net.step(u, t), vec![LiveEvent::Updated(2)]);
    }

    // the host keeps a standby handover for the first to join (Ana), who gets the project
    net.node(&h).tick(t);
    assert_eq!(net.node(&h).successor(), Some(&a));
    t += PULL_MS;
    for u in [&a, &b, &c] {
        net.step(u, t);
    }
    assert_eq!(net.node(&b).successor(), Some(&a), "every member knows who hosts next");

    // the host is lost: after HOST_LOST_MS Ana takes over, and the others follow her
    let gone = net.0.remove(&h).unwrap();
    t += HOST_LOST_MS + 1;
    assert_eq!(net.step(&a, t), vec![LiveEvent::BecameHost]);
    assert!(net.node(&a).is_host());
    assert_eq!(net.step(&b, t), vec![LiveEvent::HostMoved(a.clone())]);
    assert_eq!(net.step(&c, t), vec![LiveEvent::HostMoved(a.clone())]);
    t += PULL_MS;
    for u in [&b, &c] {
        net.step(u, t);
        assert_eq!(net.0[u].host_id(), Some(&a));
        assert_eq!(net.state(u), Some((b"v2".to_vec(), 2)), "same state from the new host");
    }
    {
        let s = net.node(&a).session_mut().unwrap();
        let last = s.project().audit().entries().last().map(|e| e.kind.clone()).unwrap();
        assert_eq!(last, AuditKind::HostHandedOver { from: h.clone(), to: a.clone(), left: false });
        assert!(s.can(&a, weirdnet_songnotes::perm::SESSION_MANAGE, t));
    }
    drop(gone);

    // Ana changes it, then leaves on purpose: Bob (next by join time and online) takes over
    net.node(&a).publish(b"v3".to_vec());
    net.node(&a).tick(t);
    assert_eq!(net.node(&a).successor(), Some(&b));
    t += PULL_MS;
    for u in [&b, &c] {
        net.step(u, t);
    }
    let (to, req) = net.node(&a).leave(t).unwrap();
    assert_eq!(to, b);
    net.send(&a, &to, req, t).unwrap();
    assert!(net.node(&b).is_host() && !net.node(&a).is_host());
    assert_eq!(net.state(&b), Some((b"v3".to_vec(), 3)));
    // Cleo asks Ana, is told Bob hosts now, and reads from him
    t += PULL_MS;
    assert_eq!(net.step(&c, t), vec![LiveEvent::HostMoved(b.clone())]);
    t += PULL_MS;
    net.step(&c, t);
    assert_eq!(net.0[&c].host_id(), Some(&b));
    assert_eq!(net.state(&c), Some((b"v3".to_vec(), 3)));

    // a kick ends Cleo's session
    net.node(&b).session_mut().unwrap().kick(&c, t).unwrap();
    t += PULL_MS;
    assert_eq!(net.step(&c, t), vec![LiveEvent::Ended("not-member".into())]);
    assert_eq!(net.0[&c].ended(), Some("not-member"));
    assert!(net.0[&c].next_call().is_none(), "no more calls");
}

#[test]
fn forged_handovers_and_strangers_are_refused() {
    let mut net = Mem(BTreeMap::new());
    let (h, a, x) = (net.add(), net.add(), net.add());
    net.node(&h).host("jam", b"v1".to_vec(), T).unwrap();
    let link = net.node(&h).session_mut().unwrap().share_link(EDITOR, 60_000, None, Approval::Auto, T).unwrap();
    net.node(&a).join(link.clone(), T).unwrap();
    net.step(&a, T);
    // a stranger pulls: refused; a bad link: refused
    let pid = link.project.clone();
    let pull = LiveReq::Pull { project: pid.clone(), since: 0, app: "x".into(), addrs: vec![] };
    assert_eq!(net.send(&x, &h, pull, T).unwrap_err(), Failure::Refused("not-member".into()));
    assert_eq!(net.send(&x, &h, LiveReq::Join { link: "nope".into() }, T).unwrap_err(), Failure::Refused("bad-link".into()));
    // a stranger cannot hand Ana the session
    let (_, req) = {
        net.step(&a, T + 1);
        net.node(&h).tick(T + 1);
        net.node(&h).leave(T + 2).unwrap()
    };
    assert_eq!(net.send(&x, &a, req.clone(), T + 2).unwrap_err(), Failure::Refused("bad-handover".into()));
    assert!(!net.node(&a).is_host());
    net.send(&h, &a, req, T + 2).unwrap();
    assert!(net.node(&a).is_host());
}
