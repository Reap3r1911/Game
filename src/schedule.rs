//! Раздел «Визуальное расписание» (§1 ROADMAP).
//! Режим «Сначала → Потом»: две карточки дел — ребёнок отмечает первое дело
//! галочкой, затем второе; после обеих — «Отлично! ⭐» и следующая пара из
//! Shuffle Bag. Режим «Мой день»: цепочка из 4 дел (Утро/День/Вечер), шаги
//! отмечаются по порядку. Спокойная подача для детей с РАС: безошибочное
//! обучение, автопереход через 1.0 сек после верного ответа.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

/// Режим внутри раздела
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    FirstThen, // «Сначала → Потом» — пары бытовых дел
    MyDay,     // «Мой день» — цепочка из 4 дел (Утро/День/Вечер)
    Constructor, // «Конструктор» — сборка своей пары «Сначала → Потом»
    Algorithms, // «Алгоритмы» — пошаговые бытовые цепочки (туалет, мытьё рук…)
}

impl Mode {
    fn label(&self) -> &'static str {
        match self {
            Mode::FirstThen => "Сначала → Потом",
            Mode::MyDay => "Мой день",
            Mode::Constructor => "Конструктор",
            Mode::Algorithms => "Алгоритмы",
        }
    }
}

/// Пара бытовых дел «Сначала → Потом» (10+ сценариев)
struct Pair {
    first: &'static str,
    second: &'static str,
}

const PAIRS: [Pair; 12] = [
    Pair { first: "Почистить зубы", second: "Играть" },
    Pair { first: "Убрать игрушки", second: "Посмотреть мультик" },
    Pair { first: "Сделать зарядку", second: "Завтракать" },
    Pair { first: "Надеть куртку", second: "Гулять на улице" },
    Pair { first: "Вымыть руки", second: "Кушать" },
    Pair { first: "Собрать рюкзак", second: "Идти в школу" },
    Pair { first: "Помыть посуду", second: "Поиграть с мамой" },
    Pair { first: "Прочитать книжку", second: "Лечь спать" },
    Pair { first: "Умыть лицо", second: "Одеться" },
    Pair { first: "Покормить питомца", second: "Играть во дворе" },
    Pair { first: "Сделать уроки", second: "Гулять с друзьями" },
    Pair { first: "Убрать со стола", second: "Помочь маме" },
];

/// Карточка библиотеки конструктора: эмодзи + подпись
#[derive(Clone, Copy)]
struct LibCard {
    emoji: &'static str,
    name: &'static str,
}

/// Библиотека бытовых дел «СНАЧАЛА» (8 карточек)
const TASK_CARDS: [LibCard; 8] = [
    LibCard { emoji: "🦷", name: "Почистить зубы" },
    LibCard { emoji: "🧸", name: "Убрать игрушки" },
    LibCard { emoji: "📚", name: "Сделать уроки" },
    LibCard { emoji: "🍲", name: "Покушать" },
    LibCard { emoji: "👕", name: "Одеться" },
    LibCard { emoji: "🧼", name: "Вымыть руки" },
    LibCard { emoji: "💊", name: "Выпить лекарство" },
    LibCard { emoji: "🛏️", name: "Убрать кровать" },
];

/// Библиотека поощрений «ПОТОМ» (8 карточек)
const REWARD_CARDS: [LibCard; 8] = [
    LibCard { emoji: "📺", name: "Посмотреть мультик" },
    LibCard { emoji: "🎮", name: "Поиграть" },
    LibCard { emoji: "🌳", name: "Гулять на улице" },
    LibCard { emoji: "📖", name: "Почитать книжку" },
    LibCard { emoji: "🎨", name: "Порисовать" },
    LibCard { emoji: "🍎", name: "Съесть вкусняшку" },
    LibCard { emoji: "🎵", name: "Послушать музыку" },
    LibCard { emoji: "🧩", name: "Собрать пазл" },
];

/// Время суток в режиме «Мой день»
#[derive(Clone, Copy, PartialEq, Debug)]
enum TimeOfDay {
    Morning, // Утро
    Day,     // День
    Evening, // Вечер
}

impl TimeOfDay {
    fn label(&self) -> &'static str {
        match self {
            TimeOfDay::Morning => "Утро",
            TimeOfDay::Day => "День",
            TimeOfDay::Evening => "Вечер",
        }
    }
}

/// Цепочка дел для времени суток (4 последовательных шага)
struct DayChain {
    steps: [&'static str; 4],
}

const DAY_CHAINS: [DayChain; 3] = [
    // Утро: Умыться → Позавтракать → Одеться → Взять рюкзак
    DayChain { steps: ["Умыться", "Позавтракать", "Одеться", "Взять рюкзак"] },
    // День: Занятия в школе → Обед → Прогулка → Домашка
    DayChain { steps: ["Занятия", "Обедать", "Гулять", "Делать уроки"] },
    // Вечер: Ужин → Игры → Купание → Сказка на ночь
    DayChain { steps: ["Ужинать", "Играть", "Купаться", "Слушать сказку"] },
];

/// Шаг бытового алгоритма: эмодзи + подпись (как на настенных карточках PECS)
#[derive(Clone, Copy)]
struct AlgoStep {
    emoji: &'static str,
    name: &'static str,
}

/// Пошаговый бытовой алгоритм (6 шагов строго по порядку)
struct AlgoChain {
    title: &'static str,
    steps: [AlgoStep; 6],
}

/// Четыре бытовых алгоритма для детей с РАС (приучение к горшку/туалету,
/// мытьё рук, чистка зубов, душ) — визуальные карточки-алгоритмы
const ALGO_CHAINS: [AlgoChain; 4] = [
    AlgoChain {
        title: "Мыть руки",
        steps: [
            AlgoStep { emoji: "🚰", name: "Открыть кран" },
            AlgoStep { emoji: "💦", name: "Намочить руки" },
            AlgoStep { emoji: "🧼", name: "Взять мыло" },
            AlgoStep { emoji: "🫧", name: "Намылить руки" },
            AlgoStep { emoji: "🚿", name: "Смыть мыло" },
            AlgoStep { emoji: "🧻", name: "Вытереть руки" },
        ],
    },
    AlgoChain {
        title: "Туалет",
        steps: [
            AlgoStep { emoji: "👖", name: "Снять штаны" },
            AlgoStep { emoji: "🚽", name: "Сесть на горшок" },
            AlgoStep { emoji: "🧻", name: "Взять бумагу" },
            AlgoStep { emoji: "✨", name: "Вытереться" },
            AlgoStep { emoji: "👖", name: "Надеть штаны" },
            AlgoStep { emoji: "🧼", name: "Помыть руки" },
        ],
    },
    AlgoChain {
        title: "Чистить зубы",
        steps: [
            AlgoStep { emoji: "🪥", name: "Взять щётку" },
            AlgoStep { emoji: "💧", name: "Намочить щётку" },
            AlgoStep { emoji: "🧴", name: "Выдавить пасту" },
            AlgoStep { emoji: "😁", name: "Почистить зубы" },
            AlgoStep { emoji: "🥛", name: "Прополоскать рот" },
            AlgoStep { emoji: "🧻", name: "Вытереться" },
        ],
    },
    AlgoChain {
        title: "Принять душ",
        steps: [
            AlgoStep { emoji: "🚿", name: "Включить душ" },
            AlgoStep { emoji: "💦", name: "Намочить тело" },
            AlgoStep { emoji: "🧼", name: "Намылить тело" },
            AlgoStep { emoji: "🧴", name: "Помыть голову" },
            AlgoStep { emoji: "🚿", name: "Смыть пену" },
            AlgoStep { emoji: "🛁", name: "Вытереться полотенцем" },
        ],
    },
];

/// Состояние раздела
struct State {
    mode: Mode,
    /// Индекс текущей пары в PAIRS (режим FirstThen)
    pair_idx: usize,
    /// Отмечено ли первое дело (галочка) — режим FirstThen
    first_done: bool,
    /// Время суток (режим MyDay)
    tod: TimeOfDay,
    /// Сколько шагов цепочки отмечено (0..4) — режим MyDay
    done_steps: u32,
    message: Option<String>,
    msg_until: Option<f64>,
    wrong_streak: u32,
    hint_active: bool,
    score: u32,
    /// Колода (Shuffle Bag) индексов пар — без повторов подряд
    deck: Vec<usize>,
    last_pair: Option<usize>,
    /// Конструктор: выбранная пара (индекс дела, индекс награды)
    custom_pair: Option<(usize, usize)>,
    /// Конструктор: редактируется ли слот «ПОТОМ» (иначе «СНАЧАЛА»)
    editing_second: bool,
    /// Индекс выбранного алгоритма (режим Algorithms)
    algo_idx: usize,
    /// Сколько шагов алгоритма выполнено (0..6) — режим Algorithms
    algo_done: u32,
}

/// Приложение раздела «Визуальное расписание»
pub struct ScheduleApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    rng: Rng,
    btn_press: [f64; 3],
    last_frame_ms: f64,
    /// Пауза показа результата после верного ответа (1.0 сек)
    next_round_at: Option<f64>,
    pub score_bump_requested: bool,
    pub menu_requested: bool,
    #[allow(dead_code)]
    pub goto_section: Option<usize>,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,
}

impl ScheduleApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            state: State {
                mode: Mode::FirstThen,
                pair_idx: 0,
                first_done: false,
                tod: TimeOfDay::Morning,
                done_steps: 0,
                message: None,
                msg_until: None,
                wrong_streak: 0,
                hint_active: false,
                score: 0,
                deck: Vec::new(),
                last_pair: None,
                custom_pair: None,
                editing_second: false,
                algo_idx: 0,
                algo_done: 0,
            },
            rng: Rng((js_sys::Date::now() as u32).max(1)),
            btn_press: [0.0; 3],
            last_frame_ms: js_sys::Date::now(),
            next_round_at: None,
            score_bump_requested: false,
            menu_requested: false,
            goto_section: None,
            show_help: false,
        };
        app.new_round();
        Ok(app)
    }

    /// Извлечение индекса пары из колоды (Shuffle Bag): без повторов подряд
    fn next_from_deck(&mut self, len: usize) -> usize {
        if self.state.deck.is_empty() {
            self.state.deck = (0..len).collect();
            for i in (1..len).rev() {
                let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
                self.state.deck.swap(i, j);
            }
            if len > 1 {
                if let Some(last) = self.state.last_pair {
                    if *self.state.deck.last().unwrap() == last {
                        self.state.deck.swap(0, len - 1);
                    }
                }
            }
        }
        let idx = self.state.deck.pop().unwrap_or(0);
        self.state.last_pair = Some(idx);
        idx
    }

    /// Новый раунд под текущий режим
    fn new_round(&mut self) {
        self.state.message = None;
        self.state.msg_until = None;
        self.state.hint_active = false;
        self.next_round_at = None;
        match self.state.mode {
            Mode::FirstThen => {
                // Конструктор: если пара выбрана — показываем именно её
                if let Some((ti, ri)) = self.state.custom_pair {
                    self.state.first_done = false;
                    crate::common::speak(
                        &format!("Сначала: {}, потом: {}", TASK_CARDS[ti].name, REWARD_CARDS[ri].name),
                        Self::sound_on(),
                    );
                } else {
                    self.state.pair_idx = self.next_from_deck(PAIRS.len());
                    self.state.first_done = false;
                    // Озвучка задания: название первого дела (один раз на раунд)
                    crate::common::speak(
                        &format!("Сначала: {}", PAIRS[self.state.pair_idx].first),
                        Self::sound_on(),
                    );
                }
            }
            Mode::MyDay => {
                self.state.done_steps = 0;
                // Озвучка задания: время суток и первое дело цепочки
                crate::common::speak(
                    &format!("{}: сначала {}", self.state.tod.label(), DAY_CHAINS[self.state.tod as usize].steps[0]),
                    Self::sound_on(),
                );
            }
            Mode::Constructor => {
                // В конструкторе раунд не генерируется — только сборка пары
            }
            Mode::Algorithms => {
                // Алгоритм: сброс прогресса и озвучка первого шага цепочки
                self.state.algo_done = 0;
                crate::common::speak(
                    &format!("{}: шаг 1. {}", ALGO_CHAINS[self.state.algo_idx].title, ALGO_CHAINS[self.state.algo_idx].steps[0].name),
                    Self::sound_on(),
                );
            }
        }
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    fn set_message(&mut self, msg: &str) {
        self.state.message = Some(msg.to_string());
        let keep = msg.contains("Отлично") || msg.contains("Правильно");
        self.state.msg_until = if keep {
            None
        } else {
            Some(js_sys::Date::now() + 1800.0)
        };
    }

    fn on_success(&mut self) {
        self.state.score += 1;
        self.state.wrong_streak = 0;
        self.state.hint_active = false;
        self.score_bump_requested = true;
        self.set_message("Отлично! ⭐");
        // Похвала: серия из 5 шагов завершена — «Ура! Пять звёзд! Отлично!»
        if self.state.score > 0 && self.state.score % 5 == 0 {
            crate::common::speak("Ура! Пять звёзд! Отлично!", Self::sound_on());
        } else {
            crate::common::speak("Отлично!", Self::sound_on());
        }
        // Конструктор: пара выполнена — сбрасываем её, дальше обычная колода
        if self.state.custom_pair.is_some() {
            self.state.custom_pair = None;
        }
        // Пауза показа результата: галочки видны 1 секунду, затем новый раунд
        self.next_round_at = Some(js_sys::Date::now() + 1000.0);
    }

    fn on_wrong(&mut self) {
        // Безошибочное обучение: после 2 ошибок — мягкая подсказка
        self.state.wrong_streak += 1;
        if self.state.wrong_streak >= 2 {
            self.state.hint_active = true;
            self.set_message("Смотри на зелёную карточку!");
            crate::common::speak("Смотри на зелёную подсказку", Self::sound_on());
        } else {
            self.set_message("Попробуй ещё раз!");
            crate::common::speak("Попробуй ещё раз", Self::sound_on());
        }
    }

    // ---------- Геометрия ----------

    /// Прямоугольник первой карточки («Сначала») — режим FirstThen
    fn first_card_rect(&self) -> (f64, f64, f64, f64) {
        (16.0, 200.0, 388.0, 150.0)
    }

    /// Прямоугольник второй карточки («Потом») — режим FirstThen
    fn second_card_rect(&self) -> (f64, f64, f64, f64) {
        (16.0, 380.0, 388.0, 150.0)
    }

    /// Прямоугольник шага цепочки i в режиме MyDay (4 шага в столбик)
    fn step_rect(&self, i: usize) -> (f64, f64, f64, f64) {
        let h = 84.0;
        let gap = 12.0;
        let y = 230.0 + i as f64 * (h + gap);
        (16.0, y, 388.0, h)
    }

    /// Слот «СНАЧАЛА» в конструкторе (левая карточка сверху)
    fn slot_first_rect(&self) -> (f64, f64, f64, f64) {
        (16.0, 148.0, 188.0, 110.0)
    }

    /// Слот «ПОТОМ» в конструкторе (правая карточка сверху)
    fn slot_second_rect(&self) -> (f64, f64, f64, f64) {
        (216.0, 148.0, 188.0, 110.0)
    }

    /// Карточка библиотеки i в конструкторе (сетка 2 колонки × 4 ряда,
    /// y=290..580): bw=188, bh=64, отступы 12px
    fn lib_card_rect(&self, i: usize) -> (f64, f64, f64, f64) {
        let col = i % 2;
        let row = i / 2;
        let x = if col == 0 { 16.0 } else { 216.0 };
        (x, 290.0 + row as f64 * 76.0, 188.0, 64.0)
    }

    /// Кнопка запуска расписания «Запустить расписание ▶»
    fn launch_btn_rect(&self) -> (f64, f64, f64, f64) {
        (60.0, 600.0, 300.0, 52.0)
    }

    /// Прямоугольник кнопки алгоритма i (Мыть руки/Туалет/Зубы/Душ) —
    /// строка под сегментированным контролом (4 капсулы)
    fn algo_tab_rect(&self, i: usize) -> (f64, f64, f64, f64) {
        let bw = 91.0;
        let gap = 8.0;
        let total = bw * 4.0 + gap * 3.0;
        let start_x = (CANVAS_W - total) / 2.0;
        (start_x + i as f64 * (bw + gap), 126.0, bw, 38.0)
    }

    /// Прямоугольник шага алгоритма i в сетке 2 колонки × 3 ряда
    /// (y=215..640): bw=188, bh=132, отступы 12/24px — строго выше холмов
    /// травы и жетонной доски (y=786)
    fn algo_step_rect(&self, i: usize) -> (f64, f64, f64, f64) {
        let bw = 188.0;
        let bh = 132.0;
        let gap_x = 12.0;
        let gap_y = 24.0;
        let total_w = bw * 2.0 + gap_x;
        let start_x = (CANVAS_W - total_w) / 2.0;
        let col = i % 2;
        let row = i / 2;
        (start_x + col as f64 * (bw + gap_x), 215.0 + row as f64 * (bh + gap_y), bw, bh)
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();
        // Фон — динамический цвет неба по погоде + мягкие холмы травы
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        crate::common::draw_grass_hills(&ctx);

        // Чистый игровой фон: без облаков в верхней зоне (визуальный шум)

        self.draw_header();
        self.draw_mode_switcher();

        match self.state.mode {
            Mode::FirstThen => self.draw_first_then(),
            Mode::MyDay => self.draw_my_day(),
            Mode::Constructor => self.draw_constructor(),
            Mode::Algorithms => self.draw_algorithms(),
        }

        // Жетонная доска «5 шагов до награды» — нижняя полоса экрана
        draw_token_board(&ctx, self.state.score, CANVAS_W / 2.0, 786.0);
        self.draw_message();

        // Кнопка «Меню» поверх всего
        self.draw_menu_button();
        crate::menu::draw_score_badge(shared);

        // Кнопка подсказки «?» рядом с «🏠» (единый App Bar)
        draw_help_button(&ctx);
        draw_stop_button(&ctx, crate::app_settings().1);

        // Модальное окно подсказки — поверх всех элементов экрана
        if self.show_help {
            draw_help_modal(
                &ctx,
                "Как играть?",
                "Сначала сделай одно дело, потом нажми на следующее — так день становится понятным. В режиме «Мой день» отмечай шаги по порядку: утро, день, вечер. Во вкладке «Конструктор» собери своё расписание: выбери дело в слот СНАЧАЛА и награду в слот ПОТОМ из готовых карточек, затем нажми «Запустить расписание». Во вкладке «Алгоритмы» нажимай шаги бытовых цепочек по порядку: мытьё рук, туалет, чистка зубов и душ. Кнопка «?» напомнит правила.",
            );
        }
    }

    fn draw_menu_button(&mut self) {
        let ctx = self.ctx.clone();
        let (bx, by, bw, bh) = menu_button_rect();
        // Тактильная кнопка без серой рамки: мягкий бортик-тень снизу
        draw_tactile_card(&ctx, bx, by, bw, bh, 12.0, "#ffffff", "#cfd8dc");
        ctx.set_fill_style_str("#37474f");
        // Эмодзи «🏠» — цветным эмодзи-шрифтом
        ctx.set_font(&format!("bold 20px {}", EMOJI_FONT));
        let label = "🏠";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 7.0);
    }

    /// Заголовок раздела — в единой верхней панели App Bar (y=16..60)
    fn draw_header(&mut self) {
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 21px Arial");
        let title = "Расписание";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Переключатель режимов — единый сегментированный контрол (4 вкладки)
    fn draw_mode_switcher(&mut self) {
        let ctx = self.ctx.clone();
        let labels = [
            Mode::FirstThen.label(),
            Mode::MyDay.label(),
            Mode::Constructor.label(),
            Mode::Algorithms.label(),
        ];
        let active = match self.state.mode {
            Mode::FirstThen => 0,
            Mode::MyDay => 1,
            Mode::Constructor => 2,
            Mode::Algorithms => 3,
        };
        draw_segmented_control(&ctx, &labels, active);
    }

    /// Режим «Сначала → Потом»: две крупные карточки дел.
    /// Первая нажимается, когда дело сделано (зелёная галочка), затем вторая.
    fn draw_first_then(&mut self) {
        let ctx = self.ctx.clone();
        let pair = &PAIRS[self.state.pair_idx];

        // Вопрос сверху
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 18px Arial");
        let q = "Сначала сделай — потом играй!";
        let qw = text_width(&ctx, q);
        let _ = ctx.fill_text(q, (CANVAS_W - qw) / 2.0, 170.0);

        // Карточка «Сначала»
        let (x, y, w, h) = self.first_card_rect();
        let press = self.btn_press[0];
        let scale = 1.0 - press * 0.05;
        ctx.save();
        let _ = ctx.translate(x + w / 2.0, y + h / 2.0);
        let _ = ctx.scale(scale, scale);
        draw_tactile_card(&ctx, -w / 2.0, -h / 2.0, w, h, 18.0, "#e8f5e9", "#a5d6a7");
        // Подпись «Сначала» + дело
        ctx.set_fill_style_str("#2e7d32");
        ctx.set_font("bold 14px Arial");
        let _ = ctx.fill_text("СНАЧАЛА", -w / 2.0 + 20.0, -h / 2.0 + 30.0);
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 24px Arial");
        let tw = text_width(&ctx, pair.first);
        let _ = ctx.fill_text(pair.first, -tw / 2.0, 10.0);
        // Зелёная галочка при выполнении (или во время паузы верного ответа)
        if self.state.first_done || self.next_round_at.is_some() {
            self.draw_check(-w / 2.0 + w - 46.0, -h / 2.0 + h / 2.0);
        }
        // Подсказка после 2 ошибок — мягкая зелёная рамка на первой карточке
        if self.state.hint_active && !self.state.first_done {
            ctx.begin_path();
            round_rect(&ctx, -w / 2.0, -h / 2.0, w, h, 18.0);
            ctx.set_stroke_style_str("#66bb6a");
            ctx.set_line_width(4.0);
            ctx.stroke();
        }
        ctx.restore();

        // Стрелка между карточками
        ctx.set_fill_style_str("#78909c");
        ctx.set_font(&format!("30px {}", EMOJI_FONT));
        let _ = ctx.fill_text("⬇️", CANVAS_W / 2.0 - 15.0, 372.0);

        // Карточка «Потом» — открывается после выполнения первого дела
        let (x2, y2, w2, h2) = self.second_card_rect();
        if self.state.first_done || self.next_round_at.is_some() {
            let press2 = self.btn_press[1];
            let scale2 = 1.0 - press2 * 0.05;
            ctx.save();
            let _ = ctx.translate(x2 + w2 / 2.0, y2 + h2 / 2.0);
            let _ = ctx.scale(scale2, scale2);
            draw_tactile_card(&ctx, -w2 / 2.0, -h2 / 2.0, w2, h2, 18.0, "#fff3e0", "#ffcc80");
            ctx.set_fill_style_str("#e65100");
            ctx.set_font("bold 14px Arial");
            let _ = ctx.fill_text("ПОТОМ", -w2 / 2.0 + 20.0, -h2 / 2.0 + 30.0);
            ctx.set_fill_style_str("#263238");
            ctx.set_font("bold 24px Arial");
            let tw = text_width(&ctx, pair.second);
            let _ = ctx.fill_text(pair.second, -tw / 2.0, 10.0);
            // Галочка на второй карточке — при завершении всей пары
            if self.next_round_at.is_some() {
                self.draw_check(-w2 / 2.0 + w2 - 46.0, -h2 / 2.0 + h2 / 2.0);
            }
            ctx.restore();
        } else {
            // Закрытая карточка: мягкий «замок» — дело ещё не открыто
            draw_tactile_card(&ctx, x2, y2, w2, h2, 18.0, "#eceff1", "#cfd8dc");
            ctx.set_fill_style_str("#90a4ae");
            ctx.set_font("bold 16px Arial");
            let t = "Откроется, когда сделаешь первое дело";
            let tw = text_width(&ctx, t);
            let _ = ctx.fill_text(t, x2 + (w2 - tw) / 2.0, y2 + h2 / 2.0 + 6.0);
        }
    }

    /// Режим «Конструктор»: сборка своей пары «Сначала → Потом».
    /// Два слота сверху (активный — с синей рамкой), библиотека готовых
    /// карточек по центру и зелёная кнопка запуска.
    fn draw_constructor(&mut self) {
        let ctx = self.ctx.clone();

        // Подсказка сверху
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 16px Arial");
        let q = "Собери своё расписание: дело → награда";
        let qw = text_width(&ctx, q);
        let _ = ctx.fill_text(q, (CANVAS_W - qw) / 2.0, 138.0);

        // Слот «СНАЧАЛА» (левый)
        let (x1, y1, w1, h1) = self.slot_first_rect();
        let first_active = !self.state.editing_second;
        draw_tactile_card(&ctx, x1, y1, w1, h1, 16.0, "#e8f5e9", "#a5d6a7");
        ctx.set_fill_style_str("#2e7d32");
        ctx.set_font("bold 14px Arial");
        let _ = ctx.fill_text("СНАЧАЛА", x1 + 16.0, y1 + 26.0);
        // Выбранное дело или заглушка
        match self.state.custom_pair {
            Some((ti, _)) => {
                let card = TASK_CARDS[ti];
                ctx.set_font(&format!("28px {}", EMOJI_FONT));
                let _ = ctx.fill_text(card.emoji, x1 + w1 / 2.0 - 14.0, y1 + 62.0);
                ctx.set_fill_style_str("#263238");
                ctx.set_font("bold 15px Arial");
                draw_wrapped_text(&ctx, card.name, x1 + w1 / 2.0 + 14.0, y1 + 78.0, w1 - 60.0, 16.0);
            }
            None => {
                ctx.set_fill_style_str("#90a4ae");
                ctx.set_font("bold 14px Arial");
                let t = "Выбери дело";
                let tw = text_width(&ctx, t);
                let _ = ctx.fill_text(t, x1 + (w1 - tw) / 2.0, y1 + h1 / 2.0 + 14.0);
            }
        }
        // Активный слот — синяя рамка
        if first_active {
            ctx.begin_path();
            round_rect(&ctx, x1, y1, w1, h1, 16.0);
            ctx.set_stroke_style_str("#1976d2");
            ctx.set_line_width(3.0);
            ctx.stroke();
        }

        // Стрелка между слотами
        ctx.set_fill_style_str("#78909c");
        ctx.set_font(&format!("26px {}", EMOJI_FONT));
        let _ = ctx.fill_text("➡️", CANVAS_W / 2.0 - 13.0, y1 + h1 / 2.0 + 9.0);

        // Слот «ПОТОМ» (правый)
        let (x2, y2, w2, h2) = self.slot_second_rect();
        let second_active = self.state.editing_second;
        draw_tactile_card(&ctx, x2, y2, w2, h2, 16.0, "#fff3e0", "#ffcc80");
        ctx.set_fill_style_str("#e65100");
        ctx.set_font("bold 14px Arial");
        let _ = ctx.fill_text("ПОТОМ", x2 + 16.0, y2 + 26.0);
        // Выбранная награда или заглушка
        match self.state.custom_pair {
            Some((_, ri)) => {
                let card = REWARD_CARDS[ri];
                ctx.set_font(&format!("28px {}", EMOJI_FONT));
                let _ = ctx.fill_text(card.emoji, x2 + w2 / 2.0 - 14.0, y2 + 62.0);
                ctx.set_fill_style_str("#263238");
                ctx.set_font("bold 15px Arial");
                draw_wrapped_text(&ctx, card.name, x2 + w2 / 2.0 + 14.0, y2 + 78.0, w2 - 60.0, 16.0);
            }
            None => {
                ctx.set_fill_style_str("#90a4ae");
                ctx.set_font("bold 14px Arial");
                let t = "Выбери награду";
                let tw = text_width(&ctx, t);
                let _ = ctx.fill_text(t, x2 + (w2 - tw) / 2.0, y2 + h2 / 2.0 + 14.0);
            }
        }
        // Активный слот — синяя рамка
        if second_active {
            ctx.begin_path();
            round_rect(&ctx, x2, y2, w2, h2, 16.0);
            ctx.set_stroke_style_str("#1976d2");
            ctx.set_line_width(3.0);
            ctx.stroke();
        }

        // Библиотека готовых карточек: дела или награды в зависимости от
        // активного слота (сетка 2 колонки × 4 ряда, y=290..580)
        let lib: &[LibCard] = if self.state.editing_second { &REWARD_CARDS } else { &TASK_CARDS };
        ctx.set_fill_style_str("#546e7a");
        ctx.set_font("bold 14px Arial");
        let lib_title = if self.state.editing_second { "Награды — что будет потом:" } else { "Дела — что сделаем сначала:" };
        let lw = text_width(&ctx, lib_title);
        let _ = ctx.fill_text(lib_title, (CANVAS_W - lw) / 2.0, 280.0);

        for i in 0..8 {
            let (bx, by, bw, bh) = self.lib_card_rect(i);
            let card = lib[i];
            // Выбранная карточка — зелёная подсветка
            let selected = match self.state.custom_pair {
                Some((ti, ri)) => {
                    if self.state.editing_second { ri == i } else { ti == i }
                }
                None => false,
            };
            draw_tactile_card(
                &ctx, bx, by, bw, bh, 12.0,
                if selected { "#e8f5e9" } else { "#ffffff" },
                if selected { "#a5d6a7" } else { "#cfd8dc" },
            );
            // Эмодзи слева
            ctx.set_font(&format!("24px {}", EMOJI_FONT));
            let _ = ctx.fill_text(card.emoji, bx + 12.0, by + bh / 2.0 + 9.0);
            // Подпись справа — умный перенос
            ctx.set_fill_style_str("#263238");
            ctx.set_font("bold 13px Arial");
            draw_wrapped_text(&ctx, card.name, bx + 46.0 + (bw - 58.0) / 2.0, by + bh / 2.0, bw - 58.0, 15.0);
        }

        // Зелёная кнопка запуска «Запустить расписание ▶»
        let (lx, ly, lw2, lh) = self.launch_btn_rect();
        let press = self.btn_press[2];
        let scale = 1.0 - press * 0.06;
        ctx.save();
        let _ = ctx.translate(lx + lw2 / 2.0, ly + lh / 2.0);
        let _ = ctx.scale(scale, scale);
        draw_tactile_card(&ctx, -lw2 / 2.0, -lh / 2.0, lw2, lh, 16.0, "#a5d6a7", "#66bb6a");
        ctx.set_fill_style_str("#1b5e20");
        ctx.set_font(&format!("bold 18px {}", EMOJI_FONT));
        let btn_label = "Запустить расписание ▶";
        let blw = text_width(&ctx, btn_label);
        let _ = ctx.fill_text(btn_label, -blw / 2.0, 7.0);
        ctx.restore();
    }

    /// Режим «Алгоритмы»: пошаговые бытовые цепочки (мытьё рук, туалет,
    /// чистка зубов, душ). Ребёнок нажимает шаги строго по порядку: каждый
    /// выполненный шаг отмечается зелёной галочкой и озвучивается следующий;
    /// после 2 ошибок не по порядку — мягкая зелёная подсветка нужного шага.
    fn draw_algorithms(&mut self) {
        let ctx = self.ctx.clone();

        // Переключатель алгоритмов: четыре тактильные капсулы под контролом
        let titles = ["Мыть руки", "Туалет", "Зубы", "Душ"];
        for (i, t) in titles.iter().enumerate() {
            let (bx, by, bw, bh) = self.algo_tab_rect(i);
            let active = self.state.algo_idx == i;
            draw_tactile_card(
                &ctx, bx, by, bw, bh, 12.0,
                if active { "#1976d2" } else { "#ffffff" },
                if active { "#0d47a1" } else { "#cfd8dc" },
            );
            ctx.set_fill_style_str(if active { "#ffffff" } else { "#546e7a" });
            ctx.set_font("bold 13px Arial");
            let tw = text_width(&ctx, t);
            let _ = ctx.fill_text(t, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
        }

        // Заголовок цепочки и вопрос
        let chain = &ALGO_CHAINS[self.state.algo_idx];
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 17px Arial");
        let q = format!("{} — нажимай шаги по порядку", chain.title);
        let qw = text_width(&ctx, &q);
        let _ = ctx.fill_text(&q, (CANVAS_W - qw) / 2.0, 196.0);

        // Сетка шагов 2 колонки × 3 ряда
        for i in 0..6 {
            let (x, y, w, h) = self.algo_step_rect(i);
            let done = (i as u32) < self.state.algo_done;
            // Подсказка после 2 ошибок: следующий шаг мягко подсвечен зелёным
            let is_hint = self.state.hint_active && i as u32 == self.state.algo_done;
            draw_tactile_card(
                &ctx, x, y, w, h, 14.0,
                if done { "#e8f5e9" } else { "#ffffff" },
                if done { "#a5d6a7" } else { "#cfd8dc" },
            );
            // Цветной эмодзи шага сверху по центру
            ctx.set_font(&format!("34px {}", EMOJI_FONT));
            let ew = text_width(&ctx, chain.steps[i].emoji);
            let _ = ctx.fill_text(chain.steps[i].emoji, x + (w - ew) / 2.0, y + 46.0);
            // Подпись шага — умный перенос, не вылезает за карточку
            ctx.set_fill_style_str(if done { "#2e7d32" } else { "#263238" });
            ctx.set_font("bold 14px Arial");
            draw_wrapped_text(&ctx, chain.steps[i].name, x + w / 2.0, y + h - 30.0, w - 20.0, 16.0);
            // Номер шага в кружке слева сверху
            ctx.begin_path();
            let _ = ctx.arc(x + 24.0, y + 24.0, 13.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str(if done { "#66bb6a" } else { "#cfd8dc" });
            ctx.fill();
            ctx.set_fill_style_str("#ffffff");
            ctx.set_font("bold 13px Arial");
            let n = format!("{}", i + 1);
            let nw = text_width(&ctx, &n);
            let _ = ctx.fill_text(&n, x + 24.0 - nw / 2.0, y + 29.0);
            // Галочка справа при выполнении
            if done {
                self.draw_check(x + w - 30.0, y + 26.0);
            }
            // Мягкая зелёная рамка подсказки на следующем шаге
            if is_hint {
                ctx.begin_path();
                round_rect(&ctx, x, y, w, h, 14.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
        }
    }

    /// Режим «Мой день»: выбор времени суток + цепочка из 4 шагов.
    /// Нажатие по порядку отмечает шаги галочкой; вся цепочка — звезда.
    fn draw_my_day(&mut self) {
        let ctx = self.ctx.clone();

        // Переключатель времени суток (три тактильные капсулы под контролом режимов)
        let tod_labels = [TimeOfDay::Morning, TimeOfDay::Day, TimeOfDay::Evening];
        for (i, t) in tod_labels.iter().enumerate() {
            let (bx, by, bw, bh) = self.tod_rect(i);
            let active = self.state.tod == *t;
            draw_tactile_card(
                &ctx, bx, by, bw, bh, 12.0,
                if active { "#1976d2" } else { "#ffffff" },
                if active { "#0d47a1" } else { "#cfd8dc" },
            );
            ctx.set_fill_style_str(if active { "#ffffff" } else { "#546e7a" });
            ctx.set_font("bold 15px Arial");
            let tw = text_width(&ctx, t.label());
            let _ = ctx.fill_text(t.label(), bx + (bw - tw) / 2.0, by + bh / 2.0 + 6.0);
        }

        // Цепочка дел текущего времени суток
        let chain_idx = match self.state.tod {
            TimeOfDay::Morning => 0,
            TimeOfDay::Day => 1,
            TimeOfDay::Evening => 2,
        };
        let chain = &DAY_CHAINS[chain_idx];

        // Вопрос сверху цепочки
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 16px Arial");
        let q = format!("Дела по порядку: {}", self.state.tod.label().to_lowercase());
        let qw = text_width(&ctx, &q);
        let _ = ctx.fill_text(&q, (CANVAS_W - qw) / 2.0, 210.0);

        for i in 0..4 {
            let (x, y, w, h) = self.step_rect(i);
            let done = (i as u32) < self.state.done_steps;
            // Подсказка после 2 ошибок: следующий шаг мягко подсвечен зелёным
            let is_hint = self.state.hint_active && i as u32 == self.state.done_steps;
            draw_tactile_card(
                &ctx, x, y, w, h, 14.0,
                if done { "#e8f5e9" } else { "#ffffff" },
                if done { "#a5d6a7" } else { "#cfd8dc" },
            );
            // Номер шага в кружке слева
            ctx.begin_path();
            let _ = ctx.arc(x + 34.0, y + h / 2.0, 16.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str(if done { "#66bb6a" } else { "#cfd8dc" });
            ctx.fill();
            ctx.set_fill_style_str("#ffffff");
            ctx.set_font("bold 15px Arial");
            let n = format!("{}", i + 1);
            let nw = text_width(&ctx, &n);
            let _ = ctx.fill_text(&n, x + 34.0 - nw / 2.0, y + h / 2.0 + 6.0);
            // Название дела — умный перенос, не вылезает за карточку
            ctx.set_fill_style_str(if done { "#2e7d32" } else { "#263238" });
            ctx.set_font("bold 19px Arial");
            draw_wrapped_text(&ctx, chain.steps[i], x + w / 2.0 + 24.0, y + h / 2.0, w - 110.0, 16.0);
            // Галочка справа при выполнении
            if done {
                self.draw_check(x + w - 40.0, y + h / 2.0);
            }
            // Мягкая зелёная рамка подсказки на следующем шаге
            if is_hint {
                ctx.begin_path();
                round_rect(&ctx, x, y, w, h, 14.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
        }
    }

    /// Зелёная галочка в круге (cx, cy) — спокойная отметка выполнения
    fn draw_check(&self, cx: f64, cy: f64) {
        let ctx = self.ctx.clone();
        ctx.begin_path();
        let _ = ctx.arc(cx, cy, 18.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#66bb6a");
        ctx.fill();
        ctx.set_stroke_style_str("#ffffff");
        ctx.set_line_width(4.0);
        ctx.set_line_cap("round".into());
        ctx.begin_path();
        ctx.move_to(cx - 8.0, cy);
        ctx.line_to(cx - 2.0, cy + 7.0);
        ctx.line_to(cx + 9.0, cy - 7.0);
        ctx.stroke();
    }

    /// Прямоугольник кнопки времени суток i (Утро/День/Вечер)
    fn tod_rect(&self, i: usize) -> (f64, f64, f64, f64) {
        let bw = 120.0;
        let gap = 14.0;
        let total = bw * 3.0 + gap * 2.0;
        let start_x = (CANVAS_W - total) / 2.0;
        (start_x + i as f64 * (bw + gap), 130.0, bw, 40.0)
    }

    fn draw_message(&mut self) {
        if let Some(msg) = &self.state.message {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str(if msg.contains("Отлично") || msg.contains("Правильно") {
                "#2e7d32"
            } else {
                "#e65100"
            });
            // Сообщение может содержать «⭐» — цветной эмодзи-шрифт
            ctx.set_font(&format!("bold 22px {}", EMOJI_FONT));
            let mw = text_width(&ctx, msg);
            let _ = ctx.fill_text(msg, (CANVAS_W - mw) / 2.0, 700.0);
        }
    }

    // ---------- Логика ----------

    pub fn on_mouse_down(&mut self, x: f64, y: f64) {
        // Модальное окно подсказки открыто — любое нажатие закрывает его
        if self.show_help {
            self.show_help = false;
            // Останавливаем озвучку правил, чтобы фраза не звучала поверх задания
            crate::common::stop_speech();
            return;
        }

        // Кнопка «?» — открыть подсказку
        let (hbx, hby, hbw, hbh) = help_button_rect();
        if point_in_rect(x, y, hbx, hby, hbw, hbh) {
            self.show_help = true;
            // Озвучиваем правила модального окна «Как играть?»
            crate::common::speak(
                "Сначала сделай одно дело, потом нажми на следующее — так день становится понятным. В режиме «Мой день» отмечай шаги по порядку: утро, день, вечер. Во вкладке «Конструктор» собери своё расписание: выбери дело в слот СНАЧАЛА и награду в слот ПОТОМ из готовых карточек, затем нажми «Запустить расписание». Во вкладке «Алгоритмы» нажимай шаги бытовых цепочек по порядку: мытьё рук, туалет, чистка зубов и душ. Кнопка «?» напомнит правила.",
                Self::sound_on(),
            );
            return;
        }

        // Кнопка «Меню»
        let (mbx, mby, mbw, mbh) = menu_button_rect();
        if point_in_rect(x, y, mbx, mby, mbw, mbh) {
            self.menu_requested = true;
            return;
        }

        // Переключатель режимов (единый сегментированный контрол, 4 вкладки)
        for (i, m) in [
            Mode::FirstThen,
            Mode::MyDay,
            Mode::Constructor,
            Mode::Algorithms,
        ]
        .iter()
        .enumerate()
        {
            let (bx, by, bw, bh) = segmented_rect(i, 4);
            if point_in_rect(x, y, bx, by, bw, bh) {
                if self.state.mode != *m {
                    self.state.mode = *m;
                    self.state.wrong_streak = 0;
                    self.state.hint_active = false;
                    self.next_round_at = None;
                    self.new_round();
                }
                return;
            }
        }

        // Пауза показа результата: всё заблокировано от повторного нажатия
        if self.next_round_at.is_some() {
            return;
        }

        match self.state.mode {
            Mode::FirstThen => {
                // Конструктор: пара выбрана — показываем именно её
                if let Some((ti, ri)) = self.state.custom_pair {
                    // Карточка «Сначала» — отметить первое дело
                    if !self.state.first_done && point_in_rect(x, y, self.first_card_rect().0, self.first_card_rect().1, self.first_card_rect().2, self.first_card_rect().3) {
                        self.btn_press[0] = 1.0;
                        self.state.first_done = true;
                        self.state.wrong_streak = 0;
                        return;
                    }
                    // Карточка «Потом» — доступна только после первого дела
                    if self.state.first_done && point_in_rect(x, y, self.second_card_rect().0, self.second_card_rect().1, self.second_card_rect().2, self.second_card_rect().3) {
                        self.btn_press[1] = 1.0;
                        // Озвучка выбранной пары при завершении
                        crate::common::speak(
                            &format!("Сначала: {}, потом: {}", TASK_CARDS[ti].name, REWARD_CARDS[ri].name),
                            Self::sound_on(),
                        );
                        self.on_success();
                        return;
                    }
                    // Нажатие мимо карточек — мягкая подсказка без негатива
                    if !self.state.first_done {
                        self.on_wrong();
                    }
                    return;
                }
                // Карточка «Сначала» — отметить первое дело
                if !self.state.first_done && point_in_rect(x, y, self.first_card_rect().0, self.first_card_rect().1, self.first_card_rect().2, self.first_card_rect().3) {
                    self.btn_press[0] = 1.0;
                    self.state.first_done = true;
                    self.state.wrong_streak = 0;
                    return;
                }
                // Карточка «Потом» — доступна только после первого дела
                if self.state.first_done && point_in_rect(x, y, self.second_card_rect().0, self.second_card_rect().1, self.second_card_rect().2, self.second_card_rect().3) {
                    self.btn_press[1] = 1.0;
                    self.on_success();
                    return;
                }
                // Нажатие мимо карточек — мягкая подсказка без негатива
                if !self.state.first_done {
                    self.on_wrong();
                }
            }
            Mode::MyDay => {
                // Переключатель времени суток
                for i in 0..3 {
                    let (bx, by, bw, bh) = self.tod_rect(i);
                    if point_in_rect(x, y, bx, by, bw, bh) {
                        let tod = match i {
                            0 => TimeOfDay::Morning,
                            1 => TimeOfDay::Day,
                            _ => TimeOfDay::Evening,
                        };
                        if self.state.tod != tod {
                            self.state.tod = tod;
                            self.state.wrong_streak = 0;
                            self.state.hint_active = false;
                            self.next_round_at = None;
                            self.new_round();
                        }
                        return;
                    }
                }
                // Шаги цепочки: нажатие по порядку отмечает следующий шаг
                let next = self.state.done_steps as usize;
                if next < 4 {
                    let (sx, sy, sw, sh) = self.step_rect(next);
                    if point_in_rect(x, y, sx, sy, sw, sh) {
                        self.state.done_steps += 1;
                        self.state.wrong_streak = 0;
                        self.state.hint_active = false;
                        if self.state.done_steps >= 4 {
                            // Вся цепочка выполнена — звезда и новый раунд
                            self.on_success();
                        }
                        return;
                    }
                }
                // Нажатие не по следующему шагу — мягкая подсказка
                self.on_wrong();
            }
            Mode::Constructor => {
                // Слот «СНАЧАЛА» — переключить активный выбор на дело
                let (x1, y1, w1, h1) = self.slot_first_rect();
                if point_in_rect(x, y, x1, y1, w1, h1) {
                    self.state.editing_second = false;
                    return;
                }
                // Слот «ПОТОМ» — переключить активный выбор на награду
                let (x2, y2, w2, h2) = self.slot_second_rect();
                if point_in_rect(x, y, x2, y2, w2, h2) {
                    self.state.editing_second = true;
                    return;
                }
                // Карточки библиотеки: запись в активный слот
                for i in 0..8 {
                    let (bx, by, bw, bh) = self.lib_card_rect(i);
                    if point_in_rect(x, y, bx, by, bw, bh) {
                        let mut pair = self.state.custom_pair.unwrap_or((0, 0));
                        if self.state.editing_second {
                            pair.1 = i;
                        } else {
                            pair.0 = i;
                            // Удобство в два касания: после выбора дела
                            // фокус автоматически переходит на слот «ПОТОМ»
                            self.state.editing_second = true;
                        }
                        self.state.custom_pair = Some(pair);
                        return;
                    }
                }
                // Кнопка запуска расписания
                let (lx, ly, lw2, lh) = self.launch_btn_rect();
                if point_in_rect(x, y, lx, ly, lw2, lh) {
                    if let Some((ti, ri)) = self.state.custom_pair {
                        self.btn_press[2] = 1.0;
                        // Сохраняем выбранную пару и запускаем режим FirstThen
                        self.state.mode = Mode::FirstThen;
                        self.state.first_done = false;
                        self.state.wrong_streak = 0;
                        self.state.hint_active = false;
                        self.next_round_at = None;
                        crate::common::speak(
                            &format!("Сначала: {}, потом: {}", TASK_CARDS[ti].name, REWARD_CARDS[ri].name),
                            Self::sound_on(),
                        );
                    } else {
                        self.set_message("Сначала выбери дело и награду!");
                        crate::common::speak("Сначала выбери дело и награду", Self::sound_on());
                    }
                    return;
                }
            }
            Mode::Algorithms => {
                // Переключатель алгоритма (Мыть руки/Туалет/Зубы/Душ)
                for i in 0..4 {
                    let (bx, by, bw, bh) = self.algo_tab_rect(i);
                    if point_in_rect(x, y, bx, by, bw, bh) {
                        if self.state.algo_idx != i {
                            self.state.algo_idx = i;
                            self.state.wrong_streak = 0;
                            self.state.hint_active = false;
                            self.next_round_at = None;
                            self.new_round();
                        }
                        return;
                    }
                }
                // Шаги цепочки: нажатие строго по порядку отмечает следующий
                let next = self.state.algo_done as usize;
                if next < 6 {
                    let (sx, sy, sw, sh) = self.algo_step_rect(next);
                    if point_in_rect(x, y, sx, sy, sw, sh) {
                        self.state.algo_done += 1;
                        self.state.wrong_streak = 0;
                        self.state.hint_active = false;
                        if self.state.algo_done >= 6 {
                            // Вся цепочка выполнена — звезда и новый раунд
                            self.on_success();
                        } else {
                            // Озвучиваем следующий шаг цепочки
                            let step = &ALGO_CHAINS[self.state.algo_idx].steps[self.state.algo_done as usize];
                            crate::common::speak(
                                &format!("Шаг {}. {}", self.state.algo_done + 1, step.name),
                                Self::sound_on(),
                            );
                        }
                        return;
                    }
                }
                // Нажатие не по следующему шагу — мягкая подсказка
                self.on_wrong();
            }
        }
    }

    pub fn on_mouse_move(&mut self, _x: f64, _y: f64) {}
    pub fn on_mouse_up(&mut self) {}

    /// Кадр: анимации + отрисовка
    pub fn tick_with(&mut self, shared: &mut crate::SharedRef) {
        let now_ms = js_sys::Date::now();
        let dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);
        self.last_frame_ms = now_ms;

        // Автоскрытие сообщения
        if let Some(until) = self.state.msg_until {
            if now_ms >= until {
                self.state.message = None;
                self.state.msg_until = None;
            }
        }

        // Пауза показа результата истекла — новый раунд
        if let Some(at) = self.next_round_at {
            if now_ms >= at {
                self.new_round();
            }
        }

        // Сжатие кнопок
        for press in self.btn_press.iter_mut() {
            if *press > 0.01 {
                *press *= (-8.0 * dt).exp();
            } else {
                *press = 0.0;
            }
        }

        // +1 к общему счёту
        if self.score_bump_requested {
            self.score_bump_requested = false;
            shared.score.bump();
        }

        self.draw_with(shared);
    }

    /// Отладочная информация
    pub fn debug_info(&self) -> String {
        format!(
            "mode={:?}|pair={}|steps={}|score={}|custom={:?}|algo={}|algo_done={}|msg={}",
            self.state.mode,
            self.state.pair_idx,
            self.state.done_steps,
            self.state.score,
            self.state.custom_pair,
            self.state.algo_idx,
            self.state.algo_done,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}