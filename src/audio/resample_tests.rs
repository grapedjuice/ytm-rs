use std::num::NonZero;

use super::*;

fn tone(i: usize, rate: u32) -> f32 {
    (i as f32 * 1000.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5
}

fn stereo_tone(rate: u32, frames: usize) -> rodio::buffer::SamplesBuffer {
    let samples = (0..frames).flat_map(|i| [tone(i, rate); 2]).collect::<Vec<_>>();
    rodio::buffer::SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(rate).unwrap(), samples)
}

fn output(rate: u32) -> (Arc<AudioStatus>, Mixer, MixerSource) {
    let rate = NonZero::new(rate).unwrap();
    let (mixer, source) = rodio::mixer::mixer(NonZero::new(2).unwrap(), rate);
    let status = Arc::new(AudioStatus::default());
    status.mixer_rate.set(rate).unwrap();
    (status, mixer, source)
}

#[test]
fn a_song_stays_in_step_across_blocks_at_the_mixers_rate() {
    for (from, to) in [(44_100, 48_000), (48_000, 44_100), (48_000, 48_000)] {
        let song = stereo_tone(from, from as usize / 2);
        let (status, mixer, source) = output(to);
        let tempo = status.tempo(song, Arc::default(), Duration::ZERO, Arc::default());
        let (player, queue) = Player::new();
        player.append(Meter::new(tempo, status, 0, Arc::default()));
        mixer.add(queue);
        player.play();

        let frames = to as usize / 4;
        let left: Vec<_> = source.step_by(2).take(frames).collect();
        assert_eq!(left.len(), frames);
        for (i, sample) in left.iter().enumerate().skip(32) {
            let expected = tone(i, to);
            assert!((sample - expected).abs() < 0.005, "{from} to {to}, frame {i}: {sample} for {expected}");
        }
    }
}

#[test]
fn a_preview_stays_in_step_after_its_fade_in() {
    let (status, mixer, source) = output(48_000);
    let song = status.tempo(stereo_tone(44_100, 44_100), Arc::default(), Duration::ZERO, Arc::default());
    let (player, queue) = Player::new();
    player.append(PreviewSource::new(song, Arc::default(), Arc::new(AtomicU32::new(1f32.to_bits())), false));
    mixer.add(queue);
    player.play();

    let left: Vec<_> = source.step_by(2).take(24_000).collect();
    assert_eq!(left.len(), 24_000);
    // The first 250 ms fade in.
    for (i, sample) in left.iter().enumerate().skip(12_000) {
        assert!((sample - tone(i, 48_000)).abs() < 0.005, "frame {i}: {sample}");
    }
}

#[test]
fn a_song_at_another_rate_follows_without_a_gap() {
    let (status, mixer, source) = output(48_000);
    let first = status.tempo(stereo_tone(44_100, 11_025), Arc::default(), Duration::ZERO, Arc::default());
    let second = status.tempo(stereo_tone(48_000, 12_000), Arc::default(), Duration::ZERO, Arc::default());
    assert_eq!((first.song_rate().get(), second.song_rate().get()), (44_100, 48_000));

    let (tx, rx) = unbounded();
    let gate = GaplessGate { generation: 2, cancelled: Arc::default(), prev_failed: Arc::default(), started: Arc::default(), tx };
    let (player, queue) = Player::new();
    player.append(Meter::new(first, status.clone(), 0, Arc::default()));
    player.append(Meter::new(second, status, 0, Arc::default()).with_gate(gate));
    mixer.add(queue);
    player.play();

    // A quarter second at 48 kHz, within a frame for rounding.
    let mut left = source.step_by(2);
    let split = left.by_ref().take(12_002).position(|_| matches!(rx.try_recv(), Ok(AudioCmd::GaplessStarted(2)))).unwrap();
    assert!((12_000..=12_001).contains(&split), "{split}");
    for i in 1..12_000 {
        assert_eq!(left.next(), Some(tone(i, 48_000)), "frame {i}");
    }
}

#[test]
fn a_loud_song_stays_smooth_with_and_without_normalization() {
    let shared = Shared::new(1, 0, Some(7.32), false, false);
    for level in [Normalize::Normal, Normalize::Off] {
        for volume in [0.5, 1.0] {
            let (status, mixer, source) = output(48_000);
            let (tx, _rx) = unbounded();
            let audio = AudioHandle { tx, status: status.clone() };
            audio.set_normalize(level);
            let gain = norm_gain(&status, Some(&shared));
            let song = status.tempo(stereo_tone(44_100, 22_050), Arc::default(), Duration::ZERO, Arc::default());
            let (player, queue) = Player::new();
            player.set_volume(slider_gain(&status, volume));
            player.append(Meter::new(song, status.clone(), 0, Arc::default()).with_norm(Arc::new(AtomicU32::new(gain.to_bits()))));
            mixer.add(queue);
            player.play();

            let bridge = Bridge::new(source, Arc::default(), &status, NonZero::new(48_000).unwrap(), true);
            let delay = 48 * limiter::LOOKAHEAD_MS as usize;
            let mut left = bridge.step_by(2).skip(delay + 32);
            for i in 32..12_000 {
                let sample = left.next().unwrap();
                let expected = tone(i, 48_000) * gain * volume;
                assert!((sample - expected).abs() < 0.005 * gain * volume, "{level:?} at {volume}, frame {i}: {sample} for {expected}");
            }
        }
    }
}

/// `hz` on the left and silence on the right, a second of it, out of a mixer at 48 kHz.
fn left_tone(hz: f32) -> MixerSource {
    let (_, mixer, source) = output(48_000);
    let samples = (0..48_000).flat_map(|i| [(i as f64 / 48_000.0 * f64::from(hz) * std::f64::consts::TAU).sin() as f32 * 0.5, 0.0]).collect::<Vec<_>>();
    mixer.add(rodio::buffer::SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(48_000).unwrap(), samples));
    source
}

#[test]
fn a_device_at_another_rate_than_the_mixers_gets_a_clean_tone() {
    for rate in [44_100, 48_000, 96_000] {
        for hz in [1_000.0, 10_000.0] {
            let device = NonZero::new(rate).unwrap();
            let out = Bridge::new(left_tone(hz), Arc::default(), &AudioStatus::default(), device, true);
            assert_eq!(rodio::Source::sample_rate(&out), device);
            let delay = (rate * limiter::LOOKAHEAD_MS / 1000) as usize;
            for (i, s) in out.step_by(2).skip(delay).take(rate as usize / 2).enumerate().skip(64) {
                let expected = (i as f64 / rate as f64 * f64::from(hz) * std::f64::consts::TAU).sin() as f32 * 0.5;
                assert!((s - expected).abs() < 0.005, "{hz} Hz at {rate}, frame {i}: {s} for {expected}");
            }
        }
    }
}

#[test]
fn whats_too_high_for_a_slow_device_doesnt_fold_back() {
    // A Bluetooth headset with its microphone on, say.
    let out = Bridge::new(left_tone(10_000.0), Arc::default(), &AudioStatus::default(), NonZero::new(16_000).unwrap(), true);
    let peak = out.step_by(2).skip(400).take(8_000).fold(0f32, |m, s| m.max(s.abs()));
    assert!(peak < 0.005, "{peak}");
}

#[test]
fn the_mixer_comes_back_from_a_device_with_its_sides_in_place() {
    let slot = Arc::default();
    let status = AudioStatus::default();
    let mut source = left_tone(1_000.0);
    for rate in [44_100, 96_000, 48_000] {
        let mut out = Bridge::new(source, Arc::clone(&slot), &status, NonZero::new(rate).unwrap(), true);
        // Let go of in the middle of a frame.
        let heard: Vec<f32> = out.by_ref().take(9_001).collect();
        assert!(heard.iter().step_by(2).any(|s| s.abs() > 0.4), "{rate}");
        assert!(heard.iter().skip(1).step_by(2).all(|s| *s == 0.0), "{rate}");
        drop(out);
        source = slot.lock().unwrap().take().unwrap();
    }
}
