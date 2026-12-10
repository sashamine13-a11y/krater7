//! Процедурный звук: WAV-файлы генерируются в памяти при запуске (16 бит, 22050 Гц).
//! Никаких внешних ассетов — .exe полностью автономен.

use bevy::audio::{AudioSource, PlaybackSettings};
use bevy::prelude::*;

use crate::game::events::Snd;
use crate::view::ui::ToastState;
use crate::view::Game;

const SR: u32 = 22050;

fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let mut out = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SR.to_le_bytes());
    out.extend_from_slice(&(SR * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32000.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

struct Tone {
    samples: Vec<f32>,
}

impl Tone {
    fn new(dur: f32) -> Tone {
        Tone {
            samples: vec![0.0; (dur * SR as f32) as usize],
        }
    }
    /// Затухающий синус
    fn sine(&mut self, f0: f32, f1: f32, vol: f32, decay: f32) {
        let mut phase = 0.0f32;
        let n = self.samples.len() as f32;
        for (i, s) in self.samples.iter_mut().enumerate() {
            let t = i as f32 / SR as f32;
            let f = f0 + (f1 - f0) * (t / (n / SR as f32));
            phase += std::f32::consts::TAU * f / SR as f32;
            let env = (-t * decay).exp().max(0.0);
            *s += (phase.sin() * vol * env).clamp(-1.0, 1.0);
        }
    }
    /// Шум с простым сглаживанием (low-pass)
    fn noise(&mut self, vol: f32, decay: f32, lp: f32) {
        let mut prev = 0.0f32;
        let a = (1.0 - lp).clamp(0.0, 0.99);
        let mut rng: u64 = 0x2545F4914F6CDD1D;
        for (i, s) in self.samples.iter_mut().enumerate() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let white = ((rng >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
            prev += (white - prev) * (1.0 - a);
            let t = i as f32 / SR as f32;
            let env = (-t * decay).exp().max(0.0);
            *s = (prev * vol * env).clamp(-1.0, 1.0);
        }
    }
    /// Нарастающий гул
    fn rumble(&mut self, vol: f32) {
        let mut prev = 0.0f32;
        let mut rng: u64 = 0x1111_2222_3333_4444;
        let len = self.samples.len() as f32;
        for (i, s) in self.samples.iter_mut().enumerate() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let white = ((rng >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
            prev += (white - prev) * 0.015;
            let t = i as f32 / len;
            let env = (t * 2.0).min(1.0) * 0.4;
            *s = (prev * vol * (1.0 + t * 1.5) * env).clamp(-1.0, 1.0);
        }
    }
    fn mix(&mut self, other: &[f32]) {
        for (i, s) in self.samples.iter_mut().enumerate() {
            if let Some(o) = other.get(i) {
                *s = (*s + o).clamp(-1.0, 1.0);
            }
        }
    }
}

fn make_sound(kind: Snd) -> AudioSource {
    use Snd::*;
    let mut t = match kind {
        Click => Tone::new(0.07),
        Pickup => Tone::new(0.18),
        Craft => Tone::new(0.45),
        Place => Tone::new(0.25),
        MineHit => Tone::new(0.14),
        Alarm => Tone::new(0.75),
        Beep => Tone::new(0.16),
        Thud => Tone::new(0.3),
        Damage => Tone::new(0.4),
        Read => Tone::new(0.5),
        Launch => Tone::new(3.0),
        Refill => Tone::new(0.35),
    };
    match kind {
        Click => t.sine(1200.0, 900.0, 0.25, 60.0),
        Pickup => {
            t.sine(660.0, 660.0, 0.3, 18.0);
            let mut t2 = Tone::new(0.18);
            t2.sine(990.0, 990.0, 0.3, 18.0);
            t.mix(&t2.samples);
        }
        Craft => {
            t.sine(523.0, 523.0, 0.25, 8.0);
            let mut t2 = Tone::new(0.45);
            t2.sine(659.0, 659.0, 0.25, 8.0);
            t.mix(&t2.samples);
            let mut t3 = Tone::new(0.45);
            t3.sine(784.0, 784.0, 0.3, 6.0);
            t.mix(&t3.samples);
        }
        Place => {
            t.sine(180.0, 90.0, 0.5, 14.0);
            let mut t2 = Tone::new(0.25);
            t2.noise(0.2, 20.0, 0.5);
            t.mix(&t2.samples);
        }
        MineHit => {
            t.noise(0.55, 26.0, 0.6);
            t.sine(320.0, 180.0, 0.3, 30.0);
        }
        Alarm => {
            t.sine(420.0, 920.0, 0.4, 4.0);
            let mut t2 = Tone::new(0.75);
            t2.sine(920.0, 420.0, 0.4, 4.0);
            t.mix(&t2.samples);
        }
        Beep => t.sine(880.0, 880.0, 0.3, 22.0),
        Thud => {
            t.sine(90.0, 45.0, 0.7, 10.0);
            let mut t2 = Tone::new(0.3);
            t2.noise(0.5, 16.0, 0.3);
            t.mix(&t2.samples);
        }
        Damage => {
            t.sine(120.0, 60.0, 0.6, 9.0);
            let mut t2 = Tone::new(0.4);
            t2.noise(0.35, 14.0, 0.4);
            t.mix(&t2.samples);
        }
        Read => {
            t.sine(740.0, 740.0, 0.2, 7.0);
            let mut t2 = Tone::new(0.5);
            t2.sine(1108.0, 1108.0, 0.2, 6.0);
            t.mix(&t2.samples);
        }
        Launch => t.rumble(0.9),
        Refill => t.noise(0.25, 8.0, 0.25),
    }
    AudioSource {
        bytes: wav_bytes(&t.samples).into(),
    }
}

/// Библиотека готовых звуков.
#[derive(Resource)]
pub struct SfxLib {
    pub map: std::collections::HashMap<Snd, Handle<AudioSource>>,
}

pub fn build_sfxlib(mut commands: Commands, mut audio: ResMut<Assets<AudioSource>>) {
    let mut map = std::collections::HashMap::new();
    for k in [
        Snd::Click,
        Snd::Pickup,
        Snd::Craft,
        Snd::Place,
        Snd::MineHit,
        Snd::Alarm,
        Snd::Beep,
        Snd::Thud,
        Snd::Damage,
        Snd::Read,
        Snd::Launch,
        Snd::Refill,
    ] {
        let handle = audio.add(make_sound(k));
        map.insert(k, handle);
    }
    commands.insert_resource(SfxLib { map });
}

/// Воспроизведение событий сессии: звуки + очередь тостов/предупреждений.
pub fn play_events(
    mut game: ResMut<Game>,
    sfx: Res<SfxLib>,
    mut commands: Commands,
    mut toasts: ResMut<ToastState>,
    mut fx: ResMut<crate::view::props::EffectSpawnQueue>,
) {
    for ev in game.0.take_events() {
        use crate::game::events::SEvent;
        match ev {
            SEvent::Sound(snd) => {
                if let Some(h) = sfx.map.get(&snd) {
                    commands.spawn((AudioPlayer::new(h.clone()), PlaybackSettings::ONCE));
                }
            }
            SEvent::Toast(t) => {
                toasts.toasts.push((t, 4.5));
                if toasts.toasts.len() > 6 {
                    toasts.toasts.remove(0);
                }
            }
            SEvent::Warning(w) => {
                toasts.warning = Some((w, 6.0));
            }
            SEvent::LoreOpen(_) => {}
            SEvent::Impact { x, z, power } => {
                fx.queue.push((x, z, power));
            }
            SEvent::Shake(v) => {
                game.0.shake = (game.0.shake + v).min(1.5);
            }
            SEvent::Death | SEvent::LaunchGo | SEvent::WinShow => {}
        }
    }
}
