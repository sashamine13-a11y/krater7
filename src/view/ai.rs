//! «ЭХО-7» — встроенный ИИ скафандра: радиопанель с печатающимся текстом,
//! контекстные реплики по событиям (буря, затмение, метеоры, ресурсы,
//! задачи, находки) и свободный бортовой лор в паузах.

use bevy::audio::{AudioPlayer, PlaybackSettings};
use bevy::prelude::*;

use crate::game::events::Snd;
use crate::game::survival::eclipse_factor;
use crate::game::{Screen, Session, OBJECTIVES};
use crate::view::sfx::SfxLib;
use crate::view::{ui::AiPanel, ui::AiText, Game};

#[derive(Resource)]
pub struct AiState {
    pub queue: Vec<String>,
    pub active: Option<String>,
    pub shown: f32,
    pub hold: f32,
    pub cds: std::collections::HashMap<String, f32>,
    pub last_any: f32,
    pub last_obj: usize,
    pub storm: bool,
    pub met: bool,
    pub ec: f32,
    pub day_ec_pre: u32,
    pub day_night: u32,
    pub started: bool,
    pub idle: f32,
    /// Текущий сектор карты (usize::MAX — «дно»).
    pub cur_region: usize,
}

impl Default for AiState {
    fn default() -> Self {
        AiState {
            queue: Vec::new(),
            active: None,
            shown: 0.0,
            hold: 0.0,
            cds: std::collections::HashMap::new(),
            last_any: 0.0,
            last_obj: 0,
            storm: false,
            met: false,
            ec: 1.0,
            day_ec_pre: 0,
            day_night: 0,
            started: false,
            idle: 0.0,
            cur_region: usize::MAX,
        }
    }
}

/// Свободные реплики в тишине: бортовой лор ЭХО-7.
const LORE: [&str; 12] = [
    "Пыль здесь не оседает — статика держит её в воздухе. Как будто спутник не хочет ничего забывать.",
    "На частоте 121.5 всё ещё пусто. Я оставляю маячок включённым. На всякий случай.",
    "Совет дня: экономьте кислород и не разговаривайте с собой вслух. Второе — ради экономии бортового времени. Шутка.",
    "Магнитометр щёлкает каждые 40 секунд. Я записал 11 342 щелчка. Все — как один.",
    "Если услышите стук по шлему изнутри — это я. Проверка связи. Не пугайтесь.",
    "Бортовой журнал: день проходит штатно. Это подозрительно. Слежу.",
    "Кофе в запасах: ноль грамм. Отмечаю как досадную утрату человечества.",
    "В архиве миссии 2019 года экипаж «Гелиоса» вёл дневник до последнего дня. Последняя запись: «видим огни».",
    "Я вычислил оптимальный маршрут до вала. Он же — самый красивый. Совпадение? Я так не считаю.",
    "Термометр показывает −58 °C. Хорошая новость: прибор работает. Других хороших новостей нет.",
    "Статический разряд на антенне. Форма — почти рукопись. Записал в раздел «аномалии», он у нас уже толстый.",
    "Знаете, что общего у нас с Арданом? Мы оба держим вас на орбите. Только я делаю это точнее.",
];

/// Добавить реплику в очередь (с кулдауном по ключу).
pub fn say(ai: &mut AiState, now: f32, key: &str, cd: f32, text: impl Into<String>) {
    if let Some(&t0) = ai.cds.get(key) {
        if now - t0 < cd {
            return;
        }
    }
    ai.cds.insert(key.to_string(), now);
    ai.queue.push(text.into());
    if ai.queue.len() > 4 {
        ai.queue.remove(0);
    }
}

/// Мозг ЭХО-7: события сессии → реплики.
pub fn ai_think(game: Res<Game>, mut ai: ResMut<AiState>, time: Res<Time>) {
    let g = &game.0;
    if !matches!(g.screen, Screen::Play) {
        return;
    }
    let now = time.elapsed_secs();
    let dt = time.delta_secs();

    if !ai.started {
        ai.started = true;
        say(&mut ai, now, "intro", 1.0,
            "Скафандр КР-7: герметичность в норме, мощность 98%. Я — ЭХО-7, встроенный ИИ. Внешняя среда: вакуум, −45 °C. Карта — [M], сектора подписаны. Работаем.");
        return;
    }

    // Смена задачи
    if ai.last_obj != g.objective_idx {
        ai.last_obj = g.objective_idx;
        let idx = g.objective_idx.min(OBJECTIVES.len() - 1);
        say(&mut ai, now, "obj", 2.0, format!("Задача обновлена: {}", OBJECTIVES[idx]));
    }

    // Пылевая буря
    let storm = g.hazards.storm_active();
    if storm && !ai.storm {
        say(&mut ai, now, "storm", 30.0,
            "Пылевая буря. Оптика замылена, фильтр жжёт кислород на 40% быстрее. Рекомендую укрытие у капсулы.");
    }
    if !storm && ai.storm {
        say(&mut ai, now, "storm_end", 30.0,
            "Буря стихла. Панели и антенны в норме. Продолжаем.");
    }
    ai.storm = storm;

    // Метеорный поток
    let met = g.hazards.meteor_warning() || g.hazards.meteor_barrage();
    if met && !ai.met {
        say(&mut ai, now, "met", 45.0,
            "Баллистика: метеорный поток. Это не случайность, но разбираться будем позже. Укрытие — капсула.");
    }
    ai.met = met;

    // Затмение Ардана
    let ec = eclipse_factor(g.hour());
    if ai.ec >= 0.5 && ec < 0.5 {
        say(&mut ai, now, "ec", 20.0,
            "Затмение: Ардан закрывает солнце. Панели — ноль, работаем на аккумуляторах.");
    }
    if ai.ec < 0.5 && ec >= 0.5 {
        say(&mut ai, now, "ec_end", 20.0,
            "Солнце вышло из-за Ардана. Панели снова в работе.");
    }
    ai.ec = ec;
    let day = g.day_num();
    if (12.35..12.55).contains(&g.hour()) && ai.day_ec_pre != day {
        ai.day_ec_pre = day;
        say(&mut ai, now, "ec_pre", 10.0,
            "Через минуту Ардан начнёт закрывать солнце. Если что-то заряжается — сейчас самое время.");
    }

    // Ночь
    if (18.55..18.85).contains(&g.hour()) && ai.day_night != day {
        ai.day_night = day;
        say(&mut ai, now, "night", 10.0,
            "Закат. Ночь — 14 часов при −96 °C. Я бы оставался рядом с теплом.");
    }

    // Сектора карты: реплика при первом входе
    let (ri, _) = crate::game::regions::region_at(g.player.pos.x, g.player.pos.z);
    if ri != ai.cur_region {
        ai.cur_region = ri;
        let line = crate::game::regions::region_line(ri);
        say(&mut ai, now, &format!("reg{}", ri), 999999.0, line);
    }

    // Показатели скафандра
    let s = &g.player.stats;
    if s.o2 < 35.0 {
        say(&mut ai, now, "o2", 90.0, format!("Кислород {:.0}%. Капсула даёт O2 бесплатно — не геройствуй.", s.o2));
    }
    if s.water < 20.0 {
        say(&mut ai, now, "water", 120.0, format!("Вода {:.0}%. Проверь запасы в инвентаре [Tab].", s.water));
    }
    if s.food < 20.0 {
        say(&mut ai, now, "food", 120.0, format!("Еда {:.0}%. Голод замедляет регенерацию.", s.food));
    }
    if s.battery < 25.0 {
        say(&mut ai, now, "bat", 120.0, format!("Батарея {:.0}%. Холод ест заряд — тепло у капсулы и генераторов.", s.battery));
    }
    if s.hp < 35.0 {
        say(&mut ai, now, "hp", 90.0, format!("Состояние {:.0}%. Я не умею волноваться, но статистика против нас.", s.hp));
    }

    // Свободный лор в тишине
    if ai.queue.is_empty() && ai.active.is_none() {
        ai.idle += dt;
        if ai.idle > 210.0 {
            ai.idle = 0.0;
            let i = ((now * 13.7) as usize) % LORE.len();
            say(&mut ai, now, "lore", 60.0, LORE[i]);
        }
    } else {
        ai.idle = 0.0;
    }
}

/// Ротация панели: печатная машинка + радио-шум в начале строки.
pub fn ai_update(
    game: Res<Game>,
    time: Res<Time>,
    mut ai: ResMut<AiState>,
    sfx: Res<SfxLib>,
    mut commands: Commands,
    mut q_text: Query<&mut Text, With<AiText>>,
    mut q_vis: Query<&mut Visibility, (With<AiPanel>, Without<AiText>)>,
) {
    let g = &game.0;
    let dt = time.delta_secs();
    let want = if matches!(g.screen, Screen::Play) {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    if let Ok(mut v) = q_vis.single_mut() {
        if *v != want {
            *v = want;
        }
    }

    if ai.active.is_none() && !ai.queue.is_empty() {
        ai.active = Some(ai.queue.remove(0));
        ai.shown = 0.0;
        ai.hold = 0.0;
        ai.last_any = time.elapsed_secs();
        if let Some(h) = sfx.map.get(&Snd::Radio) {
            commands.spawn((AudioPlayer::new(h.clone()), PlaybackSettings::ONCE));
        }
    }

    let mut display = String::new();
    if let Some(txt) = ai.active.clone() {
        let chars = txt.chars().count() as f32;
        if ai.shown < chars {
            ai.shown = (ai.shown + dt * 32.0).min(chars);
        } else {
            ai.hold += dt;
            if ai.hold > 3.4 {
                ai.active = None;
            }
        }
        display = txt.chars().take(ai.shown as usize).collect();
        if (ai.shown as usize) < txt.chars().count() {
            display.push('▌');
        }
    }
    if let Ok(mut t) = q_text.single_mut() {
        t.0 = display;
    }
}
