//! The peer gate and the 0.11 wire additions.
use weirdnet_songnotes::service::{Here, PEER_PERMISSIONS, PeerRight};
use weirdnet_songnotes::stage::PeerGate;
use weirdnet_songnotes::{Decision, Explained, Keypair, Permission, Step, UserId, perm};

fn uid(who: &str) -> UserId {
    let mut seed = [0u8; 32];
    seed[..who.len()].copy_from_slice(who.as_bytes());
    UserId::of_keypair(&Keypair::ed25519_from_bytes(seed).unwrap())
}

fn right(who: &str, ok: bool) -> Explained {
    Explained {
        who: uid(who),
        permission: Permission::new(perm::ROUTE_CONNECT),
        decision: if ok { Decision::Allowed } else { Decision::Denied },
        chain: vec![if ok { Step::RoleDefault { role: "engineer".into(), granted: true } } else { Step::NotMember }],
    }
}

fn row(peer: &str, who: &str, ok: bool) -> PeerRight {
    PeerRight { peer: peer.into(), user: uid(who), app: "controller".into(), right: right(who, ok) }
}

#[test]
fn the_gate_refuses_until_answered_then_follows_the_answer() {
    let mut g = PeerGate::new(perm::ROUTE_CONNECT).with_ttl(10_000);
    assert!(g.check("p1", 0).unwrap_err().contains("no answer"));
    g.apply(&[row("p1", "ann", true), row("p2", "bob", false)], 1_000);
    assert_eq!(g.check("p1", 2_000), Ok(uid("ann")));
    let no = g.check("p2", 2_000).unwrap_err();
    assert!(no.contains("may not route.connect") && no.contains("not a member"), "{no}");
    assert!(g.check("p3", 2_000).unwrap_err().contains("not an app of a member"));
    // a newer answer replaces the old one
    g.apply(&[row("p2", "bob", true)], 3_000);
    assert!(g.check("p1", 4_000).is_err());
    assert!(g.check("p2", 4_000).is_ok());
    // and the gate closes once the answer is too old
    assert!(g.fresh(13_000));
    assert!(g.check("p2", 13_001).unwrap_err().contains("too old"));
}

#[test]
fn the_gate_ignores_answers_for_another_permission() {
    let mut g = PeerGate::new(perm::ROUTE_CONNECT);
    let mut r = row("p1", "ann", true);
    r.right.permission = Permission::new(perm::STREAM_RECORD);
    g.apply(&[r], 0);
    assert!(g.check("p1", 1).is_err());
    assert_eq!(PEER_PERMISSIONS, &[perm::ROUTE_CONNECT]);
}

#[test]
fn old_reports_and_views_still_read() {
    // what a 0.10 peer sends: no `peer`, no `host_addrs`
    let here: Here = serde_json::from_str(r#"{"app":"collab","activity":"Active","at_ms":5}"#).unwrap();
    assert_eq!(here.peer, None);
    // and what this version sends for those leaves them out, so a 0.10 peer reads it the same
    let back = serde_json::to_value(&here).unwrap();
    assert!(back.get("peer").is_none());
    let with = Here { peer: Some("p1".into()), ..here };
    assert_eq!(serde_json::to_value(&with).unwrap()["peer"], "p1");
}
