//! Процедурный звук: WAV-файлы генерируются в памяти при запуске (16 бит, 22050 Гц).
//! Никаких внешних ассетов — .exe полностью автономен.

use bevy::audio::{AudioSink, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::game::events::Snd;
use crate::game::rng::V2;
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
        Radio => Tone::new(0.16),
        Foot => Tone::new(0.12),
        Boom => Tone::new(2.2),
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
        Radio => {
            t.noise(0.30, 10.0, 0.30);
            t.sine(1500.0, 900.0, 0.14, 9.0);
        }
        Foot => {
            t.noise(0.20, 34.0, 0.55);
            t.sine(85.0, 50.0, 0.38, 26.0);
        }
        Boom => {
            t.rumble(0.75);
            t.sine(60.0, 28.0, 0.5, 2.2);
            let mut t2 = Tone::new(2.2);
            t2.noise(0.22, 1.4, 0.15);
            t.mix(&t2.samples);
        }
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
        Snd::Radio,
        Snd::Foot,
        Snd::Boom,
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

// ---------- Постоянные слои звука ----------

/// Дыхание в шлеме: шум с огибающей вдох/выдох (3.8 с цикл).
fn breath_samples() -> Vec<f32> {
    let dur = 3.8;
    let n = (dur * SR as f32) as usize;
    let mut out = vec![0.0; n];
    let mut rng: u64 = 0x0B7E_11C0_FFEE_1234;
    let mut prev = 0.0;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let white = ((rng >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
        prev += (white - prev) * 0.045;
        let amp = if t < 1.25 {
            (t / 1.25 * std::f32::consts::PI).sin() * 0.30 // вдох
        } else if (1.25..1.75).contains(&t) {
            0.0
        } else if t < 3.55 {
            ((t - 1.75) / 1.8 * std::f32::consts::PI).sin() * 0.44 // выдох
        } else {
            0.0
        };
        out[i] = (prev * amp).clamp(-1.0, 1.0);
    }
    out
}

/// Гул базы: 55/110 Гц (целые периоды за 5 с) + тихий шум.
fn hum_samples() -> Vec<f32> {
    let dur = 5.0;
    let n = (dur * SR as f32) as usize;
    let mut out = vec![0.0; n];
    let mut rng: u64 = 0x3333_C0DE_2222_1111;
    let mut prev = 0.0;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let white = ((rng >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
        prev += (white - prev) * 0.02;
        let edge = ((t / dur * std::f32::consts::PI).sin()).max(0.0).min(1.0);
        let s = (t * 55.0 * std::f32::consts::TAU).sin() * 0.10
            + (t * 110.0 * std::f32::consts::TAU).sin() * 0.045
            + prev * 0.05 * edge;
        out[i] = s.clamp(-1.0, 1.0);
    }
    out
}

/// Вой ветра в пылевую бурю (6 с цикл, сглаженный шум с покачиванием).
fn wind_samples() -> Vec<f32> {
    let dur = 6.0;
    let n = (dur * SR as f32) as usize;
    let mut out = vec![0.0; n];
    let mut rng: u64 = 0x57A2_7777_0000_9999;
    let mut prev = 0.0;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let white = ((rng >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
        prev += (white - prev) * 0.985f32.recip().min(0.99) * 0.985;
        prev += (white - prev) * 0.015;
        let wobble = 0.7 + 0.3 * (t * 2.0 * std::f32::consts::TAU / dur).sin()
            * (t * 5.0 * std::f32::consts::TAU / dur).sin().abs();
        let edge = ((t / dur * std::f32::consts::PI).sin()).max(0.15);
        out[i] = (prev * 0.5 * wobble * edge).clamp(-1.0, 1.0);
    }
    out
}

#[derive(Component)]
pub struct BreathSink;
#[derive(Component)]
pub struct HumSink;
#[derive(Component)]
pub struct StormSink;

/// Текущая громкость ветра (плавный вход/выход бури).
#[derive(Resource, Default)]
pub struct StormVol(pub f32);

/// Спавн трёх зацикленных слоёв: дыхание, гул базы, ветер бури.
pub fn sfx_loops_setup(mut commands: Commands, mut audio: ResMut<Assets<AudioSource>>) {
    let breath = audio.add(AudioSource { bytes: wav_bytes(&breath_samples()).into() });
    let hum = audio.add(AudioSource { bytes: wav_bytes(&hum_samples()).into() });
    let wind = audio.add(AudioSource { bytes: wav_bytes(&wind_samples()).into() });
    commands.spawn((
        BreathSink,
        AudioPlayer::new(breath),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    commands.spawn((
        HumSink,
        AudioPlayer::new(hum),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    commands.spawn((
        StormSink,
        AudioPlayer::new(wind),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    let geyser = audio.add(AudioSource { bytes: wav_bytes(&geyser_samples()).into() });
    commands.spawn((
        GeyserSink,
        AudioPlayer::new(geyser),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    let pad = audio.add(AudioSource { bytes: wav_bytes(&pad_samples()).into() });
    commands.spawn((
        MusicSink,
        AudioPlayer::new(pad),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
}

/// Шипение гейзерного поля: сглаженный шум с медленной волной (7 с).
fn geyser_samples() -> Vec<f32> {
    let dur = 7.0;
    let n = (dur * SR as f32) as usize;
    let mut out = vec![0.0; n];
    let mut rng: u64 = 0x6E7_5E7_0FF_1111;
    let mut prev = 0.0;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let white = ((rng >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
        prev += (white - prev) * 0.06;
        let wave = 0.55 + 0.45 * (t * 0.9).sin() * (t * 2.3 + 1.0).cos();
        out[i] = (prev * 0.5 * wave).clamp(-1.0, 1.0);
    }
    out
}

/// Ambient-пад меню: медленные квинты 110/165/220 Гц с биениями (10 с).
fn pad_samples() -> Vec<f32> {
    let dur = 10.0;
    let n = (dur * SR as f32) as usize;
    let mut out = vec![0.0; n];
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let fade = ((t / dur * std::f32::consts::PI).sin()).max(0.0);
        let s = (t * 110.0 * std::f32::consts::TAU).sin() * 0.16
            + (t * 165.4 * std::f32::consts::TAU).sin() * 0.10
            + (t * 220.9 * std::f32::consts::TAU).sin() * 0.08
            + (t * 331.2 * std::f32::consts::TAU).sin() * 0.05;
        out[i] = (s * fade).clamp(-1.0, 1.0);
    }
    out
}

#[derive(Component)]
pub struct GeyserSink;
#[derive(Component)]
pub struct MusicSink;

/// Громкости слоёв каждый кадр: дыхание (бег/бегство/O2), гул (дистанция
/// до капсулы), ветер (буря).
#[allow(clippy::type_complexity)]
pub fn ambient_audio(
    game: Res<Game>,
    mut storm_vol: ResMut<StormVol>,
    mut q_breath: Query<&mut AudioSink, With<BreathSink>>,
    mut q_hum: Query<&mut AudioSink, (With<HumSink>, Without<BreathSink>)>,
    mut q_wind: Query<&mut AudioSink, (With<StormSink>, Without<BreathSink>, Without<HumSink>)>,
    mut q_geyser: Query<
        &'static mut AudioSink,
        (With<GeyserSink>, Without<BreathSink>, Without<HumSink>, Without<StormSink>),
    >,
    mut q_music: Query<
        &'static mut AudioSink,
        (
            With<MusicSink>,
            Without<BreathSink>,
            Without<HumSink>,
            Without<StormSink>,
            Without<GeyserSink>,
        ),
    >,
) {
    let g = &game.0;
    let moving = g.input.move_v.len() > 0.7;
    let run = moving && g.input.run;
    if let Ok(mut s) = q_breath.single_mut() {
        let o2 = g.player.stats.o2;
        let v = 0.10
            + if run {
                0.24
            } else if moving {
                0.09
            } else {
                0.0
            }
            + (1.0 - o2 / 100.0) * 0.32;
        s.set_volume(Volume::Linear(v));
    }
    if let Ok(mut s) = q_hum.single_mut() {
        let d = V2 { x: g.player.pos.x, z: g.player.pos.z }.dist(&g.capsule_pos);
        s.set_volume(Volume::Linear(((1.0 - d / 55.0).max(0.0)) * 0.30));
    }
    let target = if g.hazards.storm_active() { 0.42 } else { 0.0 };
    storm_vol.0 += (target - storm_vol.0) * 0.02;
    if let Ok(mut s) = q_wind.single_mut() {
        s.set_volume(Volume::Linear(storm_vol.0));
    }
    // Шипение гейзеров: громкость по дистанции до центра поля
    if let Ok(mut s) = q_geyser.single_mut() {
        let d = V2 { x: g.player.pos.x, z: g.player.pos.z }.dist(&V2 { x: 700.0, z: 150.0 });
        s.set_volume(Volume::Linear(((1.0 - d / 260.0).max(0.0)) * 0.26));
    }
    // Музыка: меню и финал — слышно, в игре — почти тишина
    if let Ok(mut s) = q_music.single_mut() {
        let v = match g.screen {
            crate::game::Screen::Menu | crate::game::Screen::Win { .. } => 0.34,
            crate::game::Screen::Intro { .. } => 0.18,
            _ => 0.0,
        };
        let cur = s.volume().to_linear();
        let nv = cur + (v - cur) * 0.02;
        s.set_volume(Volume::Linear(nv));
    }
}
