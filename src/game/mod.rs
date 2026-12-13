//! Ядро игры «КРАТЕР-7»: сессия без привязки к рендеру.
//! Bevy-слой (feature "view") лишь подаёт ввод и отображает состояние.

pub mod craft;
pub mod events;
pub mod gen;
pub mod hazards;
pub mod items;
pub mod lore;
pub mod rocket;
pub mod regions;
pub mod rng;
pub mod save;
pub mod survival;

use craft::{mineral_gather, build_unlocked, RecipeOut, Station, Tool, BUILDS, RECIPES};
use events::{SEvent, Snd};
use gen::{BuildingKind, GeneratedWorld, MineralType, ObjKind, Terrain, WorldObj};
use hazards::Hazards;
use items::{Inventory, ItemKind};
use lore::{bonus_toast, Bonus, LORE};
use rng::{V2, V3};
use rocket::{Ship, FUEL_NEEDED, HULL_NEEDED};
use save::Snapshot;
use survival::{eclipse_factor, sun_factor, temp_at_hour, tick_stats, Stats, Zones, DAY_REAL, G, SEC_PER_HOUR};

/// Длина интро-ролика (с реального времени).
pub const INTRO_LEN: f32 = 22.0;
/// Длина стартовой кат-сцены запуска.
pub const LAUNCH_LEN: f32 = 26.0;
const START_TIME: f32 = 7.2 * SEC_PER_HOUR; // 07:12 первого дня

/// Dev-аргументы запуска: (--pos X Z, --hour H). Ничего не делает без флагов.
fn dev_args() -> (Option<(f32, f32)>, Option<f32>) {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize| a.get(i + 1).and_then(|s| s.parse().ok());
    let pos = a
        .iter()
        .position(|s| s == "--pos")
        .and_then(|i| num(i).zip(num(i + 1)));
    let hour = a
        .iter()
        .position(|s| s == "--hour")
        .and_then(|i| num(i))
        .map(|h| h * SEC_PER_HOUR);
    (pos, hour)
}

/// Ввод, собранный вью-слоем за кадр.
#[derive(Clone, Copy, Debug, Default)]
pub struct InputState {
    /// x: вправо, z: вперёд (в локальных осях игрока).
    pub move_v: V2,
    pub yaw_delta: f32,
    pub pitch_delta: f32,
    pub run: bool,
    pub jump: bool,
    pub hold_e: bool,
    /// Нормализованное направление взгляда камеры.
    pub cam_fwd: V3,
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub pos: V3,
    pub vel: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub tools: [bool; 3],
    pub stats: Stats,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Screen {
    Menu,
    Intro { t: f32 },
    Play,
    Dead { t: f32 },
    Launch { t: f32 },
    Win { t: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldKind {
    Loot,
    Mine,
    InstallHull,
    InstallEngine,
    InstallAvionics,
    InstallNav,
    InstallFuel,
}

#[derive(Clone, Copy, Debug)]
pub struct HoldState {
    pub id: u32,
    pub kind: HoldKind,
    pub t: f32,
    pub need: f32,
}

/// Подсказка у прицела.
#[derive(Clone, Debug)]
pub struct Prompt {
    pub text: String,
    /// >0 — действие по удержанию E столько секунд; 0 — по нажатию; disabled — просто инфо.
    pub hold_need: f32,
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkerKind {
    Capsule,
    Ship,
    Field,
    Nav,
}

#[derive(Clone, Debug)]
pub struct Marker {
    pub pos: V2,
    pub kind: MarkerKind,
    pub label: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Power {
    pub solar_kw: f32,
    pub o2_on: usize,
    pub o2_total: usize,
    pub synth_on: bool,
    pub synth_total: usize,
}

pub const OBJECTIVES: [&str; 11] = [
    "Осмотритесь и найдите спасательную капсулу «Феникс»",
    "Соберите 6 лома и 2 электроники из обломков рядом",
    "Скрафтите мультитул [C]",
    "Постройте верстак [B]",
    "Прочитайте чёрный ящик зонда или спутника",
    "Найдите «Магеллан» — корпус вашего корабля",
    "Постройте солнечную панель и генератор O2",
    "Соберите синтезатор",
    "Отремонтируйте корпус: панели обшивки 10/10",
    "Двигатель, авионики, навблок и 40 ед. топлива",
    "Сядьте в кресло пилота и нажмите [E] — старт",
];

pub struct Session {
    pub seed: u64,
    pub terrain: Terrain,
    pub objects: Vec<WorldObj>,
    pub player: PlayerState,
    pub inv: Inventory,
    pub ship: Ship,
    pub hazards: Hazards,
    /// Активная работа синтезатора: (рецепт, осталось секунд).
    pub synth: Option<(usize, f32)>,
    pub time_s: f32,
    pub screen: Screen,
    pub inv_open: bool,
    pub craft_open: bool,
    pub build_open: bool,
    pub pause_open: bool,
    pub reading: Option<usize>,
    pub events: Vec<SEvent>,
    pub prompt: Option<Prompt>,
    pub hold: Option<HoldState>,
    pub build_mode: Option<BuildingKind>,
    pub build_ghost: V2,
    pub build_valid: bool,
    pub bonus_solar_plus: bool,
    pub bonus_meteor: bool,
    pub bonus_markers: bool,
    pub bonus_navhint: bool,
    pub objective_idx: usize,
    pub capsule_visited: bool,
    pub ship_seen: bool,
    pub night_warned: bool,
    pub mined_total: u32,
    pub boxes_read: u32,
    pub deaths: u32,
    pub next_building_id: u32,
    pub capsule_pos: V2,
    pub hull_pos: V2,
    pub input: InputState,
    pub sleeping: bool,
    /// Причина последней смерти — показывается на экране Dead.
    pub death_cause: String,
    pub marker_cache: Vec<Marker>,
    pub target_id: Option<u32>,
    pub wall_msg_cd: f32,
    pub shake: f32,
    /// Взятые стартовые наборы: [верстак, генератор O2, солнечная панель, аккумулятор].
    pub kits: [bool; 4],
    /// Открыто окно настроек (вместо паузы).
    pub settings_open: bool,
    /// Открыта карта [M] (транзиентно, в сейв не пишется).
    pub map_open: bool,
    /// Индекс dev-телепорта (F6), транзиентно.
    pub dev_tp: u8,
}

impl Session {
    pub fn new(seed: u64) -> Session {
        let GeneratedWorld { terrain, objects } = gen::generate(seed);
        let capsule = objects
            .iter()
            .find(|o| matches!(o.kind, ObjKind::Capsule))
            .map(|o| o.pos)
            .unwrap_or(V2 { x: 100.0, z: 0.0 });
        let hull = objects
            .iter()
            .find(|o| matches!(o.kind, ObjKind::ShipHull))
            .map(|o| o.pos)
            .unwrap_or(V2 { x: -1000.0, z: 0.0 });
        let spawn = V2 {
            x: capsule.x + 4.0,
            z: capsule.z + 3.0,
        };
        let mut player = PlayerState {
            pos: V3 {
                x: spawn.x,
                y: terrain.height(spawn.x, spawn.z),
                z: spawn.z,
            },
            vel: V3::default(),
            yaw: 0.0,
            pitch: 0.0,
            on_ground: true,
            tools: [false; 3],
            stats: Stats::default(),
        };
        // Взгляд направлен на капсулу: forward = (-sin yaw, -cos yaw)
        player.yaw = (spawn.x - capsule.x).atan2(spawn.z - capsule.z);
        // Dev-аргументы: --pos X Z — телепорт при старте (тесты сцены)
        if let Some((x, z)) = dev_args().0 {
            player.pos = V3 {
                x,
                y: terrain.height(x, z) + 2.0,
                z,
            };
        }
        let mut s = Session {
            death_cause: "Причина неизвестна".to_string(),
            seed,
            terrain,
            objects,
            player,
            inv: Inventory::default(),
            ship: Ship::default(),
            hazards: Hazards::new(dev_args().1.unwrap_or(START_TIME)),
            synth: None,
            time_s: dev_args().1.unwrap_or(START_TIME),
            screen: Screen::Intro { t: 0.0 },
            inv_open: false,
            craft_open: false,
            build_open: false,
            pause_open: false,
            reading: None,
            events: Vec::new(),
            prompt: None,
            hold: None,
            build_mode: None,
            build_ghost: V2::default(),
            build_valid: false,
            bonus_solar_plus: false,
            bonus_meteor: false,
            bonus_markers: false,
            bonus_navhint: false,
            objective_idx: 0,
            capsule_visited: false,
            ship_seen: false,
            night_warned: false,
            mined_total: 0,
            boxes_read: 0,
            deaths: 0,
            next_building_id: 1000,
            capsule_pos: capsule,
            hull_pos: hull,
            input: InputState {
                cam_fwd: V3::new(0.0, 0.0, -1.0),
                ..Default::default()
            },
            sleeping: false,
            marker_cache: Vec::new(),
            target_id: None,
            wall_msg_cd: 0.0,
            shake: 0.0,
            kits: [false; 4],
            settings_open: false,
            map_open: false,
            dev_tp: 0,
        };
        s.hazards.rng = rng::Rng::new(seed ^ 0x0D00_0000_0000_00F1);
        s
    }

    // ---------- Время и небо ----------

    pub fn hour(&self) -> f32 {
        (self.time_s / SEC_PER_HOUR) % 24.0
    }

    pub fn day_num(&self) -> u32 {
        (self.time_s / DAY_REAL) as u32 + 1
    }

    pub fn temp(&self) -> f32 {
        temp_at_hour(self.hour())
    }

    pub fn eye_pos(&self) -> V3 {
        V3 {
            x: self.player.pos.x,
            y: self.player.pos.y + 1.65,
            z: self.player.pos.z,
        }
    }

    fn cam_fwd_safe(&self) -> V3 {
        let f = self.input.cam_fwd;
        if f.dot(f) < 0.25 {
            V3::new(0.0, 0.0, -1.0)
        } else {
            f.norm()
        }
    }

    /// Направление на солнце (нормализовано).
    pub fn sun_dir(&self) -> V3 {
        let h = self.hour();
        let frac = (self.time_s / DAY_REAL).fract();
        let az = frac * std::f32::consts::TAU;
        let elev = if (6.0..19.0).contains(&h) {
            // Солнце не опускается ниже 28°: без длинных теней и полос-артефактов на дне.
            ((h - 6.0) / 13.0 * std::f32::consts::PI).sin() * 42.0 + 28.0
        } else {
            -35.0
        };
        let (se, ce) = (elev.to_radians().sin(), elev.to_radians().cos());
        V3::new(az.cos() * ce, se, az.sin() * ce).norm()
    }

    /// Направление на планету Ардан: огромный диск ≈48°, «висит» низко над
    /// горизонтом — вид сбоку, как 4546C в Subnautica. Нижний край уходит за
    /// горизонт: планета частично «села», но всегда видна.
    pub fn planet_dir(&self) -> V3 {
        let frac = (self.time_s / DAY_REAL).fract();
        let az = self.terrain.planet_az;
        let elev_deg = 19.0 + 5.0 * (frac * std::f32::consts::TAU + 1.26).sin();
        let (se, ce) = (elev_deg.to_radians().sin(), elev_deg.to_radians().cos());
        V3::new(az.cos() * ce, se, az.sin() * ce).norm()
    }

    pub fn compass(&self) -> &'static str {
        let fwd_x = -self.player.yaw.sin();
        let fwd_z = -self.player.yaw.cos();
        let deg = fwd_x.atan2(-fwd_z).to_degrees();
        let deg = if deg < 0.0 { deg + 360.0 } else { deg };
        match deg {
            d if d < 22.5 || d >= 337.5 => "С",
            d if d < 67.5 => "СВ",
            d if d < 112.5 => "В",
            d if d < 157.5 => "ЮВ",
            d if d < 202.5 => "Ю",
            d if d < 247.5 => "ЮЗ",
            d if d < 292.5 => "З",
            _ => "СЗ",
        }
    }

    // ---------- Главный тик ----------

    pub fn tick(&mut self, dt: f32) {
        let dt = dt.min(0.1);
        self.shake = (self.shake - dt * 2.0).max(0.0);
        match self.screen {
            Screen::Menu => {}
            Screen::Intro { mut t } => {
                t += dt;
                if t >= INTRO_LEN {
                    self.screen = Screen::Play;
                    self.events.push(SEvent::Toast(
                        "День 1, 07:12. Вы живы. Капсула «Феникс» подаёт O2.".into(),
                    ));
                } else {
                    self.screen = Screen::Intro { t };
                }
            }
            Screen::Play => {
                if self.reading.is_some()
                    || self.pause_open
                    || self.inv_open
                    || self.craft_open
                    || self.build_open
                    || self.map_open
                {
                    return; // меню и карта замораживают мир
                }
                self.tick_play(dt);
            }
            Screen::Dead { mut t } => {
                t += dt;
                self.screen = Screen::Dead { t };
            }
            Screen::Launch { mut t } => {
                t += dt;
                if t >= LAUNCH_LEN {
                    self.screen = Screen::Win { t: 0.0 };
                    self.events.push(SEvent::WinShow);
                } else {
                    self.screen = Screen::Launch { t };
                }
            }
            Screen::Win { mut t } => {
                t += dt;
                self.screen = Screen::Win { t };
            }
        }
    }

    fn tick_play(&mut self, dt: f32) {
        self.time_s += dt;
        self.wall_msg_cd = (self.wall_msg_cd - dt).max(0.0);

        let mut ev = std::mem::take(&mut self.events);
        let impacts = self
            .hazards
            .tick(dt, self.time_s, self.player.pos.xz(), self.sleeping, &mut ev);
        self.events = ev;
        let storm = self.hazards.storm_active();
        for im in impacts {
            self.apply_impact(&im);
        }

        let power = self.current_power();
        let zones = self.zones(&power);
        let temp = self.temp();

        if !self.sleeping {
            self.tick_movement(dt, storm);
        }

        let alive = tick_stats(
            &mut self.player.stats,
            dt / 60.0,
            &zones,
            storm,
            self.sleeping,
            temp,
        );
        if !alive {
            self.die();
            return;
        }

        // Синтезатор
        if let Some((idx, rem)) = self.synth.as_mut() {
            if power.synth_on {
                *rem -= dt;
                if *rem <= 0.0 {
                    let idx = *idx;
                    self.synth = None;
                    if let Some(rec) = RECIPES.get(idx) {
                        match rec.out {
                            RecipeOut::Items(k, n) => {
                                self.inv.add(k, n);
                                self.events.push(SEvent::Toast(format!(
                                    "Синтезатор: готово — {} ×{}",
                                    k.name_ru(),
                                    n
                                )));
                            }
                            RecipeOut::Tool(t) => {
                                self.player.tools[t.idx()] = true;
                                self.events
                                    .push(SEvent::Toast(format!("Синтезатор: готово — {}", t.name_ru())));
                            }
                        }
                    }
                    self.events.push(SEvent::Sound(Snd::Craft));
                }
            }
        }

        if !self.sleeping {
            self.update_interaction(dt);
            if self.build_mode.is_some() {
                self.update_build_ghost();
            }
        } else {
            self.prompt = None;
            self.hold = None;
        }

        // Флаги посещения
        let p = self.player.pos.xz();
        if p.dist(&self.capsule_pos) < 12.0 {
            self.capsule_visited = true;
        }
        if p.dist(&self.hull_pos) < 20.0 {
            self.ship_seen = true;
        }

        // Подсказка про ночь
        if !self.night_warned && (18.2..19.0).contains(&self.hour()) {
            self.night_warned = true;
            self.events.push(SEvent::Warning(
                "Закат. Ночью до −96 °C: капсула даёт тепло и O2.".into(),
            ));
        }

        self.update_objective();
        let m = self.compute_markers();
        self.marker_cache = m;
    }

    fn die(&mut self) {
        self.deaths += 1;
        self.death_cause = if self.player.stats.o2 <= 0.5 {
            "Асфиксия: кислород достиг нуля".to_string()
        } else if self.player.stats.hp <= 0.5 {
            "Множественные травмы: удары и падения".to_string()
        } else if self.temp() < -55.0 {
            "Переохлаждение: скафандр не выдержал ночи".to_string()
        } else {
            "Критический отказ систем жизнеобеспечения".to_string()
        };
        self.screen = Screen::Dead { t: 0.0 };
        self.prompt = None;
        self.hold = None;
        self.build_mode = None;
        self.inv_open = false;
        self.craft_open = false;
        self.build_open = false;
        self.pause_open = false;
        self.reading = None;
        self.events.push(SEvent::Sound(Snd::Damage));
        self.events.push(SEvent::Death);
    }

    pub fn respawn_confirm(&mut self) {
        self.inv.apply_death_loss();
        let spawn = V2 {
            x: self.capsule_pos.x + 3.0,
            z: self.capsule_pos.z + 2.0,
        };
        self.player.pos = V3 {
            x: spawn.x,
            y: self.terrain.height(spawn.x, spawn.z),
            z: spawn.z,
        };
        self.player.vel = V3::default();
        self.player.stats = Stats {
            o2: 70.0,
            water: 60.0,
            food: 55.0,
            hp: 100.0,
            battery: 60.0,
        };
        self.screen = Screen::Play;
        self.events.push(SEvent::Sound(Snd::Refill));
        self.events.push(SEvent::Toast(
            "Вы очнулись у капсулы. Часть ресурсов потеряна.".into(),
        ));
    }

    fn apply_impact(&mut self, im: &hazards::Impact) {
        let p = self.player.pos.xz();
        let d = p.dist(&V2 { x: im.x, z: im.z });
        if d < im.radius {
            let f = 1.0 - d / im.radius;
            let dmg = im.damage * f;
            if dmg > 0.5 && !self.sleeping {
                self.player.stats.hp -= dmg;
                self.shake = (self.shake + 1.4 * f).min(1.5);
                self.events.push(SEvent::Sound(Snd::Thud));
                self.events.push(SEvent::Sound(Snd::Boom));
                self.events.push(SEvent::Toast("Вас задело ударной волной!".into()));
            }
        }
        // Постройки в радиусе 7 м получают повреждение
        let mut destroyed = Vec::new();
        for obj in self.objects.iter_mut() {
            if obj.is_building() && obj.hp > 0.0 && obj.pos.dist(&V2 { x: im.x, z: im.z }) < 7.0 {
                obj.hp -= 1.0;
                if obj.hp <= 0.0 {
                    if let Some(b) = obj.building_kind() {
                        destroyed.push(b.name_ru().to_string());
                    }
                }
            }
        }
        for name in destroyed {
            self.events.push(SEvent::Toast(format!("Постройка разрушена: {name}!")));
        }
        self.events.push(SEvent::Impact {
            x: im.x,
            z: im.z,
            power: 1.0,
        });
        if d < 220.0 {
            self.shake = (self.shake + 0.25 * (1.0 - d / 220.0)).min(1.5);
        }
    }

    // ---------- Физика игрока ----------

    fn tick_movement(&mut self, dt: f32, storm: bool) {
        let input = self.input;
        let mut mv = input.move_v;
        if mv.len() > 1.0 {
            mv = mv.norm();
        }
        let speed_base = if input.run { 5.2 } else { 3.0 };
        // Глубокий мороз ночью замедляет шаг (вязкий реголит, загустевшие шарниры)
        let cold = self.temp() < -80.0 && self.player.pos.xz().dist(&self.capsule_pos) > 15.0;
        let speed = speed_base * if storm { 0.65 } else { 1.0 } * if cold { 0.85 } else { 1.0 };

        let yaw = self.player.yaw;
        let fwd = V2 {
            x: -yaw.sin(),
            z: -yaw.cos(),
        };
        let right = V2 {
            x: yaw.cos(),
            z: -yaw.sin(),
        };
        let mut wish = right * mv.x + fwd * mv.z;
        let wl = wish.len();
        if wl > 1e-4 {
            wish = wish * (speed / wl);
        }

        let pos = V2 {
            x: self.player.pos.x,
            z: self.player.pos.z,
        };
        let slope = self.terrain.slope(pos.x, pos.z);
        let grad = self.terrain.grad(pos.x, pos.z);
        let gnorm = grad.norm();

        // На слишком крутом склоне подъём невозможен
        if self.player.on_ground && slope > 0.62 {
            let up = wish.dot(gnorm);
            if up > 0.0 {
                wish = wish - gnorm * up;
            }
        }

        let ctrl = if self.player.on_ground { 10.0 } else { 2.5 };
        let k = 1.0 - (-ctrl * dt).exp();
        self.player.vel.x += (wish.x - self.player.vel.x) * k;
        self.player.vel.z += (wish.z - self.player.vel.z) * k;
        self.player.vel.y -= G * dt;

        // Сползание со стен кратера
        if self.player.on_ground && slope > 0.62 {
            self.player.vel.x -= gnorm.x * 9.0 * dt;
            self.player.vel.z -= gnorm.z * 9.0 * dt;
        }

        if self.player.on_ground && input.jump {
            self.player.vel.y = 3.4;
            self.player.on_ground = false;
        }

        self.player.pos.x += self.player.vel.x * dt;
        self.player.pos.y += self.player.vel.y * dt;
        self.player.pos.z += self.player.vel.z * dt;

        // Коллизии: капсула, обломки и крупные камни — цилиндры
        let cols = self.near_colliders();
        self.push_out_colliders(&cols);

        // Граница зоны: стены слишком крутые, с них скатывает
        let np = V2 {
            x: self.player.pos.x,
            z: self.player.pos.z,
        };
        let r = np.len();
        let bound = self.terrain.floor_r + self.terrain.wall_w * 0.85;
        if r > bound {
            let n = np.norm();
            self.player.pos.x = n.x * bound;
            self.player.pos.z = n.z * bound;
            let vr = self.player.vel.x * n.x + self.player.vel.z * n.z;
            if vr > 0.0 {
                self.player.vel.x -= n.x * vr;
                self.player.vel.z -= n.z * vr;
            }
            if self.wall_msg_cd <= 0.0 {
                self.wall_msg_cd = 8.0;
                self.events.push(SEvent::Toast(
                    "Склон слишком крутой — вы скатываетесь вниз.".into(),
                ));
            }
        }

        let ground = self.ground_height(&cols);
        if self.player.pos.y <= ground {
            self.player.pos.y = ground;
            if self.player.vel.y < 0.0 {
                self.player.vel.y = 0.0;
            }
            self.player.on_ground = true;
        } else {
            self.player.on_ground = self.player.pos.y - ground < 0.12;
        }
    }

    /// Цилиндрические коллайдеры рядом с игроком: капсула, обломки, крупные камни.
    /// Возвращает (x, z, радиус, базовая высота, высота).
    fn near_colliders(&self) -> Vec<(f32, f32, f32, f32, f32)> {
        let mut out = Vec::new();
        for o in &self.objects {
            // Арка: коллайдеры у двух опор (каждая на своей высоте), пролёт свободен
            if let ObjKind::Arch { span } = &o.kind {
                let (ax, az) = (o.rot.cos(), -o.rot.sin());
                for sgn in [-1.0f32, 1.0] {
                    let lx = o.pos.x + ax * span * 0.5 * sgn;
                    let lz = o.pos.z + az * span * 0.5 * sgn;
                    if (V2 { x: lx, z: lz }).dist(&self.player.pos.xz()) > 10.0 {
                        continue;
                    }
                    let base = self.terrain.height(lx, lz);
                    out.push((lx, lz, 2.2, base, span * 0.4 + 7.0));
                }
                continue;
            }
            let (r, h) = match &o.kind {
                ObjKind::Capsule => (2.7, 5.5),
                ObjKind::Debris { .. } => {
                    if o.looted {
                        continue;
                    }
                    (0.9, 1.1)
                }
                ObjKind::Rock { size } => {
                    // коллизии у всех камней: и мелкие валуны уже не проходимы
                    (size * 0.85, size * 1.05)
                }
                _ => continue,
            };
            if o.pos.dist(&self.player.pos.xz()) > r + 6.0 {
                continue;
            }
            let base = self.terrain.height(o.pos.x, o.pos.z);
            out.push((o.pos.x, o.pos.z, r, base, h));
        }
        out
    }

    /// Горизонтальное выталкивание игрока из цилиндров-коллайдеров.
    fn push_out_colliders(&mut self, cols: &[(f32, f32, f32, f32, f32)]) {
        for &(cx, cz, r, base, h) in cols {
            let dx = self.player.pos.x - cx;
            let dz = self.player.pos.z - cz;
            let d2 = dx * dx + dz * dz;
            let rr = r + 0.45;
            if d2 >= rr * rr {
                continue;
            }
            let top = base + h;
            if self.player.pos.y >= top - 0.45 {
                continue; // игрок выше объекта — не мешаем
            }
            let d = d2.sqrt().max(1e-4);
            let push = rr - d;
            self.player.pos.x += dx / d * push;
            self.player.pos.z += dz / d * push;
            let vr = self.player.vel.x * (dx / d) + self.player.vel.z * (dz / d);
            if vr < 0.0 {
                self.player.vel.x -= (dx / d) * vr;
                self.player.vel.z -= (dz / d) * vr;
            }
        }
    }

    /// Опорная высота: рельеф или крыша коллайдера, если игрок стоит сверху.
    fn ground_height(&self, cols: &[(f32, f32, f32, f32, f32)]) -> f32 {
        let mut g = self.terrain.height(self.player.pos.x, self.player.pos.z);
        for &(cx, cz, r, base, h) in cols {
            let dx = self.player.pos.x - cx;
            let dz = self.player.pos.z - cz;
            if dx * dx + dz * dz < r * r * 0.81 {
                let top = base + h;
                if self.player.pos.y >= top - 0.45 && top > g {
                    g = top;
                }
            }
        }
        g
    }

    // ---------- Энергосеть и зоны ----------

    pub fn current_power(&self) -> Power {
        let mut solars = 0usize;
        let mut o2gens = 0usize;
        let mut synths = 0usize;
        let mut batteries = 0usize;
        for obj in &self.objects {
            if !obj.is_building() || obj.hp <= 0.0 {
                continue;
            }
            match obj.building_kind() {
                Some(BuildingKind::SolarPanel) => solars += 1,
                Some(BuildingKind::O2Generator) => o2gens += 1,
                Some(BuildingKind::Synthesizer) => synths += 1,
                Some(BuildingKind::Battery) => batteries += 1,
                _ => {}
            }
        }
        // Затмение Ардана: солнечный поток падает до ~5% в центре окна
        let sun = sun_factor(self.hour()) * eclipse_factor(self.hour());
        let storm_f = if self.hazards.storm_active() { 0.25 } else { 1.0 };
        let panel_kw = 10.0 * if self.bonus_solar_plus { 1.25 } else { 1.0 };
        let mut solar_kw = solars as f32 * panel_kw * sun * storm_f;
        // Аккумулятор: буфер, питающий сеть после заката (4 кВт на блок)
        let reserve = batteries as f32 * 4.0 * (1.0 - sun);
        solar_kw += reserve.min(16.0);
        let demand_o2 = o2gens as f32 * 3.0;
        let o2_on = if solar_kw + 0.001 >= demand_o2 {
            o2gens
        } else {
            (solar_kw / 3.0).floor() as usize
        };
        let leftover = solar_kw - o2_on as f32 * 3.0;
        let synth_on = synths > 0 && self.synth.is_some() && leftover >= 6.0;
        Power {
            solar_kw,
            o2_on,
            o2_total: o2gens,
            synth_on,
            synth_total: synths,
        }
    }

    fn zones(&self, power: &Power) -> Zones {
        let mut z = Zones::default();
        let p = self.player.pos.xz();
        z.capsule = p.dist(&self.capsule_pos) < 9.0;
        if z.capsule {
            z.warm = true;
            z.charge = true;
        }
        let mut powered = 0usize;
        let mut any_building_near = false;
        for obj in &self.objects {
            if !obj.is_building() || obj.hp <= 0.0 {
                continue;
            }
            if p.dist(&obj.pos) < 13.0 {
                any_building_near = true;
            }
            if let Some(BuildingKind::O2Generator) = obj.building_kind() {
                if powered < power.o2_on && p.dist(&obj.pos) < 13.0 {
                    z.o2 = true;
                    z.warm = true;
                }
                powered += 1;
            }
        }
        if power.solar_kw > 1.0 && any_building_near {
            z.charge = true;
        }
        z
    }

    pub fn has_building(&self, kind: BuildingKind) -> bool {
        self.objects
            .iter()
            .any(|o| o.is_building() && o.hp > 0.0 && o.building_kind() == Some(kind))
    }

    fn near_station(&self, st: Station) -> bool {
        match st {
            Station::Hands => true,
            Station::Bench => self
                .objects
                .iter()
                .any(|o| o.is_building() && o.hp > 0.0 && o.building_kind() == Some(BuildingKind::Bench) && self.player.pos.xz().dist(&o.pos) < 9.0),
            Station::Synth => self
                .objects
                .iter()
                .any(|o| o.is_building() && o.hp > 0.0 && o.building_kind() == Some(BuildingKind::Synthesizer) && self.player.pos.xz().dist(&o.pos) < 9.0),
        }
    }

    // ---------- Взаимодействия ----------

    fn interactive_now(&self, obj: &WorldObj) -> bool {
        match &obj.kind {
            ObjKind::Rock { .. } | ObjKind::Arch { .. } | ObjKind::Building { .. } => false,
            ObjKind::Debris { .. } => !obj.looted,
            ObjKind::Mineral { .. } => obj.amount >= 1.0,
            _ => true,
        }
    }

    fn find_target(&self) -> Option<u32> {
        let eye = self.eye_pos();
        let fwd = self.cam_fwd_safe();
        let p = self.player.pos.xz();
        let mut best: Option<(u32, f32)> = None;
        for obj in &self.objects {
            if !self.interactive_now(obj) {
                continue;
            }
            let d = p.dist(&obj.pos);
            if d > obj.interact_radius() + 2.8 {
                continue;
            }
            let center = V3 {
                x: obj.pos.x,
                y: self.terrain.height(obj.pos.x, obj.pos.z) + 1.0,
                z: obj.pos.z,
            };
            let dir = (center - eye).norm();
            let dot = dir.dot(fwd);
            if dot < 0.5 {
                continue;
            }
            let score = dot - d * 0.02;
            if best.map(|(_, s)| score > s).unwrap_or(true) {
                best = Some((obj.id, score));
            }
        }
        best.map(|(id, _)| id)
    }

    fn obj_info(&self, id: u32) -> Option<(ObjKind, f32, bool, bool, bool)> {
        self.objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| (o.kind.clone(), o.amount, o.looted, o.read, o.taken_nb))
    }

    fn hold_kind_for(
        kind: &ObjKind,
        amount: f32,
        looted: bool,
        read: bool,
        taken_nb: bool,
        tools: &[bool; 3],
    ) -> Option<(HoldKind, f32)> {
        match kind {
            ObjKind::Debris { .. } if !looted => Some((HoldKind::Loot, 0.6)),
            ObjKind::Mineral { m } => mineral_gather(*m, tools)
                .filter(|_| amount >= 1.0)
                .map(|(_, t, _)| (HoldKind::Mine, t)),
            ObjKind::Probe { .. } if read && amount >= 1.0 => Some((HoldKind::Loot, 2.2)),
            ObjKind::Satellite { navblock, .. } if read && *navblock && !taken_nb => None,
            ObjKind::Satellite { .. } if read && amount >= 1.0 => Some((HoldKind::Loot, 2.6)),
            _ => None,
        }
    }

    /// Удержание для установки узлов корабля доступно? (секции корабля — всегда)
    fn install_hold_available(kind: &ObjKind, _read: bool, _amount: f32, _taken_nb: bool) -> bool {
        matches!(
            kind,
            ObjKind::ShipHull | ObjKind::ShipEngine | ObjKind::ShipCockpit | ObjKind::ShipTank
        )
    }

    /// (вид удержания, длительность) для секций корабля по текущим ресурсам.
    fn install_hold_kind(kind: &ObjKind, ship: &Ship, inv: &Inventory) -> Option<(HoldKind, f32)> {
        match kind {
            ObjKind::ShipHull if !ship.hull_done() && inv.count(ItemKind::HullPanel) > 0 => {
                Some((HoldKind::InstallHull, 2.5))
            }
            ObjKind::ShipEngine if !ship.engine && inv.count(ItemKind::EngineKit) > 0 => {
                Some((HoldKind::InstallEngine, 4.0))
            }
            ObjKind::ShipCockpit if !ship.avionics && inv.count(ItemKind::AvionicsUnit) > 0 => {
                Some((HoldKind::InstallAvionics, 4.0))
            }
            ObjKind::ShipCockpit if ship.avionics && !ship.nav && inv.count(ItemKind::NavBlock) > 0 => {
                Some((HoldKind::InstallNav, 3.0))
            }
            ObjKind::ShipTank if !ship.fuel_done() && inv.count(ItemKind::FuelCan) > 0 => {
                Some((HoldKind::InstallFuel, 2.0))
            }
            _ => None,
        }
    }

    fn build_prompt(&self, id: u32) -> Option<Prompt> {
        let (kind, amount, _looted, read, taken_nb) = self.obj_info(id)?;
        let night = self.hour() >= 19.0 || self.hour() < 5.0;
        let pr = |text: String| Prompt {
            text,
            hold_need: 0.0,
            disabled: false,
        };
        let info = |text: String| Prompt {
            text,
            hold_need: 0.0,
            disabled: true,
        };
        let hold = |text: String, need: f32| Prompt {
            text,
            hold_need: need,
            disabled: false,
        };
        Some(match &kind {
            ObjKind::Capsule => {
                if night {
                    pr("[E] Отдых до утра (капсула: O2, тепло, зарядка)".into())
                } else {
                    info("Капсула «Феникс»: O2, тепло и зарядка от РИТЭГ".into())
                }
            }
            ObjKind::Kit { slot } => {
                let s = (*slot as usize).min(3);
                let name = BUILDS
                    .iter()
                    .find(|d| d.kind.kit_slot() == Some(s))
                    .map(|d| d.name)
                    .unwrap_or("узел");
                pr(format!("[E] Взять набор «{}» — установите через [B]", name))
            }
            ObjKind::Debris { item, count } => {
                hold(format!("Разобрать обломки: {} ×{} [E зажать]", item.name_ru(), count), 0.6)
            }
            ObjKind::Mineral { m } => {
                match mineral_gather(*m, &self.player.tools) {
                    None => {
                        let need = match m {
                            MineralType::Silicon | MineralType::Iron => "мультитул",
                            MineralType::Titanium => "кирка",
                            MineralType::Ice => "кирка",
                            MineralType::Tritium => "бур",
                        };
                        info(format!("Жила {}: нужен инструмент — {}", m_name(m), need))
                    }
                    Some((item, t, y)) => hold(
                        format!("Добыча: {} [E зажать] — выйдет ×{}", item.name_ru(), y),
                        t,
                    ),
                }
            }
            ObjKind::Probe { .. } => {
                if !read {
                    pr("[E] Прочитать чёрный ящик".into())
                } else if amount >= 1.0 {
                    hold("Разобрать зонд: электроника + лом [E зажать]".into(), 2.2)
                } else {
                    info("Зонд разобран".into())
                }
            }
            ObjKind::Satellite { variant, navblock } => {
                if !read {
                    pr("[E] Прочитать чёрный ящик".into())
                } else if *navblock && !taken_nb {
                    pr("[E] Извлечь НАВИГАЦИОННЫЙ БЛОК".into())
                } else if amount >= 1.0 {
                    hold("Разобрать спутник: лом + электроника [E зажать]".into(), 2.6)
                } else {
                    let _ = variant;
                    info("Спутник разобран".into())
                }
            }
            ObjKind::ShipHull => {
                if !read {
                    pr("[E] Прочитать бортовой самописец".into())
                } else if self.ship.hull_done() {
                    info("Корпус отремонтирован (10/10 панелей)".into())
                } else if self.inv.count(ItemKind::HullPanel) > 0 {
                    hold(
                        format!(
                            "Замена обшивки: панель {}/{} [E зажать]",
                            self.ship.hull + 1,
                            HULL_NEEDED
                        ),
                        2.5,
                    )
                } else {
                    info(format!(
                        "Корпус: нужно ещё {} корпусных панелей (верстак: 3 лома → панель)",
                        HULL_NEEDED - self.ship.hull
                    ))
                }
            }
            ObjKind::ShipEngine => {
                if self.ship.engine {
                    info("Двигатель исправен".into())
                } else if self.inv.count(ItemKind::EngineKit) > 0 {
                    hold("Установить ремкомплект двигателя [E зажать]".into(), 4.0)
                } else {
                    info("Двигатель: нужен ремкомплект (синтезатор: титан + электроника + Тр-7)".into())
                }
            }
            ObjKind::ShipCockpit => {
                if self.ship.ready() {
                    pr("[E] ЗАПУСК — занять кресло пилота".into())
                } else if !self.ship.avionics {
                    if self.inv.count(ItemKind::AvionicsUnit) > 0 {
                        hold("Установить блок авионики [E зажать]".into(), 4.0)
                    } else {
                        info("Авионика: нужен блок (синтезатор: электроника + Тр-7 + кремний)".into())
                    }
                } else if !self.ship.nav {
                    if self.inv.count(ItemKind::NavBlock) > 0 {
                        hold("Установить навигационный блок [E зажать]".into(), 3.0)
                    } else {
                        info("Навигация: найдите навблок (обломки спутников, см. метку)".into())
                    }
                } else {
                    info("Кабина готова к полёту".into())
                }
            }
            ObjKind::ShipTank => {
                if self.ship.fuel_done() {
                    info(format!("Баки полны: {}/{} ед.", self.ship.fuel, FUEL_NEEDED))
                } else if self.inv.count(ItemKind::FuelCan) > 0 {
                    hold(
                        format!(
                            "Заправка: канистра +20 ед [E зажать] — {}/{}",
                            self.ship.fuel,
                            FUEL_NEEDED
                        ),
                        2.0,
                    )
                } else {
                    info(format!(
                        "Топливо: нужно ещё {} ед. (канистры: синтезатор изо льда, обломки)",
                        FUEL_NEEDED - self.ship.fuel
                    ))
                }
            }
            _ => return None,
        })
    }

    fn update_interaction(&mut self, dt: f32) {
        let target = self.find_target();
        self.target_id = target;
        let mut prompt = target.and_then(|id| self.build_prompt(id));

        // Удержание
        let holding = self.input.hold_e;
        let holdable = prompt
            .as_ref()
            .filter(|p| p.hold_need > 0.0)
            .map(|p| p.hold_need);
        if let (Some(id), Some(need)) = (target, holdable) {
            let info = self.obj_info(id);
            let hk = info.and_then(|(kind, amount, looted, read, taken_nb)| {
                if Self::install_hold_available(&kind, read, amount, taken_nb) {
                    Self::install_hold_kind(&kind, &self.ship, &self.inv)
                } else {
                    Self::hold_kind_for(&kind, amount, looted, read, taken_nb, &self.player.tools)
                }
            });
            if let Some(hk) = hk {
                if holding {
                    let same = self
                        .hold
                        .as_ref()
                        .map(|h| h.id == id && h.kind == hk.0)
                        .unwrap_or(false);
                    if !same {
                        self.hold = Some(HoldState {
                            id,
                            kind: hk.0,
                            t: 0.0,
                            need,
                        });
                    }
                    if let Some(h) = self.hold.as_mut() {
                        h.need = need;
                        h.t += dt;
                    }
                    let done = self.hold.as_ref().map(|h| h.t >= h.need).unwrap_or(false);
                    if done {
                        self.complete_hold();
                    }
                } else {
                    self.hold = None;
                }
            } else {
                self.hold = None;
            }
        } else {
            self.hold = None;
        }

        // Прогресс удержания в подсказке
        if let (Some(h), Some(p)) = (self.hold.as_ref(), prompt.as_mut()) {
            if self.target_id == Some(h.id) && p.hold_need > 0.0 {
                p.hold_need = h.need;
            }
        }
        self.prompt = prompt;
    }

    fn complete_hold(&mut self) {
        let Some(h) = self.hold.take() else { return };
        let Some(i) = self.objects.iter().position(|o| o.id == h.id) else { return };
        let kind = self.objects[i].kind.clone();
        match h.kind {
            HoldKind::Loot => {
                match kind {
                    ObjKind::Debris { item, count } => {
                        self.objects[i].looted = true;
                        self.inv.add(item, count);
                        self.mined_total += count as u32;
                        self.events.push(SEvent::Toast(format!(
                            "Собрано: {} ×{}",
                            item.name_ru(),
                            count
                        )));
                        self.events.push(SEvent::Sound(Snd::Pickup));
                    }
                    ObjKind::Probe { .. } => {
                        self.objects[i].amount -= 1.0;
                        self.inv.add(ItemKind::Electronics, 1);
                        self.inv.add(ItemKind::Scrap, 1);
                        self.mined_total += 2;
                        // Редкий бонус: целая плата в блоке зонда (25%)
                        if self.hazards.rng.range(0.0, 1.0) < 0.25 {
                            self.inv.add(ItemKind::Electronics, 1);
                            self.mined_total += 1;
                            self.events.push(SEvent::Toast(
                                "В блоке зонда оказалась целая плата: +1 электроника".into(),
                            ));
                        }
                        let bonus = match self.objects[i].id % 3 {
                            0 => Some(ItemKind::WaterPack),
                            1 => Some(ItemKind::Ration),
                            _ => Some(ItemKind::O2Balloon),
                        };
                        if let Some(b) = bonus {
                            self.inv.add(b, 1);
                        }
                        self.events
                            .push(SEvent::Toast("Зонд разобран: электроника, лом, припасы".into()));
                        self.events.push(SEvent::Sound(Snd::Pickup));
                    }
                    ObjKind::Satellite { navblock, .. } => {
                        self.objects[i].amount -= 1.0;
                        self.inv.add(ItemKind::Scrap, 2);
                        self.inv.add(ItemKind::Electronics, 1);
                        self.mined_total += 3;
                        let mut msg = "Спутник разобран: лом ×2, электроника".to_string();
                        if navblock && !self.objects[i].taken_nb {
                            self.objects[i].taken_nb = true;
                            self.inv.add(ItemKind::NavBlock, 1);
                            msg = "Извлечён НАВИГАЦИОННЫЙ БЛОК! Лом ×2, электроника".to_string();
                        }
                        self.events.push(SEvent::Toast(msg));
                        self.events.push(SEvent::Sound(Snd::Pickup));
                    }
                    _ => {}
                }
            }
            HoldKind::Mine => {
                if let ObjKind::Mineral { m } = kind {
                    if let Some((item, _, y)) = mineral_gather(m, &self.player.tools) {
                        if self.objects[i].amount >= 1.0 {
                            self.objects[i].amount -= 1.0;
                            self.inv.add(item, y);
                            self.mined_total += y as u32;
                            self.events
                                .push(SEvent::Toast(format!("+{} {}", y, item.name_ru())));
                            self.events.push(SEvent::Sound(Snd::MineHit));
                            if self.objects[i].amount < 1.0 {
                                self.events
                                    .push(SEvent::Toast("Жила выработана полностью.".into()));
                            }
                        }
                    }
                }
            }
            HoldKind::InstallHull => {
                if self.inv.remove(ItemKind::HullPanel, 1) {
                    self.ship.hull = (self.ship.hull + 1).min(HULL_NEEDED);
                    self.events.push(SEvent::Toast(format!(
                        "Обшивка: {}/{} панелей",
                        self.ship.hull, HULL_NEEDED
                    )));
                    self.events.push(SEvent::Sound(Snd::Craft));
                }
            }
            HoldKind::InstallEngine => {
                if self.inv.remove(ItemKind::EngineKit, 1) && !self.ship.engine {
                    self.ship.engine = true;
                    self.events.push(SEvent::Toast("Двигатель отремонтирован!".into()));
                    self.events.push(SEvent::Sound(Snd::Craft));
                }
            }
            HoldKind::InstallAvionics => {
                if self.inv.remove(ItemKind::AvionicsUnit, 1) && !self.ship.avionics {
                    self.ship.avionics = true;
                    self.events.push(SEvent::Toast("Авионика установлена!".into()));
                    self.events.push(SEvent::Sound(Snd::Craft));
                }
            }
            HoldKind::InstallNav => {
                if self.inv.remove(ItemKind::NavBlock, 1) && !self.ship.nav {
                    self.ship.nav = true;
                    self.events.push(SEvent::Toast("Навигационный блок установлен!".into()));
                    self.events.push(SEvent::Sound(Snd::Craft));
                }
            }
            HoldKind::InstallFuel => {
                if self.inv.remove(ItemKind::FuelCan, 1) {
                    self.ship.fuel = (self.ship.fuel + 20).min(FUEL_NEEDED);
                    self.events.push(SEvent::Toast(format!(
                        "Топливо: {}/{} ед.",
                        self.ship.fuel, FUEL_NEEDED
                    )));
                    self.events.push(SEvent::Sound(Snd::Refill));
                }
            }
        }
    }

    pub fn on_press_e(&mut self) {
        if self.reading.is_some() {
            return;
        }
        if self.build_mode.is_some() {
            self.try_place_building();
            return;
        }
        let Some(id) = self.target_id else { return };
        let Some((kind, _amount, _looted, read, taken_nb)) = self.obj_info(id) else {
            return;
        };
        match kind {
            ObjKind::Capsule => {
                let night = self.hour() >= 19.0 || self.hour() < 5.0;
                if night {
                    self.sleep_now();
                }
            }
            ObjKind::Kit { slot } => {
                let s = (slot as usize).min(3);
                if let Some(i) = self.objects.iter().position(|o| o.id == id) {
                    self.objects[i].looted = true;
                }
                self.kits[s] = true;
                let name = BUILDS
                    .iter()
                    .find(|d| d.kind.kit_slot() == Some(s))
                    .map(|d| d.name)
                    .unwrap_or("узел");
                self.events
                    .push(SEvent::Toast(format!("Набор «{}» упакован. Меню [B] → выбрать → [E] на ровном месте.", name)));
                self.events.push(SEvent::Sound(Snd::Pickup));
            }
            ObjKind::Probe { lore } if !read => self.open_lore(lore, Some(id)),
            ObjKind::Satellite { variant, navblock } if !read => {
                let _ = navblock;
                self.open_lore(5 + variant as usize, Some(id));
            }
            ObjKind::Satellite { navblock, .. } if read && navblock && !taken_nb => {
                if let Some(i) = self.objects.iter().position(|o| o.id == id) {
                    self.objects[i].taken_nb = true;
                }
                self.inv.add(ItemKind::NavBlock, 1);
                self.events
                    .push(SEvent::Toast("Извлечён НАВИГАЦИОННЫЙ БЛОК!".into()));
                self.events.push(SEvent::Sound(Snd::Pickup));
            }
            ObjKind::ShipHull if !read => self.open_lore(7, Some(id)),
            ObjKind::ShipCockpit if self.ship.ready() => {
                self.screen = Screen::Launch { t: 0.0 };
                self.prompt = None;
                self.hold = None;
                self.events.push(SEvent::Sound(Snd::Launch));
                self.events.push(SEvent::LaunchGo);
            }
            _ => {}
        }
    }

    fn open_lore(&mut self, idx: usize, obj_id: Option<u32>) {
        if idx >= LORE.len() {
            return;
        }
        if let Some(id) = obj_id {
            if let Some(i) = self.objects.iter().position(|o| o.id == id) {
                self.objects[i].read = true;
            }
        }
        self.reading = Some(idx);
        self.boxes_read += 1;
        self.events.push(SEvent::Sound(Snd::Read));
        let bonus = LORE[idx].bonus;
        match bonus {
            Bonus::None => {}
            Bonus::MeteorWarn => {
                self.bonus_meteor = true;
                self.hazards.warn_bonus = 30.0;
            }
            Bonus::FieldMarkers => self.bonus_markers = true,
            Bonus::FuelHint => {}
            Bonus::NavHint => self.bonus_navhint = true,
            Bonus::SolarPlus => self.bonus_solar_plus = true,
        }
        if let Some(t) = bonus_toast(bonus) {
            self.events.push(SEvent::Toast(t.to_string()));
        }
        self.events.push(SEvent::LoreOpen(idx));
    }

    pub fn lore_close(&mut self) {
        self.reading = None;
    }

    // ---------- Строительство ----------

    pub fn build_select(&mut self, idx: usize) {
        let Some(def) = BUILDS.get(idx) else { return };
        // Набор из капсулы: постройка бесплатна и без верстака
        let kit = def.kind.kit_slot().map(|s| self.kits[s]).unwrap_or(false);
        if !kit {
            let has_bench = self.has_building(BuildingKind::Bench);
            if !build_unlocked(def.kind, has_bench) {
                self.events
                    .push(SEvent::Toast("Сначала постройте верстак.".into()));
                return;
            }
            if !self.inv.has_all(def.ins) {
                self.events
                    .push(SEvent::Toast("Не хватает ресурсов для постройки.".into()));
                return;
            }
        } else {
            self.events.push(SEvent::Toast(
                "Установка набора: постройка бесплатна.".into(),
            ));
        }
        self.build_open = false;
        self.build_mode = Some(def.kind);
        self.events.push(SEvent::Toast(format!(
            "Строительство: {}. Наведите на ровное место и нажмите [E].",
            def.name
        )));
    }

    pub fn cancel_build(&mut self) {
        self.build_mode = None;
    }

    fn validate_build_pos(&self, p: V2, kind: BuildingKind) -> bool {
        if self.terrain.slope(p.x, p.z) > 0.22 {
            return false;
        }
        if p.len() > self.terrain.floor_r - 110.0 {
            return false;
        }
        let pd = self.player.pos.xz().dist(&p);
        if !(2.5..30.0).contains(&pd) {
            return false;
        }
        let sep = match kind {
            BuildingKind::SolarPanel => 5.0,
            _ => 6.5,
        };
        for o in &self.objects {
            if matches!(o.kind, ObjKind::Rock { .. }) {
                continue;
            }
            if o.pos.dist(&p) < sep {
                return false;
            }
        }
        true
    }

    fn update_build_ghost(&mut self) {
        let eye = self.eye_pos();
        let fwd = self.cam_fwd_safe();
        let mut hit = None;
        let mut t = 1.0f32;
        while t <= 45.0 {
            let p = eye + fwd * t;
            if p.y <= self.terrain.height(p.x, p.z) {
                hit = Some(V2 { x: p.x, z: p.z });
                break;
            }
            t += 0.5;
        }
        let Some(p) = hit else {
            self.build_valid = false;
            self.build_ghost = self.player.pos.xz();
            return;
        };
        let kind = self.build_mode.unwrap_or(BuildingKind::Bench);
        self.build_ghost = p;
        self.build_valid = self.validate_build_pos(p, kind);
    }

    fn try_place_building(&mut self) {
        let Some(kind) = self.build_mode else { return };
        let p = self.build_ghost;
        if !self.build_valid || !self.validate_build_pos(p, kind) {
            self.events
                .push(SEvent::Toast("Здесь строить нельзя: нужен ровный грунт.".into()));
            return;
        }
        let Some(def) = BUILDS.iter().find(|d| d.kind == kind) else { return };
        // Набор из капсулы: бесплатно, расходуем набор вместо ресурсов
        let kit = def.kind.kit_slot().map(|s| self.kits[s]).unwrap_or(false);
        if kit {
            if let Some(ks) = def.kind.kit_slot() {
                self.kits[ks] = false;
            }
            self.events
                .push(SEvent::Toast("Стартовый набор установлен.".into()));
        } else if !self.inv.remove_all(def.ins) {
            self.events
                .push(SEvent::Toast("Не хватает ресурсов для постройки.".into()));
            self.build_mode = None;
            return;
        }
        let id = self.next_building_id;
        self.next_building_id += 1;
        self.objects.push(WorldObj {
            id,
            kind: ObjKind::Building { b: kind },
            pos: p,
            rot: 0.0,
            amount: 0.0,
            looted: false,
            read: false,
            taken_nb: false,
            hp: 2.0,
        });
        self.build_mode = None;
        self.events
            .push(SEvent::Toast(format!("Построено: {}", def.name)));
        self.events.push(SEvent::Sound(Snd::Place));
        self.update_objective();
    }

    // ---------- Крафт и предметы ----------

    pub fn craft(&mut self, idx: usize) {
        let Some(rec) = RECIPES.get(idx) else { return };
        if !self.near_station(rec.station) {
            let st = match rec.station {
                Station::Hands => "",
                Station::Bench => " Нужен верстак рядом.",
                Station::Synth => " Нужен синтезатор рядом.",
            };
            self.events.push(SEvent::Toast(format!(
                "Нет доступа к станции крафта.{st}"
            )));
            return;
        }
        if rec.time > 0.0 {
            if self.synth.is_some() {
                self.events
                    .push(SEvent::Toast("Синтезатор уже работает.".into()));
                return;
            }
            let power = self.current_power();
            if power.solar_kw < 6.0 {
                self.events.push(SEvent::Toast(
                    "Синтезатору нужно питание: солнечные панели и день.".into(),
                ));
                return;
            }
            if !self.inv.remove_all(rec.ins) {
                self.events.push(SEvent::Toast("Не хватает ресурсов.".into()));
                return;
            }
            self.synth = Some((idx, rec.time));
            self.events.push(SEvent::Sound(Snd::Click));
            self.events
                .push(SEvent::Toast(format!("Синтез начат: {}", rec.name)));
        } else {
            if !self.inv.remove_all(rec.ins) {
                self.events.push(SEvent::Toast("Не хватает ресурсов.".into()));
                return;
            }
            match rec.out {
                RecipeOut::Items(k, n) => {
                    self.inv.add(k, n);
                    self.events.push(SEvent::Toast(format!(
                        "Создано: {} ×{}",
                        k.name_ru(),
                        n
                    )));
                }
                RecipeOut::Tool(t) => {
                    self.player.tools[t.idx()] = true;
                    self.events
                        .push(SEvent::Toast(format!("Создано: {}", t.name_ru())));
                }
            }
            self.events.push(SEvent::Sound(Snd::Craft));
        }
        self.update_objective();
    }

    pub fn synth_recipe_idx(&self) -> Option<usize> {
        self.synth.map(|(i, _)| i)
    }

    pub fn synth_remaining(&self) -> Option<f32> {
        self.synth.map(|(_, r)| r)
    }

    pub fn use_item(&mut self, idx: usize) {
        let k = ItemKind::from_idx(idx);
        if self.inv.count(k) == 0 {
            return;
        }
        if let Some((o2, w, f)) = k.use_effect() {
            if self.inv.remove(k, 1) {
                let s = &mut self.player.stats;
                s.o2 = (s.o2 + o2).min(100.0);
                s.water = (s.water + w).min(100.0);
                s.food = (s.food + f).min(100.0);
                self.events.push(SEvent::Toast(format!("Использовано: {}", k.name_ru())));
                self.events.push(SEvent::Sound(Snd::Refill));
            }
        }
    }

    // ---------- Оверлеи ----------

    fn close_all_overlays(&mut self) {
        self.inv_open = false;
        self.craft_open = false;
        self.build_open = false;
        self.pause_open = false;
        self.settings_open = false;
    }

    /// Открыть настройки поверх паузы (кнопка в меню паузы).
    pub fn open_settings(&mut self) {
        self.pause_open = false;
        self.inv_open = false;
        self.craft_open = false;
        self.build_open = false;
        self.settings_open = true;
    }

    pub fn toggle_inventory(&mut self) {
        let was = self.inv_open;
        self.close_all_overlays();
        self.inv_open = !was;
    }

    pub fn toggle_craft(&mut self) {
        let was = self.craft_open;
        self.close_all_overlays();
        self.craft_open = !was;
    }

    pub fn toggle_build(&mut self) {
        let was = self.build_open;
        self.close_all_overlays();
        self.build_open = !was;
    }

    /// Открыть/закрыть карту [M].
    pub fn toggle_map(&mut self) {
        self.map_open = !self.map_open;
        self.events.push(SEvent::Sound(Snd::Click));
    }

    pub fn toggle_pause(&mut self) {
        let was = self.pause_open;
        self.close_all_overlays();
        self.build_mode = None;
        self.pause_open = !was;
    }

    pub fn close_overlays(&mut self) {
        self.close_all_overlays();
        self.build_mode = None;
    }

    // ---------- Сон ----------

    pub fn sleep_now(&mut self) {
        let h = self.hour();
        if !(h >= 19.0 || h < 5.0) {
            self.events
                .push(SEvent::Toast("Спать можно только ночью.".into()));
            return;
        }
        self.sleeping = true;
        let mut guard = 0;
        while guard < 500 {
            guard += 1;
            self.tick_play(2.0);
            let h = self.hour();
            if (6.0..6.6).contains(&h) {
                break;
            }
            if self.hazards.meteor_warning() || self.hazards.meteor_barrage() {
                self.events.push(SEvent::Toast(
                    "Вас разбудила сирена: метеорный поток!".into(),
                ));
                break;
            }
            if !matches!(self.screen, Screen::Play) {
                break;
            }
        }
        self.sleeping = false;
        self.prompt = None;
        self.hold = None;
        if matches!(self.screen, Screen::Play) {
            self.events.push(SEvent::Toast("Утро. Вы выспались в капсуле.".into()));
        }
    }

    // ---------- Цели и маркеры ----------

    fn obj_cond(&self, i: usize) -> bool {
        match i {
            0 => self.capsule_visited,
            1 => self.inv.count(ItemKind::Scrap) >= 6 && self.inv.count(ItemKind::Electronics) >= 2,
            2 => self.player.tools[Tool::Multitool.idx()],
            3 => self.has_building(BuildingKind::Bench),
            4 => self.boxes_read >= 1,
            5 => self.ship_seen,
            6 => {
                self.has_building(BuildingKind::SolarPanel)
                    && self.has_building(BuildingKind::O2Generator)
            }
            7 => self.has_building(BuildingKind::Synthesizer),
            8 => self.ship.hull_done(),
            9 => self.ship.ready(),
            _ => false,
        }
    }

    fn update_objective(&mut self) {
        let mut progressed = false;
        while self.objective_idx < 10 && self.obj_cond(self.objective_idx) {
            self.objective_idx += 1;
            progressed = true;
            self.events.push(SEvent::Sound(Snd::Beep));
        }
        if progressed {
            self.events.push(SEvent::Toast("Задача выполнена!".into()));
        }
    }

    pub fn objective_text(&self) -> &'static str {
        OBJECTIVES[self.objective_idx.min(10)]
    }

    fn compute_markers(&self) -> Vec<Marker> {
        let mut m = Vec::new();
        m.push(Marker {
            pos: self.capsule_pos,
            kind: MarkerKind::Capsule,
            label: "Капсула «Феникс»".into(),
        });
        m.push(Marker {
            pos: self.hull_pos,
            kind: MarkerKind::Ship,
            label: "«Магеллан» — корпус".into(),
        });
        if self.bonus_markers {
            if let Some(t) = self
                .objects
                .iter()
                .find(|o| matches!(o.kind, ObjKind::Mineral { m: MineralType::Titanium } if o.amount >= 1.0))
            {
                m.push(Marker {
                    pos: t.pos,
                    kind: MarkerKind::Field,
                    label: "Титан (метка «Атласа»)".into(),
                });
            }
            if let Some(ic) = self
                .objects
                .iter()
                .find(|o| matches!(o.kind, ObjKind::Mineral { m: MineralType::Ice } if o.amount >= 1.0))
            {
                m.push(Marker {
                    pos: ic.pos,
                    kind: MarkerKind::Field,
                    label: "Лёд (метка «Атласа»)".into(),
                });
            }
        }
        if self.bonus_navhint {
            if let Some(s) = self.objects.iter().find(|o| match &o.kind {
                ObjKind::Satellite { navblock, .. } => *navblock && !o.taken_nb,
                _ => false,
            }) {
                m.push(Marker {
                    pos: s.pos,
                    kind: MarkerKind::Nav,
                    label: "«Витязь-9»: навблок".into(),
                });
            }
        }
        m
    }

    // ---------- Сохранение ----------

    pub fn save_json(&self) -> Result<String, String> {
        let snap = Snapshot {
            version: 1,
            seed: self.seed,
            time_s: self.time_s,
            pos: self.player.pos,
            yaw: self.player.yaw,
            pitch: self.player.pitch,
            on_ground: self.player.on_ground,
            tools: self.player.tools,
            stats: self.player.stats,
            inv: self.inv,
            ship: self.ship,
            hazards: self.hazards.clone(),
            synth: self.synth,
            objs: self
                .objects
                .iter()
                .filter(|o| !o.is_building())
                .map(|o| save::ObjSave {
                    id: o.id,
                    amount: o.amount,
                    looted: o.looted,
                    read: o.read,
                    taken_nb: o.taken_nb,
                    hp: o.hp,
                })
                .collect(),
            buildings: self
                .objects
                .iter()
                .filter_map(|o| {
                    o.building_kind().map(|b| save::BuildingSave {
                        id: o.id,
                        bkind: b,
                        x: o.pos.x,
                        z: o.pos.z,
                        rot: o.rot,
                        hp: o.hp,
                        looted: o.looted,
                    })
                })
                .collect(),
            bonus_solar_plus: self.bonus_solar_plus,
            bonus_meteor: self.bonus_meteor,
            bonus_markers: self.bonus_markers,
            objective_idx: self.objective_idx,
            capsule_visited: self.capsule_visited,
            ship_seen: self.ship_seen,
            night_warned: self.night_warned,
            mined_total: self.mined_total,
            boxes_read: self.boxes_read,
            deaths: self.deaths,
            next_building_id: self.next_building_id,
            kits: self.kits,
        };
        serde_json::to_string(&snap).map_err(|e| format!("Сбой сериализации: {e}"))
    }

    pub fn load_json(json: &str) -> Result<Session, String> {
        save::check_version(json)?;
        let snap: Snapshot =
            serde_json::from_str(json).map_err(|e| format!("Сбой разбора сейва: {e}"))?;
        let mut s = Session::new(snap.seed);
        // Взятые наборы из сейва
        s.kits = snap.kits;
        // Перезаписываем объекты сохранённым состоянием
        for os in &snap.objs {
            if let Some(o) = s.objects.iter_mut().find(|o| o.id == os.id) {
                o.amount = os.amount;
                o.looted = os.looted;
                o.read = os.read;
                o.taken_nb = os.taken_nb;
                o.hp = os.hp;
            }
        }
        for b in &snap.buildings {
            s.objects.push(WorldObj {
                id: b.id,
                kind: ObjKind::Building { b: b.bkind },
                pos: V2 { x: b.x, z: b.z },
                rot: b.rot,
                amount: 0.0,
                looted: b.looted,
                read: false,
                taken_nb: false,
                hp: b.hp,
            });
        }
        let capsule = s.objects.iter().find(|o| matches!(o.kind, ObjKind::Capsule)).map(|o| o.pos).unwrap_or(V2::default());
        let hull = s.objects.iter().find(|o| matches!(o.kind, ObjKind::ShipHull)).map(|o| o.pos).unwrap_or(V2::default());
        s.capsule_pos = capsule;
        s.hull_pos = hull;
        s.time_s = snap.time_s;
        s.player.pos = snap.pos;
        s.player.yaw = snap.yaw;
        s.player.pitch = snap.pitch;
        s.player.on_ground = snap.on_ground;
        s.player.tools = snap.tools;
        s.player.stats = snap.stats;
        s.player.vel = V3::default();
        s.inv = snap.inv;
        s.ship = snap.ship;
        s.hazards = snap.hazards;
        s.hazards.warn_bonus = if snap.bonus_meteor { 30.0 } else { 0.0 };
        s.synth = snap.synth;
        s.bonus_solar_plus = snap.bonus_solar_plus;
        s.bonus_meteor = snap.bonus_meteor;
        s.bonus_markers = snap.bonus_markers;
        s.bonus_navhint = s
            .objects
            .iter()
            .any(|o| matches!(&o.kind, ObjKind::Satellite { navblock: true, .. } if o.read));
        s.objective_idx = snap.objective_idx;
        s.capsule_visited = snap.capsule_visited;
        s.ship_seen = snap.ship_seen;
        s.night_warned = snap.night_warned;
        s.mined_total = snap.mined_total;
        s.boxes_read = snap.boxes_read;
        s.deaths = snap.deaths;
        s.next_building_id = snap.next_building_id;
        s.screen = Screen::Play;
        s.prompt = None;
        s.hold = None;
        s.build_mode = None;
        s.reading = None;
        s.close_all_overlays();
        s.marker_cache = s.compute_markers();
        Ok(s)
    }

    // ---------- Отладка/тесты ----------

    #[doc(hidden)]
    pub fn dbg_teleport(&mut self, x: f32, z: f32) {
        self.player.pos = V3 {
            x,
            y: self.terrain.height(x, z) + 0.3,
            z,
        };
        self.player.vel = V3::default();
        self.player.on_ground = true;
    }

    #[doc(hidden)]
    pub fn dbg_give(&mut self, k: ItemKind, n: u16) {
        self.inv.add(k, n);
    }

    #[doc(hidden)]
    pub fn dbg_set_tool(&mut self, t: Tool) {
        self.player.tools[t.idx()] = true;
    }

    #[doc(hidden)]
    pub fn dbg_finish_intro(&mut self) {
        self.screen = Screen::Play;
    }

    #[doc(hidden)]
    pub fn dbg_place_building(&mut self, kind: BuildingKind, x: f32, z: f32) -> bool {
        let old_mode = self.build_mode;
        let old_ghost = self.build_ghost;
        let old_valid = self.build_valid;
        self.build_mode = Some(kind);
        self.build_ghost = V2 { x, z };
        self.build_valid = self.validate_build_pos(V2 { x, z }, kind);
        if !self.build_valid {
            let slope = self.terrain.slope(x, z);
            let r = (x * x + z * z).sqrt();
            let sep = match kind {
                BuildingKind::SolarPanel => 5.0,
                _ => 6.5,
            };
            let near: Vec<u32> = self
                .objects
                .iter()
                .filter(|o| !matches!(o.kind, ObjKind::Rock { .. }) && o.pos.dist(&V2 { x, z }) < sep)
                .map(|o| o.id)
                .collect();
            let pd = self.player.pos.xz().dist(&V2 { x, z });
            eprintln!(
                "[dbg_place] INVALID ({x:.0},{z:.0}): slope={slope:.3} r={r:.0} pdist={pd:.1} near={near:?}"
            );
        }
        let ok = self.build_valid && self.inv.has_all(BUILDS.iter().find(|d| d.kind == kind).unwrap().ins);
        if !ok && self.build_valid {
            eprintln!("[dbg_place] no resources for {kind:?}");
        }
        if ok {
            self.try_place_building();
        }
        self.build_mode = old_mode;
        self.build_ghost = old_ghost;
        self.build_valid = old_valid;
        ok
    }

    #[doc(hidden)]
    pub fn dbg_hold_target(&mut self, id: u32) {
        self.target_id = Some(id);
    }

    pub fn skip_intro(&mut self) {
        if matches!(self.screen, Screen::Intro { .. }) {
            self.screen = Screen::Play;
            self.events.push(SEvent::Toast(
                "День 1, 07:12. Вы живы. Капсула «Феникс» подаёт O2.".into(),
            ));
        }
    }

    /// Возврат в главное меню после победы.
    pub fn to_menu(&mut self) {
        if matches!(self.screen, Screen::Win { .. }) {
            self.screen = Screen::Menu;
        }
    }

    pub fn take_events(&mut self) -> Vec<SEvent> {
        std::mem::take(&mut self.events)
    }
}

// Вспомогалки, не являющиеся методами
fn m_name(m: &MineralType) -> &'static str {
    match m {
        MineralType::Silicon => "кремний",
        MineralType::Iron => "железная руда",
        MineralType::Titanium => "титановая руда",
        MineralType::Ice => "лёд",
        MineralType::Tritium => "изотоп Тр-7",
    }
}
