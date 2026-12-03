//! The transport protocol over real loopback nodes: a follower learns the host's clock and plan,
//! is listed as ready, and may change the transport only when allowed.
use std::sync::{Arc, Mutex};
use std::time::Duration;
use weirdnet_net::{DiscoveryMode, Handler, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::net::{NetDialer, Server};
use weirdnet_service::{Client, ServiceError, SessionOptions};
use weirdnet_songnotes::Keypair;
use weirdnet_songnotes::transport::service::{TransportService, authorizer, control, sync};
use weirdnet_songnotes::transport::{Control, Ready, TransportFollower, TransportHost, monotonic_ns, protocol};

struct H;
impl Handler<String, String> for H {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

fn node() -> Arc<Node<String, String>> {
    let cfg = NodeConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".parse().unwrap()], discovery: DiscoveryMode::Disabled, ..Default::default() };
    Arc::new(Node::start(&WEIRDNET, Keypair::generate_ed25519(), cfg, Arc::new(H)).unwrap())
}

fn addrs(n: &Node<String, String>) -> Vec<weirdnet_net::Multiaddr> {
    for _ in 0..100 {
        let a: Vec<_> = n.reachable_addrs().into_iter().filter(|a| a.contains("/127.0.0.1/")).collect();
        if !a.is_empty() {
            return a.iter().map(|s| s.parse().unwrap()).collect();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("no address")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_follower_syncs_and_controls_when_allowed() {
    let (h, f) = (node(), node());
    let host = Arc::new(Mutex::new(TransportHost::new(100.0, 4)));
    let allowed = Arc::new(Mutex::new(false));
    let a2 = allowed.clone();
    let svc = TransportService { host: host.clone(), clock: Arc::new(monotonic_ns), may_control: Arc::new(move |_| *a2.lock().unwrap()) };
    let _server = Server::builder(&h).service(&protocol(), Arc::new(svc), Arc::new(authorizer()), SessionOptions::default()).start().unwrap();
    let dialer = Arc::new(NetDialer::new(f.clone()));
    dialer.hint(h.peer_id(), addrs(&h));
    let client = Client::new(dialer);
    let to = h.peer_id().to_string();
    let fol = Mutex::new(TransportFollower::new());
    fol.lock().unwrap().set_ready(Ready { app: "metronome".into(), instance: "m1".into(), output_latency_frames: 0, sample_rate: 48_000 });
    // one process, one clock: the true offset is 0
    assert!(sync(&client, &to, &fol, &monotonic_ns).await.unwrap(), "the first sync brings the plan");
    for _ in 0..9 {
        sync(&client, &to, &fol, &monotonic_ns).await.unwrap();
    }
    let c = fol.lock().unwrap().clock().unwrap();
    assert!(c.offset_ns.unsigned_abs() < 2_000_000, "offset {} ns with a {} ns round trip", c.offset_ns, c.rtt_ns);
    assert!(c.offset_ns.unsigned_abs() <= c.rtt_ns / 2 + 1, "within half the round trip");
    assert_eq!(host.lock().unwrap().followers(monotonic_ns()).len(), 1);
    // not allowed: refused, nothing changes
    let e = control(&client, &to, &fol, Control::Start).await.unwrap_err();
    assert!(matches!(&e, ServiceError::App { code, .. } if code == "transport.control"), "{e:?}");
    assert!(!host.lock().unwrap().plan().rolling);
    // allowed: the host starts a lead ahead, and the follower knows when its beats play
    *allowed.lock().unwrap() = true;
    let p = control(&client, &to, &fol, Control::Start).await.unwrap();
    let start = p.start_ns().unwrap();
    let local = fol.lock().unwrap().local_time_of(0.0).unwrap();
    assert!((local - i128::from(start)).unsigned_abs() < 2_000_000);
    // a tempo change on the host reaches the follower at the next sync
    host.lock().unwrap().set_tempo(120.0, monotonic_ns());
    assert!(sync(&client, &to, &fol, &monotonic_ns).await.unwrap());
    assert_eq!(fol.lock().unwrap().plan().unwrap().bpm, 120.0);
}
