//! Golden tests: the role presets, the links, and the session flow.
use weirdnet_songnotes::perm::*;
use weirdnet_songnotes::*;

const T: i64 = 1_800_000_000_000;

fn kp() -> Keypair {
    Keypair::generate_ed25519()
}

fn uid(k: &Keypair) -> UserId {
    UserId::of_keypair(k)
}

/// Every role, with exactly the permissions it holds by preset.
fn preset(role: &str) -> Vec<&'static str> {
    let t = roles();
    ALL.iter().copied().filter(|p| t.grants(&RoleId::new(role), &Permission::new(*p))).collect()
}

#[test]
fn the_catalog_lists_every_permission_once() {
    let mut seen = std::collections::BTreeSet::new();
    for p in ALL {
        assert!(seen.insert(*p), "{p} listed twice");
    }
    assert_eq!(roles().catalog().len(), ALL.len(), "the role table and the constants agree");
    for p in roles().catalog() {
        assert!(ALL.contains(&p.as_str()), "{p} is not in perm::ALL");
    }
}

#[test]
fn the_host_holds_everything() {
    assert_eq!(preset(HOST), ALL);
}

#[test]
fn the_editor_preset() {
    assert_eq!(
        preset(EDITOR),
        [
            SESSION_JOIN,
            SESSION_INVITE,
            PRESENCE_READ,
            PROJECT_EDIT,
            PROJECT_LOAD,
            PROJECT_SAVE,
            RECORDING_LISTEN,
            RECORDING_EXPORT,
            FEED_READ,
            FEED_WRITE,
            STREAM_PUBLISH,
            STREAM_SUBSCRIBE,
            STREAM_RECORD,
            ROUTE_PUBLISH,
            MIC_TALK,
            MIC_LISTEN,
            CHAT_READ,
            CHAT_WRITE,
            TRANSPORT_CONTROL
        ]
    );
}

#[test]
fn the_engineer_preset() {
    assert_eq!(
        preset(ENGINEER),
        [
            SESSION_JOIN,
            PRESENCE_READ,
            RECORDING_LISTEN,
            RECORDING_EXPORT,
            FEED_READ,
            STREAM_SUBSCRIBE,
            STREAM_RECORD,
            ROUTE_PUBLISH,
            ROUTE_CONNECT,
            ROUTE_MANAGE,
            MIC_TALK,
            MIC_LISTEN,
            CHAT_READ,
            CHAT_WRITE
        ]
    );
    assert!(!preset(ENGINEER).contains(&PROJECT_EDIT), "an engineer does not change the project");
}

#[test]
fn the_viewer_and_listener_presets() {
    assert_eq!(preset(VIEWER), [SESSION_JOIN, PRESENCE_READ, RECORDING_LISTEN, FEED_READ, STREAM_SUBSCRIBE, MIC_LISTEN, CHAT_READ, CHAT_WRITE]);
    assert_eq!(preset(LISTENER), [SESSION_JOIN, RECORDING_LISTEN, STREAM_SUBSCRIBE, MIC_LISTEN, CHAT_READ]);
    assert_eq!(roles().default_role(), Some(&RoleId::new(VIEWER)), "a new invitee is a viewer");
    for p in preset(LISTENER) {
        assert!(preset(VIEWER).contains(&p), "{p}: a viewer can do whatever a listener can");
    }
}

#[test]
fn nobody_but_the_host_manages_or_reads_the_manage_permissions() {
    for r in [EDITOR, ENGINEER, VIEWER, LISTENER] {
        for p in [SESSION_MANAGE, MIC_MANAGE, MIC_RECORD, CHAT_MANAGE] {
            assert!(!preset(r).contains(&p), "{r} must not hold {p}");
        }
    }
}

#[test]
fn the_gates() {
    let t = roles();
    for p in [STREAM_RECORD, MIC_RECORD, ROUTE_CONNECT] {
        assert_eq!(t.gate_of(&Permission::new(p)), Some(&weirdnet_collab::Gate::OwnerConsent), "{p}");
    }
    assert_eq!(t.gate_of(&Permission::new(MIC_TALK)), Some(&weirdnet_collab::Gate::Local("mic switch".into())));
    for p in ALL {
        if ![STREAM_RECORD, MIC_RECORD, ROUTE_CONNECT, MIC_TALK].contains(p) {
            assert!(t.gate_of(&Permission::new(*p)).is_none(), "{p} has no gate");
        }
    }
}

#[test]
fn who_may_invite_whom() {
    let t = roles();
    for target in [EDITOR, ENGINEER, VIEWER, LISTENER] {
        assert!(t.may_invite_as(&RoleId::new(HOST), &RoleId::new(target)));
    }
    assert!(t.may_invite_as(&RoleId::new(EDITOR), &RoleId::new(VIEWER)));
    for target in [EDITOR, ENGINEER, LISTENER, HOST] {
        assert!(!t.may_invite_as(&RoleId::new(EDITOR), &RoleId::new(target)), "an editor does not make {target} links");
    }
    for creator in [ENGINEER, VIEWER, LISTENER] {
        assert!(!t.may_invite_as(&RoleId::new(creator), &RoleId::new(VIEWER)));
    }
}

// ---- links ----------------------------------------------------------------------------------

#[test]
fn join_links_round_trip() {
    for (p, i) in [("summer-beat", "inv-1"), ("a.b c/d", "x%y.z"), ("ünï", "e")] {
        let l = JoinLink::new(ProjectId::new(p), weirdnet_collab::RecordId::new(i));
        let s = l.to_string();
        assert!(s.starts_with("weirdnet-songnotes://join/"));
        assert!(!s.contains(' '));
        assert_eq!(s.parse::<JoinLink>().unwrap(), l, "{s}");
        assert_eq!(JoinLink::from_token(&l.token()).unwrap(), l);
    }
}

#[test]
fn a_join_link_has_a_fixed_form() {
    let l = JoinLink::new(ProjectId::new("summer-beat"), weirdnet_collab::RecordId::new("i1"));
    assert_eq!(l.to_string(), "weirdnet-songnotes://join/summer-beat.i1");
    let odd = JoinLink::new(ProjectId::new("a b"), weirdnet_collab::RecordId::new("c.d"));
    assert_eq!(odd.to_string(), "weirdnet-songnotes://join/a%20b.c%2Ed");
}

#[test]
fn bad_join_links_are_refused() {
    for bad in [
        "",
        "https://x/join/a.b",
        "weirdnet-songnotes://join/",
        "weirdnet-songnotes://join/abc",
        "weirdnet-songnotes://join/.b",
        "weirdnet-songnotes://join/a.",
        "weirdnet-songnotes://join/a.b.c",
        "weirdnet-songnotes://join/a%zz.b",
        "weirdnet-songnotes://join/a%4.b",
    ] {
        assert!(bad.parse::<JoinLink>().is_err(), "{bad:?} should not parse");
    }
    assert_eq!("weirdnet-songnotes://collab/p/chat".parse::<JoinLink>(), Err(LinkError::Form));
    assert_eq!("nope".parse::<JoinLink>(), Err(LinkError::Scheme));
}

#[test]
fn deep_links() {
    let d: DeepLink = "weirdnet-songnotes://collab/summer-beat/people".parse().unwrap();
    assert_eq!(d, DeepLink { project: ProjectId::new("summer-beat"), panel: Panel::People });
    assert_eq!(d.to_string(), "weirdnet-songnotes://collab/summer-beat/people");
    let bare: DeepLink = "weirdnet-songnotes://collab/summer-beat".parse().unwrap();
    assert_eq!(bare.panel, Panel::Collab);
    let future: DeepLink = "weirdnet-songnotes://collab/p/mixer".parse().unwrap();
    assert_eq!(future.panel, Panel::Other("mixer".into()));
    assert_eq!(future.to_string(), "weirdnet-songnotes://collab/p/mixer", "an unknown panel survives a round trip");
    for p in [Panel::Collab, Panel::People, Panel::Chat, Panel::Stage, Panel::Routing, Panel::Recordings, Panel::Settings] {
        let l = DeepLink { project: ProjectId::new("x y"), panel: p };
        assert_eq!(l.to_string().parse::<DeepLink>().unwrap(), l);
    }
    for bad in
        ["weirdnet-songnotes://collab/", "weirdnet-songnotes://collab//chat", "weirdnet-songnotes://collab/p/a/b", "weirdnet-songnotes://join/p.i"]
    {
        assert!(bad.parse::<DeepLink>().is_err(), "{bad:?}");
    }
}

#[test]
fn any_link() {
    assert!(matches!("weirdnet-songnotes://join/p.i".parse::<AnyLink>(), Ok(AnyLink::Join(_))));
    assert!(matches!("weirdnet-songnotes://collab/p/chat".parse::<AnyLink>(), Ok(AnyLink::Open(_))));
    assert_eq!("weirdnet-songnotes://other/x".parse::<AnyLink>(), Err(LinkError::Form));
}

// ---- the session ----------------------------------------------------------------------------

#[test]
fn standalone_host_mode_viewer_default_and_host_approval() {
    let host = kp();
    let mut s = Session::standalone("summer-beat", host.clone(), T).unwrap();
    let link = s.quick_link(T + 1).unwrap();
    let text = link.to_string();
    let guest = kp();
    let parsed: JoinLink = text.parse().unwrap();
    assert_eq!(s.join(&parsed, &uid(&guest), T + 2).unwrap(), Joined::Pending);
    assert!(!s.can(&uid(&guest), RECORDING_LISTEN, T + 3), "waiting is not membership");
    assert_eq!(s.pending(), [uid(&guest)]);
    s.approve(&uid(&guest), T + 4).unwrap();
    assert!(s.can(&uid(&guest), RECORDING_LISTEN, T + 5));
    assert!(s.can(&uid(&guest), CHAT_WRITE, T + 5));
    assert!(!s.can(&uid(&guest), PROJECT_EDIT, T + 5), "a viewer does not edit");
    assert!(!s.can(&uid(&guest), SESSION_INVITE, T + 5));
    assert!(s.can(&s.me(), SESSION_MANAGE, T + 5));
    // a link expires after a day
    let late = kp();
    assert!(s.join(&parsed, &uid(&late), T + 2 * 86_400_000).is_err());
}

#[test]
fn deny_turns_a_person_away() {
    let mut s = Session::standalone("p", kp(), T).unwrap();
    let link = s.quick_link(T).unwrap();
    let g = kp();
    s.join(&link, &uid(&g), T + 1).unwrap();
    s.deny(&uid(&g), T + 2).unwrap();
    assert!(s.pending().is_empty());
    assert!(!s.can(&uid(&g), PRESENCE_READ, T + 3));
}

#[test]
fn a_link_for_another_project_is_refused() {
    let mut a = Session::host("a", kp(), T).unwrap();
    let mut b = Session::host("b", kp(), T).unwrap();
    let link = a.quick_link(T).unwrap();
    assert_eq!(b.join(&link, &uid(&kp()), T + 1), Err(SessionError::WrongProject));
}

#[test]
fn links_with_roles_and_direct_invites() {
    let mut s = Session::host("p", kp(), T).unwrap();
    let link = s.share_link(EDITOR, 1000, Some(1), Approval::Auto, T).unwrap();
    let ana = kp();
    assert_eq!(s.join(&link, &uid(&ana), T + 1).unwrap(), Joined::Member(RoleId::new(EDITOR)));
    assert!(s.can(&uid(&ana), PROJECT_EDIT, T + 2));
    assert!(s.join(&link, &uid(&kp()), T + 2).is_err(), "one use");
    let ben = kp();
    let inv = s.invite_contact(&uid(&ben), ENGINEER, 1000, T + 3).unwrap();
    let as_link = JoinLink::new(s.project().id().clone(), inv.id);
    assert!(s.join(&as_link, &uid(&kp()), T + 4).is_err(), "not the addressee");
    assert_eq!(s.join(&as_link, &uid(&ben), T + 4).unwrap(), Joined::Member(RoleId::new(ENGINEER)));
    assert!(s.can(&uid(&ben), ROUTE_MANAGE, T + 5));
}

#[test]
fn recording_a_bandmate_asks_for_their_consent() {
    let mut s = Session::host("p", kp(), T).unwrap();
    let (ana, ben) = (kp(), kp());
    let l = s.share_link(EDITOR, 1000, None, Approval::Auto, T).unwrap();
    s.join(&l, &uid(&ana), T + 1).unwrap();
    let l = s.share_link(ENGINEER, 1000, None, Approval::Auto, T).unwrap();
    s.join(&l, &uid(&ben), T + 1).unwrap();
    // asking whether Ben may record Ana's stream: not yet, and the request says whose answer it needs
    let e = s.can_audio(&uid(&ben), STREAM_RECORD, &uid(&ana), Some("ana-dry"), T + 2);
    assert_eq!(e.decision, Decision::NeedsConsent { owner: uid(&ana) });
    let req = s.consent_request(&uid(&ben), STREAM_RECORD, &uid(&ana), Some("ana-dry"), T + 2).unwrap();
    assert_eq!(req.message("Ben"), "Ben wants to record your audio (ana-dry)");
    assert_eq!(req.owner, uid(&ana));
    // someone else cannot answer for Ana, not even the host
    assert_eq!(s.grant(&kp(), &req, Duration::Once, T + 3), Err(SessionError::NotYours));
    assert!(!s.can_audio(&uid(&ben), STREAM_RECORD, &uid(&ana), Some("ana-dry"), T + 3).allowed());
    // Ana says yes, for that stream only
    s.grant(&ana, &req, Duration::Always, T + 4).unwrap();
    assert!(s.can_audio(&uid(&ben), STREAM_RECORD, &uid(&ana), Some("ana-dry"), T + 5).allowed());
    assert!(!s.can_audio(&uid(&ben), STREAM_RECORD, &uid(&ana), Some("ana-mix"), T + 5).allowed());
    assert!(s.consent_request(&uid(&ben), STREAM_RECORD, &uid(&ana), Some("ana-dry"), T + 5).is_none(), "nothing left to ask");
    // a viewer cannot ask at all: the role does not hold the permission
    let v = kp();
    let l = s.quick_link(T).unwrap();
    s.join(&l, &uid(&v), T + 6).unwrap();
    s.approve(&uid(&v), T + 7).unwrap();
    assert!(s.consent_request(&uid(&v), STREAM_RECORD, &uid(&ana), None, T + 8).is_none());
    // routing and talkback recording read right in the prompt
    let r = ConsentRequest {
        project: s.project().id().clone(),
        requester: uid(&ben),
        owner: uid(&ana),
        permission: Permission::new(ROUTE_CONNECT),
        stream: None,
    };
    assert_eq!(r.message("Ben"), "Ben wants to connect to your audio");
}

#[test]
fn explain_shows_the_chain() {
    let mut s = Session::host("p", kp(), T).unwrap();
    let g = kp();
    let l = s.share_link(LISTENER, 1000, None, Approval::Auto, T).unwrap();
    s.join(&l, &uid(&g), T + 1).unwrap();
    let e = s.explain(&uid(&g), CHAT_WRITE, T + 2);
    assert_eq!(e.decision, Decision::Denied);
    assert_eq!(e.chain, [Step::RoleDefault { role: RoleId::new(LISTENER), granted: false }, Step::DefaultDeny]);
}

#[test]
fn a_saved_session_resumes_with_members_links_and_pending_people() {
    let host = kp();
    let mut s = Session::host("jam", host.clone(), T).unwrap();
    let link = s.quick_link(T).unwrap();
    let (g, w) = (kp(), kp());
    s.join(&link, &uid(&g), T + 1).unwrap();
    s.approve(&uid(&g), T + 2).unwrap();
    s.join(&link, &uid(&w), T + 3).unwrap();

    let saved = serde_json::to_string(&s.into_project()).unwrap();
    let mut back = Session::resume(serde_json::from_str(&saved).unwrap(), host.clone());
    assert_eq!(back.me(), uid(&host));
    assert!(back.can(&uid(&g), SESSION_JOIN, T + 4), "members survive");
    assert_eq!(back.pending(), vec![uid(&w)], "so do people waiting");
    back.approve(&uid(&w), T + 5).unwrap();
    let again = back.quick_link(T + 6).unwrap();
    assert_ne!(again.invite, link.invite);
    assert_eq!(back.join(&link, &uid(&kp()), T + 7).unwrap(), Joined::Pending, "the old link still works");

    let guest_view = Session::resume(back.project().clone(), g.clone());
    assert_eq!(guest_view.me(), uid(&g));
    assert!(!guest_view.can(&uid(&g), SESSION_INVITE, T + 8), "a viewer copy grants nothing extra");
}

#[test]
fn a_join_link_can_name_the_host_and_dial_hints() {
    let host = uid(&kp());
    let base = JoinLink::new(ProjectId::new("summer beat"), weirdnet_collab::RecordId::new("i0123"));
    let named = base.clone().with_host(host.clone());
    let hinted = named.clone().with_addrs(["/ip4/127.0.0.1/tcp/4001".to_string(), "/dns4/x.example/udp/1/quic-v1".to_string()]);
    let no_host = base.clone().with_addrs(["/ip4/10.0.0.1/tcp/1".to_string()]);
    for l in [&base, &named, &hinted, &no_host] {
        assert_eq!(l.to_string().parse::<JoinLink>().unwrap(), *l, "{l}");
    }
    assert_eq!(hinted.to_string().parse::<JoinLink>().unwrap().host, Some(host));
    // a 0.1 link has two parts and still parses
    assert_eq!("weirdnet-songnotes://join/summer%20beat.i0123".parse::<JoinLink>().unwrap(), base);
    for bad in [
        "weirdnet-songnotes://join/p.i.",
        "weirdnet-songnotes://join/p.i.not-a-peer",
        "weirdnet-songnotes://join/p.i..",
        "weirdnet-songnotes://join/p.i.x.y.z",
    ] {
        assert!(bad.parse::<JoinLink>().is_err(), "{bad}");
    }
}

#[test]
fn a_shared_link_names_its_host() {
    let host = kp();
    let mut s = Session::host("p", host.clone(), T).unwrap();
    assert_eq!(s.quick_link(T).unwrap().host, Some(uid(&host)));
}

// ---- the protocol ----------------------------------------------------------------------------

#[test]
fn the_protocol_and_the_audit_lines() {
    use weirdnet_songnotes::service::*;
    assert_eq!(protocol().as_str(), "/songnotes/collab/1");
    let host = kp();
    let mut s = Session::host("jam", host.clone(), T).unwrap();
    let g = kp();
    let link = s.share_link(VIEWER, 60_000, None, Approval::Auto, T).unwrap();
    s.join(&link, &uid(&g), T + 1).unwrap();
    s.project_mut().set_role(&host, &uid(&g), &RoleId::new(EDITOR), T + 2).unwrap();
    s.project_mut().kick(&host, &uid(&g), T + 3).unwrap();
    let name = |u: &UserId| if *u == uid(&host) { "Ana".to_string() } else { "Ben".to_string() };
    let lines: Vec<String> = s.project().audit_for(&uid(&host)).iter().map(|e| audit_line(e, name)).collect();
    assert_eq!(lines, ["Ana made a viewer link", "Ben joined as viewer", "Ana changed Ben from viewer to editor", "Ana removed Ben"]);

    let view = ProjectView {
        project: s.project().id().clone(),
        title: "Jam".into(),
        host: uid(&host),
        standing: Standing::Member(RoleId::new(HOST)),
        people: vec![Person {
            user: uid(&host),
            role: RoleId::new(HOST),
            apps: vec![Here { app: "collab".into(), activity: Activity::Active, at_ms: T, peer: None }],
        }],
        audit: s.project().audit_for(&uid(&host)).into_iter().cloned().collect(),
        at_ms: T,
        consent_requests: vec![],
        grants: vec![],
        rights: vec![],
    };
    assert!(view.audit_verifies());
    assert_eq!(view.person(&uid(&host)).unwrap().apps[0].app, "collab");
    assert!(view.person(&uid(&g)).is_none());
    let mut forged = view.clone();
    forged.audit[1].at_ms += 1;
    assert!(!forged.audit_verifies(), "a changed entry fails its signature");
}

#[test]
fn an_owner_signs_a_grant_on_their_own_node_and_takes_it_back() {
    use weirdnet_songnotes::service::*;
    let host = kp();
    let mut s = Session::host("jam", host.clone(), T).unwrap();
    let (owner, eng) = (kp(), kp());
    for (k, role) in [(&owner, EDITOR), (&eng, ENGINEER)] {
        let l = s.share_link(role, 60_000, None, Approval::Auto, T).unwrap();
        s.join(&l, &uid(k), T + 1).unwrap();
    }
    let req = s.consent_request(&uid(&eng), STREAM_RECORD, &uid(&owner), Some("guitar"), T + 2).expect("recording needs the owner");
    let name = |u: &UserId| if *u == uid(&owner) { "Ana".to_string() } else { "Ben".to_string() };
    let before = s.can_audio(&uid(&eng), STREAM_RECORD, &uid(&owner), Some("guitar"), T + 2);
    assert_eq!(decision_word(&before.decision, name), "needs Ana's consent");
    assert!(why_lines(&before, name).iter().any(|l| l == "Ana has not said yes"), "{:?}", why_lines(&before, name));

    // signed on the owner's node, with no project there, and taken in by the host
    let g = sign_grant(&owner, &req, Duration::Always, false, T + 3).unwrap();
    assert!(g.id.as_str().starts_with('g') && g.id.as_str().len() == 33);
    assert_eq!(streams_word(&g), "guitar");
    s.project_mut().accept_consent(g.clone()).unwrap();
    let after = s.can_audio(&uid(&eng), STREAM_RECORD, &uid(&owner), Some("guitar"), T + 4);
    assert_eq!(decision_word(&after.decision, name), "allowed");
    assert!(why_lines(&after, name).iter().any(|l| l == "Ana said yes, always"));
    assert!(!s.can_audio(&uid(&eng), STREAM_RECORD, &uid(&owner), Some("vocals"), T + 4).allowed(), "only the named stream");

    let r = sign_revocation(&owner, &g, T + 5).unwrap();
    s.project_mut().accept_revocation(r).unwrap();
    assert!(!s.can_audio(&uid(&eng), STREAM_RECORD, &uid(&owner), Some("guitar"), T + 6).allowed(), "taken back");

    // someone else cannot revoke it
    let g2 = sign_grant(&owner, &req, Duration::Always, true, T + 7).unwrap();
    assert_eq!(streams_word(&g2), "all streams");
    s.project_mut().accept_consent(g2.clone()).unwrap();
    assert!(s.project_mut().accept_revocation(sign_revocation(&eng, &g2, T + 8).unwrap()).is_err());

    // a member override and the line that names it
    s.project_mut().set_rule(&host, weirdnet_collab::Subject::Member(uid(&eng)), CHAT_WRITE, weirdnet_collab::Effect::Deny, None, T + 9).unwrap();
    let e = s.explain(&uid(&eng), CHAT_WRITE, T + 10);
    assert_eq!(decision_word(&e.decision, name), "denied");
    let lines = why_lines(&e, |u| if *u == uid(&host) { "Host".to_string() } else { name(u) });
    assert!(lines[0].starts_with("a rule for this person denies it (rule ") && lines[0].ends_with("set by Host)"), "{lines:?}");
}

#[test]
fn chat_follows_the_songnotes_roles_and_mentions_resolve_by_id_ends() {
    use weirdnet_collab::{ChatLog, ChatMessage};
    use weirdnet_songnotes::service::{chat_perms, mentions_in};
    let host = kp();
    let mut s = Session::host("jam", host.clone(), T).unwrap();
    let (ed, li) = (kp(), kp());
    for (k, role) in [(&ed, EDITOR), (&li, LISTENER)] {
        let l = s.share_link(role, 60_000, None, Approval::Auto, T).unwrap();
        s.join(&l, &uid(k), T + 1).unwrap();
    }
    let people = vec![uid(&host), uid(&ed), uid(&li)];
    let tail: String = uid(&li).as_str().chars().rev().take(5).collect::<Vec<_>>().into_iter().rev().collect();
    let text = format!("hey @{tail}, and @{tail} again, @abc is too short, @nobodyhere");
    assert_eq!(mentions_in(&text, &people), vec![uid(&li)]);
    assert!(mentions_in("@12D3KooW", &people).is_empty(), "a prefix everyone shares names nobody");

    let (mut log, pm) = (ChatLog::default(), chat_perms());
    let m = ChatMessage::sign(&ed, s.project().id(), &text, mentions_in(&text, &people), T + 2).unwrap();
    log.post(s.project(), &pm, &uid(&ed), m.clone(), T + 2).unwrap();
    assert!(log.items()[0].mentions(&uid(&li)));
    let lm = ChatMessage::sign(&li, s.project().id(), "can I talk?", vec![], T + 3).unwrap();
    assert!(log.post(s.project(), &pm, &uid(&li), lm, T + 3).is_err(), "listeners read only");
    assert_eq!(log.since(s.project(), &pm, &uid(&li), 0, T + 3).unwrap().len(), 1);
    assert!(log.delete(s.project(), &pm, &uid(&host), &m.id, T + 4).is_ok(), "the host moderates");
}
