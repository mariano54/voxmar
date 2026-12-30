//! The desk played by hand: tones and blows put through it and what comes out measured.

use crossbeam_channel::unbounded;

use super::*;

/// A desk and the way to it.
fn desk() -> (Desk, Sender<Order>, Receiver<u64>) {
    let (orders, taken) = unbounded();
    let (finished, done) = unbounded();
    (Desk::new(taken, finished), orders, done)
}

fn tone(hz: f32, seconds: f32, loud: f32) -> Tape {
    let samples = (0..(seconds * SR) as usize).map(move |i| (i as f32 * std::f32::consts::TAU * hz / SR).sin() * loud);
    Tape { samples: Box::new(samples), channels: 1, rate: RATE }
}

fn start(id: u64, tape: Tape, bus: usize, level: Level) -> Order {
    Order::Start { id, tape, bus, key: false, level }
}

/// `seconds` of the desk, `[left, right]`.
fn hear(desk: &mut Desk, seconds: f32) -> [Vec<f32>; 2] {
    let both: Vec<f32> = desk.take((seconds * SR) as usize * 2).collect();
    [0, 1].map(|ear| both.iter().skip(ear).step_by(2).copied().collect())
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

/// A voice is heard as loud as asked, in both ears alike, its end said once it has played,
/// and nothing after it.
#[test]
fn a_voice_plays_through_and_says_when_it_has() {
    let (mut desk, orders, done) = desk();
    orders.send(start(7, tone(400.0, 0.5, 0.5), 0, Level { gain: 0.5, ..Level::default() })).unwrap();
    let [left, right] = hear(&mut desk, 0.4);
    assert_eq!(left, right);
    assert!((rms(&left[2000..]) - 0.5 * 0.5 / 2f32.sqrt()).abs() < 0.002, "{}", rms(&left[2000..]));
    assert!(done.try_recv().is_err(), "still playing");
    hear(&mut desk, 0.2);
    assert_eq!(done.try_recv(), Ok(7));
    assert!(hear(&mut desk, 0.1)[0].iter().all(|s| s.abs() < 1e-6));
}

/// Played faster it is higher and over sooner; a recording at another rate, or in stereo,
/// sounds as it was recorded.
#[test]
fn tapes_play_at_their_own_rate_and_speed() {
    let crossings = |s: &[f32]| s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32;
    for (tape, speed, hz) in [
        (tone(500.0, 1.0, 0.5), 1.0, 500.0),
        (tone(500.0, 1.0, 0.5), 1.5, 750.0),
        (Tape { rate: RATE / 2, ..tone(500.0, 1.0, 0.5) }, 1.0, 250.0),
        (Tape { samples: Box::new(tone(500.0, 1.0, 0.5).samples.flat_map(|s| [s, s])), channels: 2, rate: RATE }, 1.0, 500.0),
    ] {
        let (mut desk, orders, _done) = desk();
        orders.send(start(1, tape, 0, Level { speed, ..Level::default() })).unwrap();
        let [left, _] = hear(&mut desk, 0.4);
        assert!((crossings(&left) / 0.4 - hz).abs() < 6.0, "{} Hz, not {hz}", crossings(&left) / 0.4);
    }
}

/// From one side it is louder in that ear and reaches the other later; muffled, its highs go
/// and its body stays; and moving it across never clicks.
#[test]
fn a_voice_has_a_side_and_a_muffle() {
    let (mut desk, orders, _done) = desk();
    orders.send(start(1, tone(300.0, 5.0, 0.5), 0, Level { pan: 1.0, ..Level::default() })).unwrap();
    let [left, right] = hear(&mut desk, 0.3);
    assert!((rms(&right[4000..]) / rms(&left[4000..]) - 1.0 / (1.0 - FAR_EAR)).abs() < 0.1);
    // The far ear hears what the near one did 26 frames before.
    let late = |by: usize| -> f32 { (5000..9000).map(|i| left[i] * right[i - by]).sum() };
    assert!(late(26) > late(0) && late(26) > late(60));
    orders.send(Order::Set { id: 1, level: Level { pan: -1.0, ..Level::default() } }).unwrap();
    let [left, right] = hear(&mut desk, 0.3);
    let steepest = |s: &[f32]| s.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    // A tone's own steepest step is 0.5 * tau * 300 / 44100.
    assert!(steepest(&left).max(steepest(&right)) < 0.04, "a click as it crosses: {}", steepest(&left).max(steepest(&right)));

    let kept = |hz: f32| {
        let (mut desk, orders, _done) = super::tests::desk();
        orders.send(start(1, tone(hz, 5.0, 0.5), 0, Level { cutoff: 800.0, ..Level::default() })).unwrap();
        rms(&hear(&mut desk, 0.5)[0][8000..]) / (0.5 / 2f32.sqrt())
    };
    assert!(kept(150.0) > 0.9 && kept(6000.0) < 0.03, "{} {}", kept(150.0), kept(6000.0));
}

/// Told to stop, a voice fades out over the time given and is done, without a click.
#[test]
fn a_stopped_voice_fades() {
    let (mut desk, orders, done) = desk();
    orders.send(start(3, tone(200.0, 5.0, 0.5), 0, Level::default())).unwrap();
    hear(&mut desk, 0.1);
    orders.send(Order::Stop { id: 3, over: 0.06 }).unwrap();
    let [left, _] = hear(&mut desk, 0.1);
    assert!(rms(&left[..800]) > 0.2 && left[4000..].iter().all(|s| s.abs() < 1e-6));
    assert!(left.windows(2).all(|w| (w[1] - w[0]).abs() < 0.03));
    assert_eq!(done.try_recv(), Ok(3));
}

/// However much is played at once, nothing passes the ceiling, and what is under it is let
/// be to the sample.
#[test]
fn the_limiter_holds_the_ceiling_and_touches_nothing_else() {
    let (mut desk, orders, _done) = desk();
    for id in 0..24 {
        orders.send(start(id, tone(60.0 + 37.0 * id as f32, 1.0, 0.8), id as usize % BUSSES, Level::default())).unwrap();
    }
    let [left, right] = hear(&mut desk, 0.9);
    let peak = left.iter().chain(&right).fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak <= CEILING + 1e-4, "{peak}");
    assert!(rms(&left[2000..]) > 0.15, "a crowd is dense, not gone: {}", rms(&left[2000..]));

    let (mut desk, orders, _done) = super::tests::desk();
    orders.send(start(1, tone(100.0, 1.0, 0.9), 0, Level::default())).unwrap();
    let [left, _] = hear(&mut desk, 0.5);
    let made: Vec<f32> = tone(100.0, 1.0, 0.9).samples.take(left.len()).collect();
    // One block late, as the limiter looks ahead.
    assert!(left[BLOCK..].iter().zip(&made).all(|(out, tone)| (out - tone).abs() < 1e-4));
}

/// A loud blow presses the music down within a moment and lets it back after; a soft one
/// leaves it be.
#[test]
fn a_loud_bus_presses_another_down_and_lets_it_back() {
    let press = Press {
        by: std::array::from_fn(|b| b == 4),
        keyed: false,
        under: std::array::from_fn(|b| b == 0),
        to: 0.4,
        over: 0.1,
        fall: 0.03,
        rise: 0.5,
    };
    for (blow, least, most) in [(0.6, 0.36, 0.45), (0.02, 0.99, 1.01)] {
        let (mut desk, orders, _done) = desk();
        orders.send(Order::Presses(vec![press.clone()])).unwrap();
        orders.send(start(1, tone(100.0, 20.0, 0.1), 0, Level::default())).unwrap();
        hear(&mut desk, 0.2);
        // The blow is far above in pitch, so that the music can be told apart under it.
        orders.send(start(2, tone(9000.0, 0.3, blow), 4, Level::default())).unwrap();
        hear(&mut desk, 0.1);
        let [left, _] = hear(&mut desk, 0.15);
        let mut low = LowPass::default();
        low.tune(400.0);
        let music: Vec<f32> = left.iter().map(|&s| low.run(s)).collect();
        let share = rms(&music[2000..]) / (0.1 / 2f32.sqrt());
        assert!((least..=most).contains(&share), "under a blow of {blow} the music is at {share}");
        hear(&mut desk, 1.5);
        let [left, _] = hear(&mut desk, 0.2);
        assert!((rms(&left) / (0.1 / 2f32.sqrt()) - 1.0).abs() < 0.03, "it comes back");
    }
}

/// A click in a cavern rings on as long as the space says and then is still; in the open it
/// does not; a tunnel's is over sooner.
#[test]
fn a_space_echoes_as_long_as_it_says() {
    // Seconds until what follows a click has fallen 60 dB under its first tenth of a second.
    let rings = |space: Space| {
        let (mut desk, orders, _done) = desk();
        orders.send(Order::Space(space)).unwrap();
        let mut noise = crate::sfx::Noise(5);
        let click = Tape { samples: Box::new((0..400).map(move |i| noise.next() * (1.0 - i as f32 / 400.0))), channels: 1, rate: RATE };
        orders.send(start(1, click, 4, Level { gain: 0.5, send: 1.0, ..Level::default() })).unwrap();
        let [left, right] = hear(&mut desk, 5.0);
        assert!(left.iter().all(|s| s.is_finite()));
        let first = rms(&left[900..5000]);
        let level: Vec<f32> = left.chunks(1000).zip(right.chunks(1000)).map(|(l, r)| rms(l).max(rms(r))).collect();
        let last = level.iter().rposition(|&l| l > first * 1e-3).unwrap_or(0) as f32 * 1000.0 / SR;
        (first, last)
    };
    let (open, _) = rings(Space::default());
    assert!(open < 1e-6);
    let (cavern, long) = rings(Space { hall: 0.5, hall_seconds: 2.0, bright: 6000.0, ..Space::default() });
    let (tunnel, short) = rings(Space { room: 0.5, room_seconds: 0.6, bright: 6000.0, ..Space::default() });
    assert!(cavern > 5e-4 && tunnel > 5e-4, "{cavern} {tunnel}");
    assert!((1.2..=2.4).contains(&long), "{long} s");
    assert!((0.3..=0.8).contains(&short), "{short} s");
}

/// What the desk costs: `cargo test --profile iter -p voxmar_client what_the_desk_costs --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn what_the_desk_costs() {
    let (mut desk, orders, _done) = desk();
    orders.send(Order::Space(Space { hall: 0.5, hall_seconds: 2.0, room: 0.2, room_seconds: 0.5, bright: 6000.0 })).unwrap();
    for id in 0..40 {
        orders.send(start(id, tone(100.0 + 50.0 * id as f32, 20.0, 0.1), id as usize % BUSSES, Level { pan: 0.5, cutoff: 5000.0, send: 0.5, speed: 1.03, gain: 0.2 })).unwrap();
    }
    let started = std::time::Instant::now();
    let heard = hear(&mut desk, 10.0);
    println!("40 voices: {:.2} ms a second of sound ({:.4})", started.elapsed().as_secs_f32() * 100.0, rms(&heard[0]));
}
