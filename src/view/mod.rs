//! Визуальный слой Bevy: связывает ядро Session с 3D-миром и UI.

pub mod ai;
pub mod map;
pub mod player;
pub mod poi;
pub mod props;
pub mod visor;
pub mod sfx;
pub mod settings;
pub mod sky;
pub mod terrain;
pub mod ui;


use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{Backends, RenderCreation, WgpuSettings};
use bevy::window::{ExitCondition, WindowPlugin};
use bevy::pbr::DistanceFog;

use crate::game::Session;

/// Лог-файл рядом с .exe: всегда доступная диагностика (консоль на Windows
/// у пользователей часто не видна).
fn log_file_path() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("krater7.log")))
        .unwrap_or_else(|| std::path::PathBuf::from("krater7.log"))
}

/// Строка в консоль и в krater7.log (синхронно, с flush).
pub fn log_line(s: &str) {
    use std::io::Write;
    eprintln!("{}", s);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file_path())
    {
        let _ = writeln!(f, "{}", s);
        let _ = f.flush();
    }
}

/// Паники пишем и в файл, и в консоль — чтобы игра никогда не умирала молча.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log_line(&format!("ПАНИКА: {}", info));
        default_hook(info);
    }));
}

/// Проверка бэкенда: реально создаём адаптер и устройство через wgpu.
/// Возвращает имя адаптера или причину отказа.
fn probe_backend(backends: Backends) -> Result<String, String> {
    let inst = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends,
        ..Default::default()
    });
    let adapter = bevy::tasks::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
    }))
    .ok_or_else(|| "адаптер не найден".to_string())?;
    let info = adapter.get_info();
    let desc = format!("{:?} {} ({})", info.backend, info.name, info.driver);
    let dev = bevy::tasks::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("krater7-probe"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::default(),
        },
        None,
    ));
    match dev {
        Ok(_) => Ok(desc),
        Err(e) => Err(format!("устройство не создалось: {e}")),
    }
}

/// Выбор графического бэкенда с реальной проверкой работоспособности.
/// Порядок на Windows: Vulkan → DX12 (с dxcompiler.dll рядом) → GL.
/// Переменная окружения KRATER_BACKEND задаёт выбор вручную:
/// «vulkan», «dx12», «gl», «auto» (все подряд, как задано).
fn wgpu_backends() -> Backends {
    let forced = std::env::var("KRATER_BACKEND")
        .unwrap_or_default()
        .to_ascii_lowercase();
    match forced.as_str() {
        "vulkan" => Backends::VULKAN,
        "dx12" => Backends::DX12,
        "gl" => Backends::GL,
        "auto" | "all" => Backends::all(),
        _ => {
            log_line("[КРАТЕР-7] запуск: подбор графического бэкенда...");
            for b in [Backends::VULKAN, Backends::DX12, Backends::GL] {
                match probe_backend(b) {
                    Ok(desc) => {
                        log_line(&format!(
                            "[КРАТЕР-7] бэкенд {:?}: OK — {}",
                            b, desc
                        ));
                        return b;
                    }
                    Err(e) => {
                        log_line(&format!("[КРАТЕР-7] бэкенд {:?}: нет ({})", b, e));
                    }
                }
            }
            log_line("[КРАТЕР-7] прямой выбор не удался — отдаём выбор wgpu (все бэкенды)");
            Backends::all()
        }
    }
}

/// Встроенные шрифты с кириллицей (DejaVu, свободная лицензия).
pub const FONT: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans.ttf");
pub const FONT_BOLD: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans-Bold.ttf");

/// Обёртка сессии как ресурс Bevy.
#[derive(Resource)]
pub struct Game(pub Session);

impl Game {
    pub fn eye_pos_vec3(&self) -> Vec3 {
        let e = self.0.eye_pos();
        Vec3::new(e.x, e.y, e.z)
    }
}

#[derive(Resource)]
pub struct FontHandles {
    pub regular: Handle<Font>,
    pub bold: Handle<Font>,
}

fn setup_fonts(mut commands: Commands, mut assets: ResMut<Assets<Font>>) {
    commands.insert_resource(FontHandles {
        regular: assets.add(Font {
            data: std::sync::Arc::new(FONT.to_vec()),
        }),
        bold: assets.add(Font {
            data: std::sync::Arc::new(FONT_BOLD.to_vec()),
        }),
    });
}

fn spawn_camera(mut commands: Commands) {
    use bevy::core_pipeline::bloom::Bloom;
    use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
    commands.spawn((
        player::MainCamera,
        Camera3d::default(),
        // Кино-обработка: filmic-тонмаппинг + свечения (солнце, лимб планеты,
        // маячки, раскалённое сопло) + дебандинг градиентов неба.
        Tonemapping::TonyMcMapface,
        DebandDither::Enabled,
        Bloom {
            intensity: 0.32,
            low_frequency_boost: 0.7,
            prefilter: bevy::core_pipeline::bloom::BloomPrefilter {
                threshold: 0.9,
                threshold_softness: 0.28,
            },
            ..default()
        },
        Projection::from(PerspectiveProjection {
            fov: player::BASE_FOV,
            near: 0.3,
            far: 60000.0,
            ..default()
        }),
        DistanceFog {
            // Аэрозольная дымка и буря — параметры ведёт sky_update.
            color: Color::srgb(0.72, 0.70, 0.66),
            falloff: bevy::pbr::FogFalloff::Exponential { density: 0.00022 },
            ..Default::default()
        },
        Transform::from_xyz(100.0, 20.0, 100.0),
    ));
}

pub struct GameViewPlugin;

impl Plugin for GameViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.002, 0.002, 0.005)))
            .insert_resource(Game(Session::new(1)))
            .insert_resource(settings::Settings::load())
            .init_resource::<ui::ToastState>()
            .init_resource::<player::Freecam>()
            .init_resource::<ui::PhotoMode>()
            .init_resource::<ui::FpsMeter>()
            .init_resource::<props::PropMap>()
            .init_resource::<props::TerrainState>()
            .init_resource::<props::GhostState>()
            .init_resource::<props::EffectSpawnQueue>()
            .init_resource::<props::Effects>()
            .init_resource::<ui::OverlayState>()
            .init_resource::<ai::AiState>()
            .init_resource::<poi::PoiState>()
            .init_resource::<sfx::StormVol>()
            .add_systems(Startup, setup_fonts)
            .add_systems(Startup, ui::hud_setup.after(setup_fonts))
            .add_systems(
                Startup,
                (
                    props::build_meshlib,
                    props::build_matlib,
                    sfx::build_sfxlib,
                    sfx::sfx_loops_setup,
                    spawn_camera,
                    sky::sky_setup,
                    visor::visor_setup.before(ui::hud_setup),
                    poi::poi_world_setup.after(props::build_matlib),
                    map::map_setup.after(poi::poi_world_setup),
                ),
            )
            .add_systems(
                Update,
                (
                    player::input_and_tick,
                    player::camera_update.after(player::input_and_tick),
                    sky::settings_apply,
                    sky::sky_update.after(player::input_and_tick),
                    sky::sky_meteors.after(sky::sky_update),
                    sky::sky_visibility.after(player::input_and_tick),
                    visor::visor_update.after(ui::hud_update),
                    map::map_update.after(player::input_and_tick),
                    poi::poi_update
                        .after(player::input_and_tick)
                        .before(ai::ai_think),
                    poi::gait_update.after(player::input_and_tick),
                    ai::ai_think.after(player::input_and_tick),
                    ai::ai_update.after(ai::ai_think),
                    sfx::ambient_audio.after(player::input_and_tick),
                    props::world_sync.after(player::input_and_tick),
                    props::ghost_update.after(player::input_and_tick),
                    props::effects_update.after(player::input_and_tick),
                    sfx::play_events
                        .after(player::input_and_tick)
                        .before(ui::hud_update),
                    ui::hud_update.after(player::input_and_tick),
                    ui::overlay_manager.after(player::input_and_tick),
                    ui::ui_actions,
                ),
            );
    }
}

/// Точка входа приложения.
pub fn run() {
    install_panic_hook();
    log_line("[КРАТЕР-7] старт приложения (Rust/Bevy)");
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "КРАТЕР-7 — выживание на Селене-4".into(),
                        ..default()
                    }),
                    exit_condition: ExitCondition::OnPrimaryClosed,
                    close_when_requested: false,
                })
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(WgpuSettings {
                        backends: Some(wgpu_backends()),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(GameViewPlugin)
        .run();
}
