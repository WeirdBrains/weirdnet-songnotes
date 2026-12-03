//! The transport state machines with no I/O: the plan's arithmetic, starts and tempo changes on
//! bar boundaries, the follower's clock and plan, and control requests.
use weirdnet_songnotes::transport::{Control, Ready, Segment, TransportFollower, TransportHost, TransportReq, TransportResp};

const S: u64 = 1_000_000_000;

#[test]
fn a_start_is_a_lead_ahead_and_beats_follow_the_tempo() {
    let mut h = TransportHost::new(120.0, 4);
    assert_eq!(h.plan().beat_at(10 * S), None);
    let at = h.start(10 * S);
    assert_eq!(at, 11 * S);
    let p = h.plan();
    assert!(p.rolling);
    assert_eq!(p.beat_at(at - 1), None, "not before the start");
    assert_eq!(p.beat_at(at), Some(0.0));
    assert_eq!(p.beat_at(at + S), Some(2.0), "120 bpm is two beats a second");
    assert_eq!(p.time_of(4.0), Some(i128::from(at + 2 * S)));
    assert_eq!(p.time_of(-1.0), Some(i128::from(at) - i128::from(S / 2)), "a count-in beat");
    let rev = p.rev;
    assert_eq!(h.start(12 * S), at, "starting again changes nothing");
    assert_eq!(h.plan().rev, rev);
}

#[test]
fn a_tempo_change_lands_on_the_next_bar_a_lead_ahead() {
    let mut h = TransportHost::new(120.0, 4);
    let at = h.start(0);
    // 0.3 s in plus a 1 s lead is beat 2.6: the next bar is beat 4, 2 s after the start
    let landed = h.set_tempo(60.0, at + 3 * S / 10).unwrap();
    assert_eq!(landed, at + 2 * S);
    let p = h.plan().clone();
    assert_eq!(p.segments, vec![Segment { at_ns: at, beat: 0.0, bpm: 120.0 }, Segment { at_ns: at + 2 * S, beat: 4.0, bpm: 60.0 }]);
    assert_eq!(p.beat_at(at + S), Some(2.0), "the old tempo until the bar");
    assert_eq!(p.beat_at(at + 3 * S), Some(5.0), "then one beat a second");
    assert_eq!(p.time_of(8.0), Some(i128::from(at + 6 * S)));
    assert_eq!(p.bpm_at(at + S), 120.0);
    assert_eq!(p.bpm_at(at + 3 * S), 60.0);
    // a later change keeps only the segment in force and the new one
    let l2 = h.set_tempo(90.0, at + 7 * S).unwrap();
    let p = h.plan();
    assert_eq!(p.segments.len(), 2);
    assert_eq!(p.segments[0].bpm, 60.0);
    assert_eq!(p.beat_at(l2), Some(p.segments[1].beat));
    assert_eq!(p.segments[1].beat % 4.0, 0.0);
}

#[test]
fn tempo_before_the_start_and_stop_and_locate() {
    let mut h = TransportHost::new(120.0, 4);
    assert_eq!(h.set_tempo(100.0, 0), None);
    let at = h.start(0);
    assert_eq!(h.set_tempo(90.0, 0), None, "not started yet: the start takes it");
    assert_eq!(h.plan().segments, vec![Segment { at_ns: at, beat: 0.0, bpm: 90.0 }]);
    assert!(h.set_tempo(-1.0, 0).is_none() && h.plan().bpm == 90.0);
    h.stop(at + 2 * S);
    assert!(!h.plan().rolling);
    assert_eq!(h.plan().stopped_beat, 3.0);
    let again = h.start(at + 5 * S);
    assert_eq!(h.plan().beat_at(again), Some(3.0), "it starts where it stopped");
    h.locate(16.0, again + S);
    assert_eq!(h.plan().beat_at(again + 2 * S), Some(16.0), "a locate while rolling is a lead ahead");
}

#[test]
fn a_follower_learns_the_offset_from_the_shortest_round_trip_and_the_plan() {
    // the host's clock is 5 s ahead of the follower's
    let off = 5 * S;
    let mut h = TransportHost::new(100.0, 4);
    let mut f = TransportFollower::new();
    f.set_ready(Ready { app: "metronome".into(), instance: "m1".into(), output_latency_frames: 256, sample_rate: 48_000 });
    assert_eq!(f.beat_at(0), None);
    // exchanges at local times t, with (out, back) delays in ms; the 1 ms one is the best and symmetric
    let mut local = S;
    for (out, back) in [(30, 2), (1, 1), (5, 40), (12, 3)] {
        let req = f.sync_request(local);
        let host_now = local + off + out * 1_000_000;
        let resp = h.handle("peer", req, host_now, false).unwrap();
        local += (out + back) * 1_000_000;
        f.on_answer(resp, local);
        local += 100_000_000;
    }
    assert_eq!(f.offset_ns(), Some(off as i64));
    assert_eq!(f.clock().unwrap().rtt_ns, 2_000_000);
    assert_eq!(h.followers(local + off).len(), 1);
    assert_eq!(h.followers(local + off)[0].ready.app, "metronome");
    // a start reaches the follower on the next sync; beats map to its own clock
    let at = h.start(local + off);
    let resp = h.handle("peer", f.sync_request(local), local + off, false).unwrap();
    assert!(f.on_answer(resp, local));
    assert_eq!(f.local_time_of(0.0), Some(i128::from(at - off)));
    assert_eq!(f.beat_at(at - off + 6 * S / 10), Some(1.0), "100 bpm: a beat every 0.6 s");
    // nothing new: no plan in the answer
    match h.handle("peer", f.sync_request(local), local + off, false).unwrap() {
        TransportResp::Sync { plan, .. } => assert!(plan.is_none()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn control_needs_the_right() {
    let mut h = TransportHost::new(100.0, 4);
    assert_eq!(h.handle("p", TransportReq::Control(Control::Start), 0, false), Err("transport.control".into()));
    assert!(!h.plan().rolling);
    match h.handle("p", TransportReq::Control(Control::Tempo { bpm: 140.0 }), 0, true).unwrap() {
        TransportResp::Done(p) => assert_eq!(p.bpm, 140.0),
        other => panic!("{other:?}"),
    }
    assert!(matches!(h.handle("p", TransportReq::Control(Control::Start), 0, true), Ok(TransportResp::Done(p)) if p.rolling));
}
