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
    player.append(PreviewSource::new(song, Arc::default(), Arc::new(AtomicU32::new(1f32.to_bits())), false, None));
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
fn a_clip_is_silent_for_its_gap_only() {
    let (status, mixer, source) = output(48_000);
    let song = status.tempo(stereo_tone(48_000, 96_000), Arc::default(), Duration::ZERO, Arc::default());
    let clip = crate::hook::Clip { from: 10_000, to: 11_500, gap: Some((10_500, 11_000)) };
    let (player, queue) = Player::new();
    player.append(PreviewSource::new(song, Arc::default(), Arc::new(AtomicU32::new(1f32.to_bits())), false, Some(clip)));
    mixer.add(queue);
    player.play();

    let left: Vec<_> = source.step_by(2).take(96_000).collect();
    let loud = |from: usize, to: usize| left[from..to].iter().fold(0f32, |m, s| m.max(s.abs()));
    assert!(loud(12_000, 17_000) > 0.1);
    assert!(loud(24_010, 47_990) < 0.001, "{}", loud(24_010, 47_990));
    assert!(loud(55_000, 59_000) > 0.1);
    // Over at its end.
    assert!(loud(72_100, 96_000) < 0.001);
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

            let bridge = Bridge::new(source, Arc::default(), &status, true);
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
