//! A stage app in a few lines: a metronome that hosts the session's transport or follows it.
//!
//! ```sh
//! cargo run --example metronome -- host --link /tmp/transport-link --bpm 100 --start-in 2 --tempo-at 10:120
//! cargo run --example metronome -- follow --link /tmp/transport-link
//! ```
//!
//! The host writes its peer id and address to the link file, starts a lead after `--start-in`
//! seconds, and changes tempo at `--tempo-at SECONDS:BPM` (on the next bar). A follower syncs
//! every 250 ms and prints each beat as its own clock reaches it.
use std::sync::{Arc, Mutex};
use std::time::Duration;
use weirdnet_net::{DiscoveryMode, Handler, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::net::{NetDialer, Server};
use weirdnet_service::{Client, SessionOptions};
use weirdnet_songnotes::Keypair;
use weirdnet_songnotes::transport::service::{TransportService, authorizer, sync};
use weirdnet_songnotes::transport::{Ready, SYNC_MS, TransportFollower, TransportHost, monotonic_ns, protocol};

struct H;
impl Handler<String, String> for H {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let link = arg(&args, "--link").unwrap_or_else(|| "/tmp/transport-link".into());
    let seconds: f64 = arg(&args, "--seconds").and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let cfg = NodeConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".parse()?], discovery: DiscoveryMode::Disabled, ..Default::default() };
    let node = Arc::new(Node::start(&WEIRDNET, Keypair::generate_ed25519(), cfg, Arc::new(H))?);
    let end = monotonic_ns() + (seconds * 1e9) as u64;
    if args.first().map(String::as_str) == Some("host") {
        let bpm: f64 = arg(&args, "--bpm").and_then(|v| v.parse().ok()).unwrap_or(100.0);
        let host = Arc::new(Mutex::new(TransportHost::new(bpm, 4)));
        let svc = TransportService { host: host.clone(), clock: Arc::new(monotonic_ns), may_control: Arc::new(|_| true) };
        let _server = Server::builder(&node).service(&protocol(), Arc::new(svc), Arc::new(authorizer()), SessionOptions::default()).start()?;
        let addr = loop {
            if let Some(a) = node.reachable_addrs().into_iter().find(|a| a.contains("/127.0.0.1/")) {
                break a;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        std::fs::write(&link, format!("{} {addr}\n", node.peer_id()))?;
        println!("hosting the transport at {bpm} bpm; link file {link}");
        let start_in: f64 = arg(&args, "--start-in").and_then(|v| v.parse().ok()).unwrap_or(2.0);
        let tempo =
            arg(&args, "--tempo-at").and_then(|v| v.split_once(':').and_then(|(s, b)| Some((s.parse::<f64>().ok()?, b.parse::<f64>().ok()?))));
        tokio::time::sleep(Duration::from_secs_f64(start_in)).await;
        let at = host.lock().unwrap().start(monotonic_ns());
        println!("start at session time {:.3} s", at as f64 / 1e9);
        if let Some((secs, bpm)) = tempo {
            tokio::time::sleep(Duration::from_secs_f64((secs - start_in).max(0.0))).await;
            let landed = host.lock().unwrap().set_tempo(bpm, monotonic_ns());
            println!("tempo {bpm} from session time {:.3} s", landed.unwrap_or(0) as f64 / 1e9);
        }
        while monotonic_ns() < end {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        return Ok(());
    }
    // follow
    let line = std::fs::read_to_string(&link)?;
    let (peer, addr) = line.trim().split_once(' ').ok_or("a bad link file")?;
    let dialer = Arc::new(NetDialer::new(node.clone()));
    dialer.hint(peer.parse()?, vec![addr.parse()?]);
    let client = Client::new(dialer);
    let f = Mutex::new(TransportFollower::new());
    f.lock().unwrap().set_ready(Ready { app: "metronome".into(), instance: "metronome".into(), output_latency_frames: 0, sample_rate: 48_000 });
    let mut next_sync = 0;
    let mut beat: Option<i64> = None;
    while monotonic_ns() < end {
        if monotonic_ns() >= next_sync {
            next_sync = monotonic_ns() + SYNC_MS * 1_000_000;
            if let Err(e) = sync(&client, peer, &f, &monotonic_ns).await {
                eprintln!("sync: {e}");
            }
        }
        let fl = f.lock().unwrap().clone();
        if let Some(b) = fl.beat_at(monotonic_ns()).map(|b| b.floor() as i64)
            && beat != Some(b)
        {
            beat = Some(b);
            let due = fl.local_time_of(b as f64).unwrap_or(0);
            let c = fl.clock().expect("synced");
            let bpm = fl.plan().map_or(0.0, |p| p.bpm_at(fl.session_time(monotonic_ns()).unwrap_or(0) as u64));
            println!(
                "beat {b} (bar {}) at {bpm} bpm, printed {:.2} ms after it; clock offset {:.3} ms, round trip {:.3} ms",
                b / 4 + 1,
                (monotonic_ns() as i128 - due) as f64 / 1e6,
                c.offset_ns as f64 / 1e6,
                c.rtt_ns as f64 / 1e6
            );
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    Ok(())
}
