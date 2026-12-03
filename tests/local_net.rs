//! The local control channel over loopback: a stage app in the registry gets the collab app's
//! view and certificate, opens a panel, pushes its status and asks whether someone talks; a peer not in the registry is
//! refused.
use std::sync::{Arc, Mutex};
use std::time::Duration;
use weirdnet_net::{DiscoveryMode, Handler, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::net::{NetDialer, Server};
use weirdnet_service::{Client, ServiceError, SessionOptions};
use weirdnet_songnotes::local::{self, ControlService, Entry, LocalView, Registry, Req, Resp};
use weirdnet_songnotes::service::PeerRight;
use weirdnet_songnotes::stage::{CERT_TTL_MS, Cert, Gate, Stage};
use weirdnet_songnotes::{Activity, Decision, Explained, Keypair, Permission, Person, ProjectId, ProjectView, RoleId, Standing, Step, UserId};

struct H;
impl Handler<String, String> for H {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

/// What a collab-side node serves with: the registry, a log of requests seen, the host key.
type Serve = (Registry, Arc<Mutex<Vec<Req>>>, Keypair);

struct N {
    key: Keypair,
    client: Client,
    dialer: Arc<NetDialer<String, String>>,
    node: Arc<Node<String, String>>,
    _server: Option<Server>,
}

fn node(serve: Option<Serve>) -> N {
    let key = Keypair::generate_ed25519();
    let cfg = NodeConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".parse().unwrap()], discovery: DiscoveryMode::Disabled, ..Default::default() };
    let node = Arc::new(Node::start(&WEIRDNET, key.clone(), cfg, Arc::new(H)).unwrap());
    let server = serve.map(|(registry, seen, host)| {
        let me = UserId::of_keypair(&key);
        let svc = ControlService::new(registry, move |peer: String, r: Req| {
            let (seen, host, me) = (seen.clone(), host.clone(), me.clone());
            async move {
                seen.lock().unwrap().push(r.clone());
                let _ = peer;
                match r {
                    Req::View { project, .. } if project == "p1" => {
                        let view = view(&UserId::of_keypair(&host), &me);
                        let cert = Cert::issue(&host, &view, &me, now(), CERT_TTL_MS).ok();
                        Resp::View(Box::new(LocalView { me, view, cert, host_addrs: vec!["/ip4/127.0.0.1/tcp/1".into()] }))
                    }
                    Req::Peers { project, permission } if project == "p1" => Resp::Peers(vec![PeerRight {
                        peer: "dm-peer".into(),
                        user: me.clone(),
                        app: "drummachine".into(),
                        right: Explained {
                            who: me.clone(),
                            permission: Permission::new(&permission),
                            decision: Decision::Allowed,
                            chain: vec![Step::OwnAudio],
                        },
                    }]),
                    Req::Peers { .. } => Resp::Refused("unknown-project".into()),
                    Req::View { .. } => Resp::Refused("unknown-project".into()),
                    Req::Talking { project } => Resp::Talking(project == "p1"),
                    _ => Resp::Done,
                }
            }
        });
        Server::builder(&node).service(&local::protocol(), svc, Arc::new(local::authorizer()), SessionOptions::default()).start().unwrap()
    });
    let dialer = Arc::new(NetDialer::new(node.clone()));
    N { key, client: Client::new(dialer.clone()), dialer, node, _server: server }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

fn view(host: &UserId, me: &UserId) -> ProjectView {
    let right = |p: &str, d| Explained { who: me.clone(), permission: Permission::new(p), decision: d, chain: vec![Step::DefaultDeny] };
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
        rights: vec![right(weirdnet_songnotes::perm::PROJECT_EDIT, Decision::Denied)],
        at_ms: now(),
    }
}

fn addrs(n: &N) -> Vec<String> {
    for _ in 0..100 {
        let a: Vec<String> = n.node.reachable_addrs().into_iter().filter(|a| a.contains("/127.0.0.1/")).collect();
        if !a.is_empty() {
            return a;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("no address")
}

fn entry(n: &N, app: &str) -> Entry {
    Entry { instance: format!("{app}-1"), app: app.into(), pid: std::process::id(), peer: n.node.peer_id().to_string(), addrs: addrs(n), since_ms: 1 }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_registered_stage_app_gets_the_view_and_a_stranger_is_refused() {
    let dir = std::env::temp_dir().join(format!("sn-local-net-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let registry = Registry::open(&dir).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let host = Keypair::generate_ed25519();
    let collab = node(Some((Registry::open(&dir).unwrap(), seen.clone(), host.clone())));
    let (stage_app, stranger) = (node(None), node(None));
    let ce = entry(&collab, local::COLLAB_APP);
    let _g1 = registry.register(&ce).unwrap();
    let _g2 = registry.register(&entry(&stage_app, "drummachine")).unwrap();
    let found = registry.of_app(local::COLLAB_APP);
    assert_eq!(found, vec![ce.clone()]);
    for n in [&stage_app, &stranger] {
        n.dialer.hint(ce.peer.parse().unwrap(), ce.addrs.iter().map(|a| a.parse().unwrap()).collect());
    }

    let lv = local::view_from(&stage_app.client, &ce, "p1", "drummachine", Activity::Active).await.unwrap();
    let me = UserId::of_keypair(&collab.key);
    assert_eq!(lv.me, me);
    assert_eq!(lv.host_addrs, vec!["/ip4/127.0.0.1/tcp/1".to_string()]);
    let mut st = Stage::new("drummachine", lv.me.clone(), lv.view.project.clone(), lv.view.host.clone());
    st.apply_view(lv.view, now());
    st.apply_cert(lv.cert.expect("a certificate"), now()).unwrap();
    assert!(matches!(st.gate(weirdnet_songnotes::perm::PROJECT_EDIT, now(), |u| u.to_string()), Gate::Locked { .. }));
    st.lost_host();
    assert!(
        matches!(st.gate(weirdnet_songnotes::perm::PROJECT_EDIT, now(), |u| u.to_string()), Gate::Locked { .. }),
        "the stored cert still decides"
    );

    match local::view_from(&stage_app.client, &ce, "nope", "drummachine", Activity::Idle).await {
        Err(ServiceError::Refused { reason }) => assert_eq!(reason, "unknown-project"),
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(local::open_in(&stage_app.client, &ce, "weirdnet-songnotes://collab/p1/people").await.unwrap(), Resp::Done);
    assert_eq!(local::push_status(&stage_app.client, &ce, "drummachine", "p1", "viewer").await.unwrap(), Resp::Done);
    assert!(local::talking(&stage_app.client, &ce, "p1").await.unwrap(), "someone talks in p1");

    // who may listen, passed through the collab app, into a gate a stream authoriser can ask
    let rows = local::peers_from(&stage_app.client, &ce, "p1", weirdnet_songnotes::perm::ROUTE_CONNECT).await.unwrap();
    let mut gate = weirdnet_songnotes::stage::PeerGate::new(weirdnet_songnotes::perm::ROUTE_CONNECT);
    gate.apply(&rows, 10);
    assert!(gate.check("dm-peer", 11).is_ok());
    assert!(gate.check("someone", 11).is_err());
    assert!(local::peers_from(&stage_app.client, &ce, "p2", weirdnet_songnotes::perm::ROUTE_CONNECT).await.is_err());
    assert!(!local::talking(&stage_app.client, &ce, "p2").await.unwrap());
    let n = seen.lock().unwrap().len();
    assert_eq!(n, 8);

    // not in the registry: refused before the handler runs
    match local::open_in(&stranger.client, &ce, "weirdnet-songnotes://collab/p1/people").await {
        Err(ServiceError::Refused { reason }) => assert_eq!(reason, "not-local"),
        other => panic!("expected not-local, got {other:?}"),
    }
    assert_eq!(seen.lock().unwrap().len(), n);
    let _ = std::fs::remove_dir_all(&dir);
}
