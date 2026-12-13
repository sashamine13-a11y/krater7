//! Интерфейс: HUD, меню, инвентарь, крафт, строительство, лор, экраны смерти/победы.
//!
//! Постоянные HUD-элементы обновляются каждый кадр; оверлеи пересоздаются
//! при смене экрана или раз в 0.3 с (динамическое содержимое).

use bevy::ecs::relationship::RelatedSpawner;
use bevy::prelude::*;
use bevy::ecs::relationship::RelatedSpawnerCommands;
use bevy::text::{JustifyText, LineBreak};
use bevy::ui::{JustifyContent, Overflow, PositionType, Val};

use crate::game::craft::{BUILDS, RECIPES};
use crate::game::events::Snd;
use crate::game::items::{ItemKind, ITEM_COUNT};
use crate::game::lore::LORE;
use crate::game::{Screen, Session};
use crate::view::{Game, FontHandles};

// ---------- Теги ----------

#[derive(Component)]
pub struct OverlayRoot;

#[derive(Component)]
pub struct BarFill(pub usize);
#[derive(Component)]
pub struct BarText(pub usize);
#[derive(Component)]
pub struct ClockText;
#[derive(Component)]
pub struct ObjectiveText;
#[derive(Component)]
pub struct ShipText;
#[derive(Component)]
pub struct MarkersText;
#[derive(Component)]
pub struct WarningText;
#[derive(Component)]
pub struct PromptText;
#[derive(Component)]
pub struct PromptBar;
#[derive(Component)]
pub struct PromptBarFill;
#[derive(Component)]
pub struct ToastText(pub usize);
#[derive(Component)]
pub struct Crosshair;
#[derive(Component)]
pub struct StormOverlay;
#[derive(Component)]
pub struct DamageOverlay;
#[derive(Component)]
pub struct AiPanel;
#[derive(Component)]
pub struct AiText;
#[derive(Component)]
pub struct SectorText;
#[derive(Component)]
pub struct FpsText;

#[derive(Component, Clone, Copy, PartialEq)]
pub enum UiAction {
    None,
    NewGame,
    Continue,
    Quit,
    Resume,
    Save,
    Load,
    Respawn,
    LoreClose,
    UseItem(usize),
    Craft(usize),
    Build(usize),
    IntroSkip,
    WinMenu,
    SettingsOpen,
    SettingsBack,
    /// Изменить чувствительность: +1/-1 шаг.
    SensAdjust(i32),
    /// Изменить FOV: +1/-1 шаг (в градусах/5).
    FovAdjust(i32),
    ShadowsCycle,
}

/// Реестр HUD-сущностей.
#[derive(Resource)]
pub struct UiRefs {
    pub fps: Entity,
    pub bar_fills: [Entity; 5],
    pub bar_texts: [Entity; 5],
    pub clock: Entity,
    pub objective: Entity,
    pub ship: Entity,
    pub markers: Entity,
    pub warning: Entity,
    pub prompt: Entity,
    pub prompt_bar: Entity,
    pub prompt_bar_fill: Entity,
    pub toasts: [Entity; 6],
    pub crosshair: Entity,
    pub storm: Entity,
    pub damage: Entity,
    pub ai_text: Entity,
    pub sector: Entity,
}

/// Текущий оверлей.
#[derive(Resource, Default)]
pub struct OverlayState {
    pub kind: OverlayKind,
    pub entity: Option<Entity>,
    pub refresh: f32,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum OverlayKind {
    #[default]
    None,
    Menu,
    Intro,
    Pause,
    Settings,
    Inventory,
    Craft,
    Build,
    Lore,
    Dead,
    Launch,
    Win,
}

/// Тосты/предупреждения (наполняются из событий).
#[derive(Resource, Default)]
pub struct ToastState {
    pub toasts: Vec<(String, f32)>,
    pub warning: Option<(String, f32)>,
}

/// Photo mode (F8): HUD скрыт, остаётся только визор шлема.
#[derive(Resource, Default)]
pub struct PhotoMode(pub bool);

/// FPS-метр (F3).
#[derive(Resource, Default)]
pub struct FpsMeter {
    pub show: bool,
    acc: f32,
    n: u32,
    val: f32,
}

const BAR_NAMES: [&str; 5] = ["O2", "Вода", "Еда", "Здоровье", "Батарея"];
const BAR_COLORS: [Color; 5] = [
    Color::srgb(0.1, 0.75, 0.9),
    Color::srgb(0.25, 0.5, 1.0),
    Color::srgb(1.0, 0.6, 0.15),
    Color::srgb(0.95, 0.2, 0.2),
    Color::srgb(0.95, 0.85, 0.25),
];

// ---------- Хелперы ----------

fn set_text(t: &mut Text, s: &str) {
    t.0 = s.to_string();
}

pub fn text_bundle(font: &Handle<Font>, s: &str, size: f32, color: Color, justify: JustifyText) -> impl Bundle {
    (
        Text::new(s.to_string()),
        TextFont {
            font: font.clone(),
            font_size: size,
            ..default()
        },
        TextColor(color),
        TextLayout {
            justify,
            linebreak: LineBreak::WordBoundary,
        },
    )
}

fn spawn_text<T: Component>(p: &mut RelatedSpawnerCommands<ChildOf>, font: &Handle<Font>, s: &str, size: f32, color: Color, tag: T) -> Entity {
    p.spawn((text_bundle(font, s, size, color, JustifyText::Left), tag)).id()
}

fn spawn_button(p: &mut RelatedSpawnerCommands<ChildOf>, font: &Handle<Font>, label: &str, action: UiAction, width: f32) -> Entity {
    p.spawn((
        Button,
        Node {
            width: Val::Px(width),
            height: Val::Px(42.0),
            margin: UiRect::all(Val::Px(5.0)),
            justify_content: JustifyContent::Center,
            align_items: bevy::ui::AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.13, 0.3, 0.42, 0.92)),
        BorderRadius::all(Val::Px(7.0)),
        action,
    ))
    .with_children(|b| {
        b.spawn(text_bundle(font, label, 21.0, Color::srgb(0.95, 0.97, 1.0), JustifyText::Center));
    })
    .id()
}

/// То же для глубоко вложенных спавнеров (RelatedSpawner внутри саб-дерева).
#[allow(dead_code)]
fn spawn_button_rs(p: &mut RelatedSpawner<ChildOf>, font: &Handle<Font>, label: &str, action: UiAction, width: f32) -> Entity {
    p.spawn((
        Button,
        Node {
            width: Val::Px(width),
            height: Val::Px(42.0),
            margin: UiRect::all(Val::Px(5.0)),
            justify_content: JustifyContent::Center,
            align_items: bevy::ui::AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.13, 0.3, 0.42, 0.92)),
        BorderRadius::all(Val::Px(7.0)),
        action,
    ))
    .with_children(|b| {
        b.spawn(text_bundle(font, label, 21.0, Color::srgb(0.95, 0.97, 1.0), JustifyText::Center));
    })
    .id()
}

// ---------- Постоянный HUD ----------

pub fn hud_setup(mut commands: Commands, fonts: Res<FontHandles>) {
    let f = fonts.regular.clone();
    let fb = fonts.bold.clone();

    let crosshair = commands
        .spawn((
            Crosshair,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Percent(50.0),
                width: Val::Px(6.0),
                height: Val::Px(6.0),
                margin: UiRect::new(Val::Px(-3.0), Val::Px(0.0), Val::Px(-3.0), Val::Px(0.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
            BorderRadius::all(Val::Px(3.0)),
            Visibility::Hidden,
        ))
        .id();

    let mut fps_ent = Entity::PLACEHOLDER;
    let _fps_box = commands
        .spawn((Node {
            position_type: PositionType::Absolute,
            right: Val::Px(16.0),
            top: Val::Px(12.0),
            ..default()
        },))
        .with_children(|p| {
            fps_ent = spawn_text(p, &f, "", 15.0, Color::srgb(0.7, 0.85, 0.7), FpsText);
        })
        .id();
    let _ = _fps_box;

    // Важно: в UiRefs кладём сущность ТЕКСТА (не контейнера) — иначе
    // обновления текста тихо не срабатывают.
    let mut clock = Entity::PLACEHOLDER;
    let _clock_box = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(16.0),
                top: Val::Px(12.0),
                ..default()
            },
        ))
        .with_children(|p| {
            clock = spawn_text(p, &fb, "День 1  07:12  −45°C  С", 23.0, Color::srgb(0.92, 0.95, 1.0), ClockText);
        })
        .id();

    let mut sector = Entity::PLACEHOLDER;
    let _sector_box = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(10.0),
                margin: UiRect::new(Val::Px(-170.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0)),
                width: Val::Px(340.0),
                ..default()
            },
        ))
        .with_children(|p| {
            sector = spawn_text(p, &fb, "", 16.0, Color::srgb(0.55, 0.9, 1.0), SectorText);
        })
        .id();

    let objective = {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(16.0),
                    top: Val::Px(48.0),
                    width: Val::Px(560.0),
                    ..default()
                },
            ))
            .with_children(|p| {
                spawn_text(p, &f, "Задача: …", 19.0, Color::srgb(0.98, 0.9, 0.5), ObjectiveText);
            })
            .id()
    };
    let ship = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                top: Val::Px(46.0),
                width: Val::Px(300.0),
                ..default()
            },
        ))
        .with_children(|p| {
            spawn_text(p, &f, "", 17.0, Color::srgb(0.6, 0.8, 1.0), ShipText);
        })
        .id();

    let markers = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                top: Val::Px(90.0),
                width: Val::Px(320.0),
                flex_direction: bevy::ui::FlexDirection::Column,
                ..default()
            },
        ))
        .with_children(|p| {
            spawn_text(p, &f, "", 16.0, Color::srgb(0.7, 0.9, 0.8), MarkersText);
        })
        .id();

    let warning = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(84.0),
                width: Val::Px(760.0),
                margin: UiRect::new(Val::Px(-380.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            spawn_text(p, &fb, "", 25.0, Color::srgb(1.0, 0.45, 0.3), WarningText);
        })
        .id();

    let mut bar_fills = [Entity::PLACEHOLDER; 5];
    let mut bar_texts = [Entity::PLACEHOLDER; 5];
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(16.0),
                bottom: Val::Px(16.0),
                flex_direction: bevy::ui::FlexDirection::Column,
                ..default()
            },
        ))
        .with_children(|p| {
            for i in 0..5 {
                p.spawn((
                    Node {
                        flex_direction: bevy::ui::FlexDirection::Row,
                        align_items: bevy::ui::AlignItems::Center,
                        margin: UiRect::vertical(Val::Px(2.0)),
                        ..default()
                    },
                ))
                .with_children(|row| {
                    row.spawn(text_bundle(&f, &format!("{:<11}", BAR_NAMES[i]), 16.0, Color::srgb(0.85, 0.9, 0.95), JustifyText::Left));
                    row.spawn((
                        Node {
                            width: Val::Px(190.0),
                            height: Val::Px(13.0),
                            margin: UiRect::horizontal(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.08, 0.1, 0.13, 0.75)),
                        BorderRadius::all(Val::Px(3.0)),
                    ))
                    .with_children(|bar| {
                        bar_fills[i] = bar
                            .spawn((
                                BarFill(i),
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(BAR_COLORS[i]),
                                BorderRadius::all(Val::Px(3.0)),
                            ))
                            .id();
                    });
                    bar_texts[i] = spawn_text(row, &f, "100%", 15.0, Color::srgb(0.9, 0.93, 0.97), BarText(i));
                });
            }
        });

    let mut toasts = [Entity::PLACEHOLDER; 6];
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                bottom: Val::Px(150.0),
                width: Val::Px(420.0),
                flex_direction: bevy::ui::FlexDirection::Column,
                align_items: bevy::ui::AlignItems::FlexEnd,
                ..default()
            },
        ))
        .with_children(|p| {
            for i in 0..6 {
                toasts[i] = spawn_text(p, &f, "", 16.0, Color::srgb(0.95, 0.95, 0.9), ToastText(i));
            }
        });

    // Панель ЭХО-7: реплики встроенного ИИ скафандра (печатная машинка)
    let mut ai_text = Entity::PLACEHOLDER;
    let _ai_panel = commands
        .spawn((
            AiPanel,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                bottom: Val::Px(24.0),
                width: Val::Px(430.0),
                flex_direction: bevy::ui::FlexDirection::Column,
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.05, 0.06, 0.62)),
            BorderRadius::all(Val::Px(9.0)),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn(text_bundle(
                &fb,
                "ЭХО-7 ▸ ИИ СКАФАНДРА",
                13.0,
                Color::srgb(0.35, 0.95, 0.85),
                JustifyText::Left,
            ));
            ai_text = spawn_text(p, &f, "", 17.0, Color::srgb(0.85, 0.97, 0.95), AiText);
        })
        .id();

    let prompt = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                bottom: Val::Percent(36.0),
                width: Val::Px(700.0),
                margin: UiRect::new(Val::Px(-350.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            spawn_text(p, &f, "", 20.0, Color::srgb(0.95, 0.97, 1.0), PromptText);
        })
        .id();

    let prompt_bar = commands
        .spawn((
            PromptBar,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                bottom: Val::Percent(33.0),
                width: Val::Px(240.0),
                height: Val::Px(8.0),
                margin: UiRect::new(Val::Px(-120.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.1, 0.13, 0.75)),
            BorderRadius::all(Val::Px(4.0)),
            Visibility::Hidden,
        ))
        .id();
    let prompt_bar_fill = commands
        .spawn((
            PromptBarFill,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                bottom: Val::Percent(33.0),
                width: Val::Percent(0.0),
                height: Val::Px(8.0),
                margin: UiRect::new(Val::Px(-120.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(1.0, 0.85, 0.3)),
            BorderRadius::all(Val::Px(4.0)),
            Visibility::Hidden,
        ))
        .id();

    let storm = commands
        .spawn((
            StormOverlay,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.45, 0.32, 0.2, 0.0)),
        ))
        .id();
    let damage = commands
        .spawn((
            DamageOverlay,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.7, 0.0, 0.0, 0.0)),
        ))
        .id();

    commands.insert_resource(UiRefs {
        bar_fills,
        bar_texts,
        clock,
        objective,
        ship,
        markers,
        warning,
        prompt,
        prompt_bar,
        prompt_bar_fill,
        toasts,
        crosshair,
        storm,
        damage,
        ai_text,
        sector,
        fps: fps_ent,
    });
}

// ---------- Обновление HUD ----------

pub fn hud_update(
    game: Res<Game>,
    mut toasts_res: ResMut<ToastState>,
    refs: Res<UiRefs>,
    mut q_text: Query<&mut Text>,
    mut q_node: Query<(&mut Node, Option<&BarFill>), Without<Text>>,
    mut q_vis: Query<&mut Visibility>,
    mut q_color: Query<&mut BackgroundColor>,
    time: Res<Time>,
    poi: Res<crate::view::poi::PoiState>,
    photo: Res<PhotoMode>,
    mut fps: ResMut<FpsMeter>,
) {
    let g = &game.0;
    let dt = time.delta_secs();

    // FPS-метр: усреднение за полсекунды
    if let Ok(mut t) = q_text.get_mut(refs.fps) {
        fps.acc += dt;
        fps.n += 1;
        if fps.acc > 0.5 {
            fps.val = fps.n as f32 / fps.acc;
            fps.acc = 0.0;
            fps.n = 0;
        }
        let fps_s = if fps.show { format!("{:.0} fps", fps.val) } else { String::new() };
        set_text(&mut t, &fps_s);
    }

    // Photo mode: скрыть весь HUD (визор живёт отдельно и остаётся)
    if photo.0 {
        for e in [
            refs.fps,
            refs.clock,
            refs.objective,
            refs.ship,
            refs.markers,
            refs.warning,
            refs.prompt,
            refs.prompt_bar,
            refs.prompt_bar_fill,
            refs.ai_text,
            refs.sector,
            refs.crosshair,
            refs.storm,
            refs.damage,
        ] {
            if let Ok(mut v) = q_vis.get_mut(e) {
                *v = Visibility::Hidden;
            }
        }
        for e in refs.toasts.iter().copied().chain(refs.bar_fills.iter().copied()).chain(refs.bar_texts.iter().copied()) {
            if let Ok(mut v) = q_vis.get_mut(e) {
                *v = Visibility::Hidden;
            }
        }
        return;
    }

    // Сектор карты над центром экрана
    if let Ok(mut t) = q_text.get_mut(refs.sector) {
        let (_, name) = crate::game::regions::region_at(g.player.pos.x, g.player.pos.z);
        set_text(&mut t, &format!("◈ {}", name));
    }

    // Тосты и предупреждения: таймеры
    for (_, ttl) in toasts_res.toasts.iter_mut() {
        *ttl -= dt;
    }
    toasts_res.toasts.retain(|(_, ttl)| *ttl > 0.0);
    if let Some((_, ttl)) = toasts_res.warning.as_mut() {
        *ttl -= dt;
        if *ttl <= 0.0 {
            toasts_res.warning = None;
        }
    }

    // Часы
    let h = g.hour();
    let (hh, mm) = ((h as u32) % 24, ((h - h.floor()) * 60.0) as u32);
    let temp = g.temp();
    if let Ok(mut t) = q_text.get_mut(refs.clock) {
        set_text(
            &mut t,
            &format!(
                "День {}  {:02}:{:02}  {:+.0}°C  {}{}",
                g.day_num(),
                hh,
                mm / 10 * 10,
                temp,
                g.compass(),
                if crate::game::survival::eclipse_factor(h) < 0.6 {
                    "  · ЗАТМЕНИЕ"
                } else {
                    ""
                }
            ),
        );
    }

    // Задача + корабль
    if let Ok(mut t) = q_text.get_mut(refs.objective) {
        set_text(&mut t, &format!("Задача: {}", g.objective_text()));
    }
    if let Ok(mut t) = q_text.get_mut(refs.ship) {
        let p = g.ship.progress();
        set_text(
            &mut t,
            &format!(
                "«Магеллан»: {:.0}%\nобшивка {}/10 · топливо {}/40",
                p,
                g.ship.hull,
                g.ship.fuel
            ),
        );
    }

    // Метки
    if let Ok(mut t) = q_text.get_mut(refs.markers) {
        let mut s = String::new();
        let pp = g.player.pos.xz();
        for m in g.marker_cache.iter().take(5) {
            let d = pp.dist(&m.pos) as u32;
            s.push_str(&format!("◆ {} — {} м\n", m.label, d));
        }
        s.push_str(&crate::view::poi::marker_lines(g, &poi));
        set_text(&mut t, &s);
    }

    // Шкалы
    let stats = [
        g.player.stats.o2,
        g.player.stats.water,
        g.player.stats.food,
        g.player.stats.hp,
        g.player.stats.battery,
    ];
    for i in 0..5 {
        let v = stats[i].clamp(0.0, 100.0);
        if let Ok((mut node, _)) = q_node.get_mut(refs.bar_fills[i]) {
            node.width = Val::Percent(v);
        }
        if let Ok(mut t) = q_text.get_mut(refs.bar_texts[i]) {
            set_text(&mut t, &format!("{:.0}%", v));
        }
    }

    // Предупреждение (мигает)
    if let Ok(mut t) = q_text.get_mut(refs.warning) {
        if let Some((w, _)) = &toasts_res.warning {
            set_text(&mut t, w);
        }
    }
    if let Ok(mut v) = q_vis.get_mut(refs.warning) {
        let show = toasts_res.warning.is_some() && matches!(g.screen, Screen::Play);
        let blink = (time.elapsed_secs() * 3.0).sin() > -0.3;
        let want = if show && blink { Visibility::Visible } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }

    // Подсказка прицела
    let prompt_visible = matches!(g.screen, Screen::Play) && g.prompt.is_some() && g.reading.is_none();
    if let Ok(mut v) = q_vis.get_mut(refs.prompt) {
        let want = if prompt_visible { Visibility::Visible } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if let Some(p) = &g.prompt {
        if let Ok(mut t) = q_text.get_mut(refs.prompt) {
            set_text(&mut t, &p.text);
        }
    }
    // Бар удержания
    let hold_prog = g.hold.as_ref().map(|h| (h.t / h.need).clamp(0.0, 1.0));
    if let Ok(mut v) = q_vis.get_mut(refs.prompt_bar) {
        let want = if hold_prog.is_some() { Visibility::Visible } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if let Ok(mut v) = q_vis.get_mut(refs.prompt_bar_fill) {
        let want = if hold_prog.is_some() { Visibility::Visible } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if let Some(pr) = hold_prog {
        if let Ok((mut node, _)) = q_node.get_mut(refs.prompt_bar_fill) {
            node.width = Val::Percent(pr * 100.0);
        }
    }

    // Прицел
    if let Ok(mut v) = q_vis.get_mut(refs.crosshair) {
        let show = matches!(g.screen, Screen::Play)
            && !g.pause_open
            && g.reading.is_none()
            && !g.inv_open
            && !g.craft_open
            && !g.build_open;
        let want = if show { Visibility::Visible } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }

    // Тосты
    for i in 0..6 {
        if let Ok(mut t) = q_text.get_mut(refs.toasts[i]) {
            let text = toasts_res.toasts.get(i).map(|(m, _)| m.clone()).unwrap_or_default();
            set_text(&mut t, &text);
        }
    }

    // Оверлей бури
    let storm_active = g.hazards.storm_active();
    if let Ok(mut bg) = q_color.get_mut(refs.storm) {
        let target = if storm_active { 0.22 } else { 0.0 };
        let cur = bg.0.to_srgba().alpha;
        let next = cur + (target - cur) * 0.05;
        bg.0 = Color::srgba(0.45, 0.32, 0.2, next);
    }

    // Красный флеш урона / низкого HP
    if let Ok(mut bg) = q_color.get_mut(refs.damage) {
        let low_hp = if g.player.stats.hp < 30.0 && matches!(g.screen, Screen::Play) {
            0.10 + 0.06 * (time.elapsed_secs() * 2.5).sin()
        } else {
            0.0
        };
        let hit = (g.shake * 0.18).min(0.2);
        let cur = bg.0.to_srgba().alpha;
        let target = (low_hp + hit).min(0.35);
        let next = cur + (target - cur) * 0.12;
        bg.0 = Color::srgba(0.7, 0.0, 0.0, next);
    }
}

// ---------- Оверлеи ----------

pub fn overlay_manager(
    mut commands: Commands,
    game: Res<Game>,
    fonts: Res<FontHandles>,
    settings: Res<crate::view::settings::Settings>,
    mut state: ResMut<OverlayState>,
    time: Res<Time>,
) {
    let g = &game.0;
    let want = match g.screen {
        Screen::Menu => OverlayKind::Menu,
        Screen::Intro { .. } => OverlayKind::Intro,
        Screen::Play => {
            if g.reading.is_some() {
                OverlayKind::Lore
            } else if g.settings_open {
                OverlayKind::Settings
            } else if g.pause_open {
                OverlayKind::Pause
            } else if g.inv_open {
                OverlayKind::Inventory
            } else if g.craft_open {
                OverlayKind::Craft
            } else if g.build_open {
                OverlayKind::Build
            } else {
                OverlayKind::None
            }
        }
        Screen::Dead { .. } => OverlayKind::Dead,
        Screen::Launch { .. } => OverlayKind::Launch,
        Screen::Win { .. } => OverlayKind::Win,
    };

    let refresh_due = state.refresh <= 0.0;
    if state.kind != want || (refresh_due && matches!(want, OverlayKind::Inventory | OverlayKind::Craft | OverlayKind::Build | OverlayKind::Settings)) {
        if let Some(e) = state.entity.take() {
            commands.entity(e).despawn();
        }
        state.kind = want;
        state.entity = spawn_overlay(&mut commands, &fonts, g, &settings, want);
        state.refresh = 0.3;
    }
    state.refresh -= time.delta_secs();
}

fn spawn_overlay(
    commands: &mut Commands,
    fonts: &FontHandles,
    g: &Session,
    settings: &crate::view::settings::Settings,
    kind: OverlayKind,
) -> Option<Entity> {
    let f = &fonts.regular;
    let fb = &fonts.bold;
    let e = match kind {
        OverlayKind::None => return None,
        OverlayKind::Menu => {
            let save_exists = crate::view::player::save_file_exists();
            let mut b = commands.spawn((
                OverlayRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: bevy::ui::FlexDirection::Column,
                    align_items: bevy::ui::AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.82)),
            ));
            b.with_children(|p| {
                p.spawn(text_bundle(fb, "КРАТЕР-7", 76.0, Color::srgb(1.0, 0.55, 0.35), JustifyText::Center));
                p.spawn(text_bundle(
                    f,
                    "Выживание на спутнике Селена-4 планеты Ардан",
                    22.0,
                    Color::srgb(0.8, 0.85, 0.9),
                    JustifyText::Center,
                ));
                p.spawn(text_bundle(
                    f,
                    "Кратер «Тихий» · диаметр дна ~4 км · стены ~420 м · планета 3.4° в небе",
                    17.0,
                    Color::srgb(0.55, 0.62, 0.7),
                    JustifyText::Center,
                ));
                p.spawn((Node {
                    height: Val::Px(30.0),
                    ..default()
                },));
                spawn_button(p, f, "НОВАЯ ИГРА", UiAction::NewGame, 320.0);
                if save_exists {
                    spawn_button(p, f, "ПРОДОЛЖИТЬ", UiAction::Continue, 320.0);
                }
                spawn_button(p, f, "ВЫХОД", UiAction::Quit, 320.0);
                p.spawn((Node {
                    height: Val::Px(24.0),
                    ..default()
                },));
                p.spawn(text_bundle(
                    f,
                    "WASD — движение · Мышь — обзор · E — действие · Shift — бег · Space — прыжок\nTab — инвентарь · C — крафт · B — стройка · F5/F9 — сейв/лоад · Esc — пауза",
                    16.0,
                    Color::srgb(0.5, 0.58, 0.66),
                    JustifyText::Center,
                ));
            });
            b.id()
        }
        OverlayKind::Intro => {
            let t = match g.screen {
                Screen::Intro { t } => t,
                _ => 0.0,
            };
            let lines: [(&str, f32, f32); 5] = [
                ("Рейс 71. Грузовой транспорт «Магеллан».\nКурс: орбита Селены-4.", 0.5, 4.5),
                ("Неучтённый метеорный поток.\nПробитие топливного бака №2.", 4.5, 9.0),
                ("Аварийное разделение.\nКапсула «Феникс» уходит на торможение.", 9.0, 13.5),
                ("Жёсткая посадка. Кратер «Тихий».", 13.5, 17.5),
                ("День 1. Вы живы.\nОтсюда можно улететь — но корабль нужно собрать заново.", 17.5, 22.0),
            ];
            let mut b = commands.spawn((
                OverlayRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: bevy::ui::FlexDirection::Column,
                    align_items: bevy::ui::AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.02, 0.55)),
            ));
            b.with_children(|p| {
                let mut shown = false;
                for (text, t0, t1) in lines {
                    if t >= t0 && t < t1 {
                        p.spawn(text_bundle(fb, text, 26.0, Color::srgb(0.92, 0.94, 0.98), JustifyText::Center));
                        shown = true;
                    }
                }
                if !shown {
                    p.spawn(text_bundle(fb, "", 26.0, Color::NONE, JustifyText::Center));
                }
                p.spawn((Node {
                    height: Val::Px(60.0),
                    ..default()
                },));
                p.spawn(text_bundle(f, "[Пробел / клик — пропустить]", 16.0, Color::srgb(0.5, 0.55, 0.6), JustifyText::Center));
                p.spawn(text_bundle(f, "КРАТЕР-7 · v1.16.0 · сборка 2026-12-12", 13.0, Color::srgb(0.42, 0.47, 0.52), JustifyText::Center));
                let _ = shown;
            });
            b.id()
        }
        OverlayKind::Pause => {
            let mut b = commands.spawn((
                OverlayRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    align_items: bevy::ui::AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            ));
            b.with_children(|p| {
                p.spawn((
                    Node {
                        width: Val::Px(420.0),
                        padding: UiRect::all(Val::Px(24.0)),
                        flex_direction: bevy::ui::FlexDirection::Column,
                        align_items: bevy::ui::AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.07, 0.1, 0.14, 0.96)),
                    BorderRadius::all(Val::Px(12.0)),
                ))
                .with_children(|p| {
                    p.spawn(text_bundle(fb, "ПАУЗА", 40.0, Color::srgb(0.95, 0.95, 1.0), JustifyText::Center));
                    p.spawn(text_bundle(
                        f,
                        &format!(
                            "День {} · добыто {} ед. · ящиков {} · смертей {} · задача {}/{}",
                            g.day_num(),
                            g.mined_total,
                            g.boxes_read,
                            g.deaths,
                            g.objective_idx + 1,
                            crate::game::OBJECTIVES.len()
                        ),
                        16.0,
                        Color::srgb(0.7, 0.78, 0.85),
                        JustifyText::Center,
                    ));
                    spawn_button(p, f, "Продолжить", UiAction::Resume, 340.0);
                    spawn_button(p, f, "Настройки", UiAction::SettingsOpen, 340.0);
                    spawn_button(p, f, "Сохранить (F5)", UiAction::Save, 340.0);
                    spawn_button(p, f, "Загрузить (F9)", UiAction::Load, 340.0);
                    spawn_button(p, f, "Выход из игры", UiAction::Quit, 340.0);
                });
            });
            b.id()
        }
        OverlayKind::Settings => {
            let st = &settings;
            let mut b = commands.spawn(panel_root());
            b.with_children(|p| {
                p.spawn((
                    Node {
                        width: Val::Px(520.0),
                        padding: UiRect::all(Val::Px(24.0)),
                        flex_direction: bevy::ui::FlexDirection::Column,
                        align_items: bevy::ui::AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.07, 0.1, 0.14, 0.96)),
                    BorderRadius::all(Val::Px(12.0)),
                ))
                .with_children(|c| {
                    c.spawn(text_bundle(fb, "НАСТРОЙКИ", 32.0, Color::srgb(0.95, 0.95, 1.0), JustifyText::Center));
                    let row = |c: &mut RelatedSpawnerCommands<ChildOf>, label: &str, value: &str, minus: UiAction, plus: UiAction| {
                        c.spawn((
                            Node {
                                flex_direction: bevy::ui::FlexDirection::Row,
                                align_items: bevy::ui::AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                margin: UiRect::vertical(Val::Px(6.0)),
                                width: Val::Percent(100.0),
                                ..default()
                            },
                        ))
                        .with_children(|r| {
                            r.spawn(text_bundle(f, label, 19.0, Color::srgb(0.85, 0.88, 0.92), JustifyText::Left));
                            r.spawn((Node {
                                flex_direction: bevy::ui::FlexDirection::Row,
                                align_items: bevy::ui::AlignItems::Center,
                                column_gap: Val::Px(10.0),
                                ..default()
                            },))
                            .with_children(|b| {
                                spawn_button(b, f, "−", minus, 44.0);
                                b.spawn(text_bundle(f, value, 19.0, Color::srgb(1.0, 0.9, 0.55), JustifyText::Center));
                                spawn_button(b, f, "+", plus, 44.0);
                            });
                        });
                    };
                    row(
                        &mut *c,
                        "Чувствительность мыши",
                        &format!("{:.1}×", st.sens),
                        UiAction::SensAdjust(-1),
                        UiAction::SensAdjust(1),
                    );
                    row(
                        &mut *c,
                        "Угол обзора (FOV)",
                        &format!("{:.0}°", st.fov_deg),
                        UiAction::FovAdjust(-1),
                        UiAction::FovAdjust(1),
                    );
                    // Тени: одна кнопка цикла
                    c.spawn((
                        Node {
                            flex_direction: bevy::ui::FlexDirection::Row,
                            align_items: bevy::ui::AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            margin: UiRect::vertical(Val::Px(6.0)),
                            width: Val::Percent(100.0),
                            ..default()
                        },
                    ))
                    .with_children(|r| {
                        r.spawn(text_bundle(f, "Тени", 19.0, Color::srgb(0.85, 0.88, 0.92), JustifyText::Left));
                        spawn_button(r, f, st.shadows_label(), UiAction::ShadowsCycle, 160.0);
                    });
                    c.spawn((Node {
                        height: Val::Px(10.0),
                        ..default()
                    },));
                    spawn_button(c, f, "Назад (Esc)", UiAction::SettingsBack, 300.0);
                });
            });
            b.id()
        }
        OverlayKind::Inventory => {
            let mut b = commands.spawn(panel_root());
            b.with_children(|p| {
                p.spawn((
                        Node {
                            width: Val::Px(760.0),
                            height: Val::Px(560.0),
                            padding: UiRect::all(Val::Px(20.0)),
                            flex_direction: bevy::ui::FlexDirection::Column,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.06, 0.09, 0.13, 0.97)),
                        BorderRadius::all(Val::Px(12.0)),
                    ))
                    .with_children(|c| {
                    c.spawn(text_bundle(fb, "ИНВЕНТАРЬ  [Tab — закрыть]", 30.0, Color::srgb(0.95, 0.95, 1.0), JustifyText::Left));
                    let mut any = false;
                    for i in 0..ITEM_COUNT {
                        let k = ItemKind::from_idx(i);
                        let n = g.inv.count(k);
                        if n == 0 {
                            continue;
                        }
                        any = true;
                        c.spawn((
                                Node {
                                    flex_direction: bevy::ui::FlexDirection::Row,
                                    align_items: bevy::ui::AlignItems::Center,
                                    margin: UiRect::vertical(Val::Px(3.0)),
                                    width: Val::Percent(100.0),
                                    ..default()
                                },
                            ))
                            .with_children(|r| {
                            r.spawn(text_bundle(f, &format!("{} ×{}", k.name_ru(), n), 20.0, Color::srgb(0.9, 0.93, 0.97), JustifyText::Left));
                            if k.use_effect().is_some() {
                                r.spawn((Node {
                                    width: Val::Px(12.0),
                                    ..default()
                                },));
                                spawn_button(r, f, "Использовать", UiAction::UseItem(i), 190.0);
                            }
                        });
                    }
                    if !any {
                        c.spawn(text_bundle(f, "Пусто. Ищите обломки возле капсулы.", 20.0, Color::srgb(0.6, 0.65, 0.7), JustifyText::Left));
                    }
                    // инструменты
                    let tools = [
                        ("Мультитул", g.player.tools[0]),
                        ("Кирка", g.player.tools[1]),
                        ("Бур", g.player.tools[2]),
                    ];
                    let mut ts = String::from("Инструменты: ");
                    for (name, has) in tools {
                        if has {
                            ts.push_str(&format!("{name} ✓  "));
                        }
                    }
                    if ts.ends_with(": ") {
                        ts.push_str("нет");
                    }
                    c.spawn(text_bundle(f, &ts, 19.0, Color::srgb(0.7, 0.85, 0.95), JustifyText::Left));
                });
            });
            b.id()
        }
        OverlayKind::Craft => {
            let mut b = commands.spawn(panel_root());
            b.with_children(|p| {
                p.spawn((
                    Node {
                        width: Val::Px(820.0),
                        padding: UiRect::all(Val::Px(20.0)),
                        flex_direction: bevy::ui::FlexDirection::Column,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.09, 0.13, 0.97)),
                    BorderRadius::all(Val::Px(12.0)),
                ))
                .with_children(|c| {
                    c.spawn(text_bundle(fb, "КРАФТ  [C — закрыть]", 30.0, Color::srgb(0.95, 0.95, 1.0), JustifyText::Left));
                    if let Some((idx, rem)) = &g.synth {
                        c.spawn(text_bundle(
                            f,
                            &format!("Синтезатор работает: {} — {:.0} с", RECIPES[*idx].name, rem),
                            18.0,
                            Color::srgb(0.5, 0.9, 0.6),
                            JustifyText::Left,
                        ));
                    }
                    for (i, rec) in RECIPES.iter().enumerate() {
                        let costs: String = rec
                            .ins
                            .iter()
                            .map(|(k, n)| {
                                let have = g.inv.count(*k);
                                let ok = have >= *n;
                                format!("[{}{}×{}]", if ok { "✓" } else { "✗" }, k.name_ru(), n)
                            })
                            .collect::<Vec<_>>()
                            .join(" ");
                        let afford = rec.ins.iter().all(|(k, n)| g.inv.count(*k) >= *n);
                        c.spawn((
                                Node {
                                    flex_direction: bevy::ui::FlexDirection::Row,
                                    align_items: bevy::ui::AlignItems::Center,
                                    margin: UiRect::vertical(Val::Px(2.0)),
                                    width: Val::Percent(100.0),
                                    ..default()
                                },
                            ))
                            .with_children(|r| {
                            let color = if afford { Color::srgb(0.85, 0.95, 0.85) } else { Color::srgb(0.55, 0.6, 0.65) };
                            r.spawn(text_bundle(f, &format!("{} — {}", rec.name, costs), 18.0, color, JustifyText::Left));
                            r.spawn((Node {
                                width: Val::Px(12.0),
                                ..default()
                            },));
                            let action = if afford { UiAction::Craft(i) } else { UiAction::None };
                            let label = if rec.time > 0.0 { "Синтез" } else { "Создать" };
                            spawn_button(r, f, label, action, 130.0);
                        });
                    }
                });
            });
            b.id()
        }
        OverlayKind::Build => {
            let mut b = commands.spawn(panel_root());
            b.with_children(|p| {
                p.spawn((
                    Node {
                        width: Val::Px(800.0),
                        padding: UiRect::all(Val::Px(20.0)),
                        flex_direction: bevy::ui::FlexDirection::Column,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.09, 0.13, 0.97)),
                    BorderRadius::all(Val::Px(12.0)),
                ))
                .with_children(|c| {
                    c.spawn(text_bundle(fb, "СТРОИТЕЛЬСТВО  [B — закрыть]", 30.0, Color::srgb(0.95, 0.95, 1.0), JustifyText::Left));
                    for (i, def) in BUILDS.iter().enumerate() {
                        // Стартовый набор: постройка бесплатна, если набор взят у капсулы
                        let kit_slot = def.kind.kit_slot();
                        let has_kit = kit_slot.map(|s| g.kits[s]).unwrap_or(false);
                        let (costs, afford) = if has_kit {
                            ("НАБОР УСТАНОВЛЕН".to_string(), true)
                        } else {
                            let costs: String = def
                                .ins
                                .iter()
                                .map(|(k, n)| format!("{}×{}", k.name_ru(), n))
                                .collect::<Vec<_>>()
                                .join(", ");
                            let afford = def.ins.iter().all(|(k, n)| g.inv.count(*k) >= *n);
                            (costs, afford)
                        };
                        c.spawn((
                                Node {
                                    flex_direction: bevy::ui::FlexDirection::Row,
                                    align_items: bevy::ui::AlignItems::Center,
                                    margin: UiRect::vertical(Val::Px(2.0)),
                                    width: Val::Percent(100.0),
                                    ..default()
                                },
                            ))
                            .with_children(|r| {
                            let color = if afford { Color::srgb(0.85, 0.95, 0.85) } else { Color::srgb(0.55, 0.6, 0.65) };
                            r.spawn(text_bundle(f, &format!("{} — {} ({})", def.name, costs, def.desc), 18.0, color, JustifyText::Left));
                            r.spawn((Node {
                                width: Val::Px(12.0),
                                ..default()
                            },));
                            let action = if afford { UiAction::Build(i) } else { UiAction::None };
                            spawn_button(r, f, "Строить", action, 130.0);
                        });
                    }
                    c.spawn(text_bundle(
                        f,
                        "Выберите постройку, наведите на ровное место вдали от объектов и нажмите E.",
                        17.0,
                        Color::srgb(0.6, 0.68, 0.75),
                        JustifyText::Left,
                    ));
                });
            });
            b.id()
        }
        OverlayKind::Lore => {
            let mut b = commands.spawn(panel_root());
            b.with_children(|p| {
                p.spawn((
                    Node {
                        width: Val::Px(720.0),
                        height: Val::Px(600.0),
                        padding: UiRect::all(Val::Px(24.0)),
                        flex_direction: bevy::ui::FlexDirection::Column,
                        align_items: bevy::ui::AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.05, 0.07, 0.1, 0.98)),
                    BorderRadius::all(Val::Px(12.0)),
                ))
                .with_children(|c| {
                    if let Some(idx) = g.reading {
                        let entry = &LORE[idx];
                        c.spawn(text_bundle(fb, entry.title, 26.0, Color::srgb(0.95, 0.9, 0.6), JustifyText::Center));
                        c.spawn((Node {
                            height: Val::Px(10.0),
                            ..default()
                        },));
                        c.spawn(text_bundle(f, entry.body, 19.0, Color::srgb(0.88, 0.9, 0.94), JustifyText::Left));
                        spawn_button(c, f, "Закрыть [Esc]", UiAction::LoreClose, 220.0);
                    }
                });
            });
            b.id()
        }
        OverlayKind::Dead => {
            let mut b = commands.spawn((
                OverlayRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: bevy::ui::FlexDirection::Column,
                    align_items: bevy::ui::AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.25, 0.0, 0.0, 0.6)),
            ));
            b.with_children(|p| {
                p.spawn(text_bundle(fb, "ВЫ ПОГИБЛИ", 64.0, Color::srgb(1.0, 0.3, 0.25), JustifyText::Center));
                p.spawn(text_bundle(f, &g.death_cause, 20.0, Color::srgb(0.9, 0.75, 0.7), JustifyText::Center));
                p.spawn(text_bundle(
                    f,
                    &format!("День {}. Капсула «Феникс» сохранила вас в криокапсуле.\nЧасть ресурсов потеряна.", g.day_num()),
                    22.0,
                    Color::srgb(0.9, 0.85, 0.85),
                    JustifyText::Center,
                ));
                spawn_button(p, f, "Возродиться у капсулы [Enter]", UiAction::Respawn, 420.0);
            });
            b.id()
        }
        OverlayKind::Launch => {
            let t = match g.screen {
                Screen::Launch { t } => t,
                _ => 0.0,
            };
            let phase = if t < 3.0 {
                "ЗАПУСК: 3… 2… 1…"
            } else if t < 8.0 {
                "ПОДЪЁМ. ДВИГАТЕЛЬ — ШТАТНЫЙ РЕЖИМ."
            } else if t < 15.0 {
                "СТЕНА КРАТЕРА ПОЗАДИ. НЕБО ТЕМНЕЕТ."
            } else if t < 21.0 {
                "ВЫХОД НА ТРАЕКТОРИЮ УБЕГАНИЯ…"
            } else {
                "ОРБИТА. «МАГЕЛЛАН» СНОВА В КОСМОСЕ."
            };
            let alpha = (t * 0.5).min(0.92);
            let mut b = commands.spawn((
                OverlayRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    align_items: bevy::ui::AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, alpha)),
            ));
            b.with_children(|p| {
                p.spawn(text_bundle(fb, phase, 44.0, Color::srgb(1.0, 0.9, 0.7), JustifyText::Center));
            });
            b.id()
        }
        OverlayKind::Win => {
            let mut b = commands.spawn((
                OverlayRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: bevy::ui::FlexDirection::Column,
                    align_items: bevy::ui::AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.02, 0.05, 0.8)),
            ));
            b.with_children(|p| {
                p.spawn(text_bundle(fb, "МИССИЯ ВЫПОЛНЕНА", 60.0, Color::srgb(1.0, 0.85, 0.4), JustifyText::Center));
                p.spawn(text_bundle(
                    f,
                    &format!(
                        "Вы улетели с Селены-4.\n\nСуток выживания: {}\nДобыто ресурсов: {}\nПрочитано записей: {}\nПогиблений: {}",
                        g.day_num(),
                        g.mined_total,
                        g.boxes_read,
                        g.deaths
                    ),
                    24.0,
                    Color::srgb(0.9, 0.93, 0.97),
                    JustifyText::Center,
                ));
                p.spawn(text_bundle(
                    f,
                    "«Ардан всё ещё висит в небе. Но теперь — за кормой.»",
                    20.0,
                    Color::srgb(0.7, 0.75, 0.8),
                    JustifyText::Center,
                ));
                spawn_button(p, f, "В главное меню [Enter]", UiAction::WinMenu, 380.0);
            });
            b.id()
        }
    };
    Some(e)
}

fn panel_root() -> impl Bundle {
    (
        OverlayRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: bevy::ui::AlignItems::Center,
            justify_content: JustifyContent::Center,
            overflow: Overflow::visible(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
    )
}

// ---------- Кнопки ----------

pub fn ui_actions(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut settings: ResMut<crate::view::settings::Settings>,
    sfx: Res<crate::view::sfx::SfxLib>,
    q: Query<(&Interaction, &UiAction), Changed<Interaction>>,
    mut exit: EventWriter<AppExit>,
) {
    for (interaction, action) in &q {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if let Some(h) = sfx.map.get(&Snd::Click) {
            commands.spawn((bevy::audio::AudioPlayer::new(h.clone()), bevy::audio::PlaybackSettings::ONCE));
        }
        match action {
            UiAction::None => {}
            UiAction::NewGame => {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(42);
                *game = Game(Session::new(seed));
            }
            UiAction::Continue => {
                if let Ok(json) = crate::view::player::load_from_file() {
                    if let Ok(s) = Session::load_json(&json) {
                        *game = Game(s);
                    }
                }
            }
            UiAction::Quit => {
                exit.write(AppExit::Success);
            }
            UiAction::Resume => game.0.toggle_pause(),
            UiAction::Save => {
                if let Ok(json) = game.0.save_json() {
                    let _ = crate::view::player::save_to_file(&json);
                    game.0.events.push(crate::game::events::SEvent::Toast("Игра сохранена.".into()));
                }
            }
            UiAction::Load => {
                if let Ok(json) = crate::view::player::load_from_file() {
                    if let Ok(s) = Session::load_json(&json) {
                        *game = Game(s);
                        game.0.events.push(crate::game::events::SEvent::Toast("Игра загружена.".into()));
                    }
                }
            }
            UiAction::Respawn => game.0.respawn_confirm(),
            UiAction::LoreClose => game.0.lore_close(),
            UiAction::UseItem(i) => game.0.use_item(*i),
            UiAction::Craft(i) => game.0.craft(*i),
            UiAction::Build(i) => game.0.build_select(*i),
            UiAction::IntroSkip => game.0.skip_intro(),
            UiAction::WinMenu => game.0.to_menu(),
            UiAction::SettingsOpen => game.0.open_settings(),
            UiAction::SettingsBack => {
                game.0.settings_open = false;
                game.0.pause_open = true;
            }
            UiAction::SensAdjust(dir) => {
                settings.sens = (settings.sens + *dir as f32 * 0.1).clamp(0.4, 2.4);
                settings.save();
            }
            UiAction::FovAdjust(dir) => {
                settings.fov_deg = (settings.fov_deg + *dir as f32 * 5.0).clamp(60.0, 100.0);
                settings.save();
            }
            UiAction::ShadowsCycle => {
                settings.shadows_next();
                settings.save();
            }
        }
    }
}
