//! The live protocol over real loopback nodes: join, approval, the state, and a host that leaves.
use std::sync::{Arc, Mutex};
use std::time::Duration;
use weirdnet_net::{DiscoveryMode, Handler, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::net::{NetDialer, Server};
use weirdnet_service::{Client, SessionOptions};
use weirdnet_songnotes::live::service::{LiveService, authorizer, call, now_ms};
use weirdnet_songnotes::live::{Live, LiveEvent, protocol};
use weirdnet_songnotes::{Keypair, UserId};

struct H;
impl Handler<String, String> for H {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

struct N {
    live: Arc<Mutex<Live>>,
    client: Client,
    dialer: Arc<NetDialer<String, String>>,
    node: Arc<Node<String, String>>,
    _server: Server,
}

fn node() -> N {
    let key = Keypair::generate_ed25519();
    let cfg = NodeConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".parse().unwrap()], discovery: DiscoveryMode::Disabled, ..Default::default() };
    let node = Arc::new(Node::start(&WEIRDNET, key.clone(), cfg, Arc::new(H)).unwrap());
    let live = Arc::new(Mutex::new(Live::new(key, "drummachine")));
    let server = Server::builder(&node)
        .service(&protocol(), Arc::new(LiveService(live.clone())), Arc::new(authorizer()), SessionOptions::default())
        .start()
        .unwrap();
    let dialer = Arc::new(NetDialer::new(node.clone()));
    N { live, client: Client::new(dialer.clone()), dialer, node, _server: server }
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

async fn step(n: &N) -> Option<LiveEvent> {
    let next = n.live.lock().unwrap().next_call();
    let (to, req) = next?;
    let r = call(&n.client, &to, &req).await;
    n.live.lock().unwrap().on_answer(r, now_ms())
}

#[tokio::test(flavor = "multi_thread")]
async fn join_follow_and_take_over_on_loopback() {
    let (h, a) = (node(), node());
    let (ha, aa) = (addrs(&h), addrs(&a));
    let hid = h.live.lock().unwrap().me().clone();
    let aid: UserId = a.live.lock().unwrap().me().clone();
    h.live.lock().unwrap().set_addrs(ha.clone());
    a.live.lock().unwrap().set_addrs(aa.clone());
    h.live.lock().unwrap().host("jam", b"v1".to_vec(), now_ms()).unwrap();
    let link = h.live.lock().unwrap().share_link(now_ms()).unwrap();
    let link: weirdnet_songnotes::JoinLink = link.to_string().parse().unwrap();
    a.dialer.hint(hid.as_str().parse().unwrap(), link.addrs.iter().map(|s| s.parse().unwrap()).collect());
    a.live.lock().unwrap().join(link, now_ms()).unwrap();
    assert_eq!(step(&a).await, Some(LiveEvent::Waiting));
    h.live.lock().unwrap().session_mut().unwrap().approve(&aid, now_ms()).unwrap();
    assert_eq!(step(&a).await, Some(LiveEvent::Updated(1)));
    h.live.lock().unwrap().publish(b"v2".to_vec());
    assert_eq!(step(&a).await, Some(LiveEvent::Updated(2)));
    // the host leaves on purpose and hands the session to Ana over the wire
    h.live.lock().unwrap().tick(now_ms());
    step(&a).await;
    let (to, req) = h.live.lock().unwrap().leave(now_ms()).unwrap();
    assert_eq!(to, aid);
    h.dialer.hint(aid.as_str().parse().unwrap(), aa.iter().map(|s| s.parse().unwrap()).collect());
    call(&h.client, &to, &req).await.unwrap();
    let l = a.live.lock().unwrap();
    assert!(l.is_host());
    assert_eq!(l.state().map(|(s, r)| (s.to_vec(), r)), Some((b"v2".to_vec(), 2)));
}
