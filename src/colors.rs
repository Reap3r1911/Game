//! Раздел «Цвета»: базовые цвета, оттенки и смешивание красок.
//! Спокойный тренажёр для детей с РАС: без резких звуков и вспышек,
//! после 2 ошибок подряд — мягкая подсветка правильного варианта.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

/// Подуровень тренажёра
#[derive(Clone, Copy, PartialEq, Debug)]
enum SubLevel {
    Basic,     // базовые цвета: карточка-якорь (предмет + название)
    Shades,    // оттенки и предметы: выбрать предмет заданного цвета
    Mixing,    // смешивание красок: два полупрозрачных круга -> итоговый цвет
}

impl SubLevel {
    fn label(&self) -> &'static str {
        match self {
            SubLevel::Basic => "1. Цвета",
            // Название вкладки буквально соответствует сути задания
            // (цвет -> предмет), без противоречий для детей с РАС
            SubLevel::Shades => "2. Найди по цвету",
            SubLevel::Mixing => "3. Смешивание",
        }
    }

    /// Текст подсказки «Как играть?» — соответствует активному подуровню
    fn help_text(self) -> &'static str {
        match self {
            SubLevel::Basic => "Посмотри на предмет сверху и выбери карточку с правильным названием его цвета. Если ошибёшься — ничего страшного, правильная карточка подсветится сама. Кнопка «?» напомнит правила.",
            SubLevel::Shades => "Посмотри на цвет сверху и найди среди карточек предмет такого же цвета. Если ошибёшься — ничего страшного, правильная карточка подсветится сама. Кнопка «?» напомнит правила.",
            SubLevel::Mixing => "Смешай две краски: посмотри на два круга сверху и выбери карточку с цветом, который получится при смешивании. Если ошибёшься — ничего страшного, правильная карточка подсветится сама. Кнопка «?» напомнит правила.",
        }
    }
}

/// Базовый цвет с якорями-предметами (3 разных эмодзи на цвет)
struct ColorDef {
    hex: &'static str,
    name: &'static str,
    /// Предметы-якоря: в раунде выбирается один случайный (не мерцает
    /// при перерисовке — хранится в State.task_emoji)
    emojis: [&'static str; 3],
}

const BASIC_COLORS: [ColorDef; 10] = [
    ColorDef { hex: "#e53935", name: "Красный", emojis: ["🍎", "🍓", "🐞"] },
    ColorDef { hex: "#1e88e5", name: "Синий", emojis: ["🌊", "🐳", "🫐"] },
    ColorDef { hex: "#fdd835", name: "Жёлтый", emojis: ["☀️", "🍌", "🍋"] },
    ColorDef { hex: "#43a047", name: "Зелёный", emojis: ["🌿", "🐸", "🥒"] },
    ColorDef { hex: "#fb8c00", name: "Оранжевый", emojis: ["🍊", "🥕", "🦊"] },
    ColorDef { hex: "#8e24aa", name: "Фиолетовый", emojis: ["🍇", "🍆", "👾"] },
    ColorDef { hex: "#29b6f6", name: "Голубой", emojis: ["💎", "🧊", "🐬"] },
    ColorDef { hex: "#f06292", name: "Розовый", emojis: ["🌸", "🦩", "🐷"] },
    ColorDef { hex: "#8d6e63", name: "Коричневый", emojis: ["🐻", "🍫", "🌰"] },
    ColorDef { hex: "#78909c", name: "Серый", emojis: ["🐘", "🐨", "🪨"] },
];

/// Пара для смешивания: (цвет A, цвет B, итог, название итога)
struct MixDef {
    a: &'static str,
    b: &'static str,
    result: &'static str,
    /// Название итогового цвета — нигде не появляется слово «Другой»
    result_name: &'static str,
}

const MIXES: [MixDef; 7] = [
    MixDef { a: "#1e88e5", b: "#fdd835", result: "#43a047", result_name: "Зелёный" },
    MixDef { a: "#e53935", b: "#fdd835", result: "#fb8c00", result_name: "Оранжевый" },
    MixDef { a: "#e53935", b: "#1e88e5", result: "#8e24aa", result_name: "Фиолетовый" },
    MixDef { a: "#43a047", b: "#fdd835", result: "#c0ca33", result_name: "Салатовый" },
    MixDef { a: "#e53935", b: "#ffffff", result: "#f06292", result_name: "Розовый" },
    MixDef { a: "#1e88e5", b: "#ffffff", result: "#29b6f6", result_name: "Голубой" },
    MixDef { a: "#e53935", b: "#43a047", result: "#8d6e63", result_name: "Коричневый" },
];

/// Вариант ответа (карточка)
#[derive(Clone)]
struct OptionCard {
    hex: &'static str,
    label: &'static str, // название цвета или пустая строка
}

/// Состояние раздела
struct State {
    level: SubLevel,
    /// Индекс правильного варианта в options
    correct_idx: usize,
    options: Vec<OptionCard>,
    /// Для смешивания: два исходных цвета и итог
    mix_a: &'static str,
    mix_b: &'static str,
    message: Option<String>,
    msg_until: Option<f64>,
    wrong_streak: u32,
    hint_active: bool,
    score: u32,
    /// Последний загаданный цвет — чтобы один и тот же цвет не выпадал
    /// подряд во всех 3 подуровнях
    last_hex: Option<&'static str>,
    /// Колода (Shuffle Bag) индексов для выбора без повторов подряд:
    /// пока колода пуста — заполняется числами 0..len и перемешивается
    deck: Vec<usize>,
    /// Последний извлечённый из колоды индекс — верхний элемент новой
    /// колоды не должен с ним совпадать
    last_item_idx: Option<usize>,
    /// Выбранный эмодзи-якорь текущего раунда (хранится, чтобы не мерцал
    /// при перерисовке кадров)
    task_emoji: &'static str,
}

/// Приложение раздела «Цвета»
pub struct ColorsApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    rng: Rng,
    btn_press: [f64; 3],
    last_frame_ms: f64,
    /// Пауза показа результата после верного ответа (1 секунда):
    /// карточки заблокированы от повторного нажатия, правильный вариант
    /// подсвечен зелёным; по истечении таймера — новый раунд
    next_round_at: Option<f64>,
    /// Запрос +1 к общему счёту звёзд
    pub score_bump_requested: bool,
    /// Запрос возврата в меню
    pub menu_requested: bool,
    /// Запрос перехода в другой раздел (0=Время, 1=Цвета, 2=Органы)
    pub goto_section: Option<usize>,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,
}

impl ColorsApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            state: State {
                level: SubLevel::Basic,
                correct_idx: 0,
                options: Vec::new(),
                mix_a: "",
                mix_b: "",
                message: None,
                msg_until: None,
                wrong_streak: 0,
                hint_active: false,
                score: 0,
                last_hex: None,
                deck: Vec::new(),
                last_item_idx: None,
                task_emoji: "",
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

    /// Извлечение индекса из колоды (Shuffle Bag): без повторов подряд.
    /// Если колода пуста — заполняется числами 0..len и перемешивается
    /// алгоритмом Фишера-Йетса; если верхний элемент совпадает с
    /// last_item_idx (и len > 1) — меняется местами с первым элементом.
    fn next_from_deck(&mut self, len: usize) -> usize {
        if self.state.deck.is_empty() {
            self.state.deck = (0..len).collect();
            // Алгоритм Фишера-Йетса
            for i in (1..len).rev() {
                let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
                self.state.deck.swap(i, j);
            }
            // Верхний элемент (последний) не должен совпадать с прошлым
            if len > 1 {
                if let Some(last) = self.state.last_item_idx {
                    if *self.state.deck.last().unwrap() == last {
                        self.state.deck.swap(0, len - 1);
                    }
                }
            }
        }
        let idx = self.state.deck.pop().unwrap_or(0);
        self.state.last_item_idx = Some(idx);
        idx
    }

    /// Новый пример под текущий подуровень.
    /// Выбор цвета/рецепта идёт через колоду (Shuffle Bag) — один и тот же
    /// элемент не повторяется подряд; эмодзи-якорь выбирается случайно и
    /// сохраняется в State, чтобы не мерцать при перерисовке кадров.
    fn new_round(&mut self) {
        self.state.message = None;
        self.state.msg_until = None;
        self.state.hint_active = false;
        self.next_round_at = None;
        self.state.options.clear();
        match self.state.level {
            SubLevel::Basic => {
                // Показываем крупный цвет + предмет-якорь; ребёнок выбирает
                // карточку с правильным названием цвета из трёх
                let correct = self.next_from_deck(BASIC_COLORS.len());
                self.state.last_hex = Some(BASIC_COLORS[correct].hex);
                // Случайный эмодзи-якорь (сохраняется — не мерцает)
                self.state.task_emoji = BASIC_COLORS[correct].emojis[self.rng.next_u32() as usize % 3];
                let mut idxs = vec![correct];
                while idxs.len() < 3 {
                    let c = self.rng.next_u32() as usize % BASIC_COLORS.len();
                    if !idxs.contains(&c) {
                        idxs.push(c);
                    }
                }
                // Перемешиваем
                for i in (1..3).rev() {
                    let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
                    idxs.swap(i, j);
                }
                self.state.correct_idx = idxs.iter().position(|&c| c == correct).unwrap_or(0);
                for &c in idxs.iter() {
                    self.state.options.push(OptionCard {
                        hex: BASIC_COLORS[c].hex,
                        label: BASIC_COLORS[c].name,
                    });
                }
                // Озвучка задания: вопрос (один раз на раунд)
                crate::common::speak("Какого это цвета?", Self::sound_on());
            }
            SubLevel::Shades => {
                // Выбираем предмет заданного цвета среди трёх карточек-предметов.
                // Каждый предмет привязан к своему цвету (якорь из Basic).
                let correct = self.next_from_deck(BASIC_COLORS.len());
                self.state.last_hex = Some(BASIC_COLORS[correct].hex);
                // Случайный эмодзи-якорь правильного цвета (сохраняется)
                self.state.task_emoji = BASIC_COLORS[correct].emojis[self.rng.next_u32() as usize % 3];
                let mut idxs = vec![correct];
                while idxs.len() < 3 {
                    let c = self.rng.next_u32() as usize % BASIC_COLORS.len();
                    if !idxs.contains(&c) {
                        idxs.push(c);
                    }
                }
                for i in (1..3).rev() {
                    let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
                    idxs.swap(i, j);
                }
                self.state.correct_idx = idxs.iter().position(|&c| c == correct).unwrap_or(0);
                for &c in idxs.iter() {
                    // На карточках — эмодзи предмета этого цвета (случайный из 3)
                    let emoji = BASIC_COLORS[c].emojis[self.rng.next_u32() as usize % 3];
                    self.state.options.push(OptionCard {
                        hex: BASIC_COLORS[c].hex,
                        label: emoji,
                    });
                }
                // Озвучка задания: название загаданного цвета
                crate::common::speak(
                    &format!("Найди предмет {} цвета", BASIC_COLORS[correct].name),
                    Self::sound_on(),
                );
            }
            SubLevel::Mixing => {
                // Два полупрозрачных круга красок; ребёнок выбирает итоговый цвет.
                // Рецепт выбирается через колоду — без повторов подряд.
                let m = self.next_from_deck(MIXES.len());
                self.state.mix_a = MIXES[m].a;
                self.state.mix_b = MIXES[m].b;
                let correct = MIXES[m].result;
                self.state.last_hex = Some(correct);
                // Три варианта итога: правильный + два других из палитры
                let mut results = vec![correct];
                while results.len() < 3 {
                    let c = BASIC_COLORS[(self.rng.next_u32() as usize) % BASIC_COLORS.len()].hex;
                    if !results.contains(&c) {
                        results.push(c);
                    }
                }
                for i in (1..3).rev() {
                    let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
                    results.swap(i, j);
                }
                self.state.correct_idx = results.iter().position(|&c| c == correct).unwrap_or(0);
                for r in results {
                    // Название итога: сначала из рецептов смешивания (нигде нет
                    // слова «Другой»), затем из базовой палитры
                    let label = MIXES
                        .iter()
                        .find(|m| m.result == r)
                        .map(|m| m.result_name)
                        .or_else(|| BASIC_COLORS.iter().find(|c| c.hex == r).map(|c| c.name))
                        .unwrap_or("Цвет");
                    self.state.options.push(OptionCard { hex: r, label });
                }
                // Озвучка задания: вопрос про смешивание
                crate::common::speak("Какой цвет получится?", Self::sound_on());
            }
        }
    }

    fn set_message(&mut self, msg: &str) {
        self.state.message = Some(msg.to_string());
        let keep = msg.contains("Отлично") || msg.contains("Правильно");
        self.state.msg_until = if keep {
            None
        } else {
            Some(js_sys::Date::now() + 1500.0)
        };
    }

    /// Проверка нажатой карточки
    fn check_option(&mut self, idx: usize) {
        if idx == self.state.correct_idx {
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
            // Пауза показа результата: правильный вариант подсвечен зелёным
            // 1 секунду, затем новый раунд (карточки заблокированы)
            self.next_round_at = Some(js_sys::Date::now() + 1000.0);
        } else {
            // Безошибочное обучение: после 2 ошибок — мягкая подсветка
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
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();
        // Фон — динамический цвет неба по погоде + мягкие двухслойные холмы травы
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        crate::common::draw_grass_hills(&ctx);

        crate::menu::draw_clouds(shared);

        self.draw_header();
        self.draw_level_switcher();
        self.draw_task();
        self.draw_options();
        // Жетонная доска «5 шагов до награды» — нижняя полоса экрана
        let ctx = self.ctx.clone();
        draw_token_board(&ctx, self.state.score, CANVAS_W / 2.0, 786.0);
        self.draw_message();

        // Кнопка «Меню» поверх всего
        self.draw_menu_button();
        crate::menu::draw_score_badge(shared);

        // Кнопка подсказки «?» рядом с «🏠» (единый App Bar)
        draw_help_button(&ctx);

        // Модальное окно подсказки — поверх всех элементов экрана
        if self.show_help {
            draw_help_modal(
                &ctx,
                "Как играть?",
                self.state.level.help_text(),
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

    /// Заголовок раздела — в единой верхней панели App Bar (y=16..60),
    /// по центру между кнопкой «🏠» и бейджем звёзд
    fn draw_header(&mut self) {
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 21px Arial");
        let title = "Цвета";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Переключатель подуровней — единый сегментированный контрол
    fn draw_level_switcher(&mut self) {
        let ctx = self.ctx.clone();
        let levels = [SubLevel::Basic, SubLevel::Shades, SubLevel::Mixing];
        let labels: [&str; 3] = [levels[0].label(), levels[1].label(), levels[2].label()];
        let active = match self.state.level {
            SubLevel::Basic => 0,
            SubLevel::Shades => 1,
            SubLevel::Mixing => 2,
        };
        draw_segmented_control(&ctx, &labels, active);
    }

    /// Задание: крупный цвет/предмет или два круга красок
    fn draw_task(&mut self) {
        let ctx = self.ctx.clone();
        match self.state.level {
            SubLevel::Basic => {
                // Светлая полупрозрачная «стеклянная» карточка: цвет фона НЕ
                // выдаёт правильный ответ — ребёнок сопоставляет предмет сверху
                // с цветными карточками снизу. Мягкая тень со смещением +4px.
                let (cx, cy, cw, ch) = (110.0, 200.0, 200.0, 200.0);
                ctx.begin_path();
                round_rect(&ctx, cx, cy + 4.0, cw, ch, 20.0);
                ctx.set_fill_style_str("rgba(176, 190, 197, 0.45)");
                ctx.fill();
                ctx.begin_path();
                round_rect(&ctx, cx, cy, cw, ch, 20.0);
                ctx.set_fill_style_str("rgba(255, 255, 255, 0.85)");
                ctx.fill();
                ctx.set_stroke_style_str("rgba(255, 255, 255, 0.95)");
                ctx.set_line_width(2.0);
                ctx.stroke();
                // Крупный цветной предмет по центру карточки — выбранный в
                // new_round и сохранённый в State (не мерцает при перерисовке).
                // Цветной эмодзи-шрифт — эмодзи отображаются в цвете.
                let label = self.state.task_emoji;
                ctx.set_font(&format!("92px {}", EMOJI_FONT));
                let tw = text_width(&ctx, label);
                let _ = ctx.fill_text(label, cx + (cw - tw) / 2.0, cy + ch / 2.0 + 32.0);

                // Вопрос
                ctx.set_fill_style_str("#37474f");
                ctx.set_font("bold 18px Arial");
                let q = "Какого это цвета?";
                let qw = text_width(&ctx, q);
                let _ = ctx.fill_text(q, (CANVAS_W - qw) / 2.0, 440.0);
            }
            SubLevel::Shades => {
                // Задание: выбери предмет заданного цвета — показываем цветную плашку
                let correct = self.state.options[self.state.correct_idx].clone();
                let (cx, cy, cw, ch) = (110.0, 200.0, 200.0, 200.0);
                // Тактильный цветной блок без серой рамки: мягкий бортик-тень снизу
                draw_tactile_card(&ctx, cx, cy, cw, ch, 20.0, correct.hex, "#b0bec5");

                ctx.set_fill_style_str("#37474f");
                ctx.set_font("bold 18px Arial");
                let q = "Выбери предмет этого цвета";
                let qw = text_width(&ctx, q);
                let _ = ctx.fill_text(q, (CANVAS_W - qw) / 2.0, 440.0);
            }
            SubLevel::Mixing => {
                // Два полупрозрачных круга + знак «+» и «= ?», расставлены
                // по горизонтали с учётом ширины текста (text_width).
                // Белая краска получает тонкую серую обводку — чётко выделяется
                // на фоне неба.
                let cy = 300.0;
                let r = 44.0;
                ctx.save();
                ctx.set_global_alpha(0.75);
                ctx.begin_path();
                let _ = ctx.arc(112.0, cy, r, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(self.state.mix_a);
                ctx.fill();
                if self.state.mix_a == "#ffffff" {
                    ctx.set_stroke_style_str("#b0bec5");
                    ctx.set_line_width(2.0);
                    ctx.stroke();
                }
                ctx.restore();

                // Знак «+» строго по центру между кругами (112+r .. 256-r)
                ctx.set_fill_style_str("#37474f");
                ctx.set_font("bold 40px Arial");
                let plus_w = text_width(&ctx, "+");
                let _ = ctx.fill_text("+", 184.0 - plus_w / 2.0, cy + 14.0);

                ctx.save();
                ctx.set_global_alpha(0.75);
                ctx.begin_path();
                let _ = ctx.arc(256.0, cy, r, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(self.state.mix_b);
                ctx.fill();
                if self.state.mix_b == "#ffffff" {
                    ctx.set_stroke_style_str("#b0bec5");
                    ctx.set_line_width(2.0);
                    ctx.stroke();
                }
                ctx.restore();

                // Знак «= ?» с отступом от правого края экрана
                ctx.set_fill_style_str("#37474f");
                ctx.set_font("bold 40px Arial");
                let _ = ctx.fill_text("= ?", 316.0, cy + 14.0);

                ctx.set_fill_style_str("#37474f");
                ctx.set_font("bold 18px Arial");
                let q = "Какой цвет получится?";
                let qw = text_width(&ctx, q);
                let _ = ctx.fill_text(q, (CANVAS_W - qw) / 2.0, 440.0);
            }
        }
    }

    /// Три карточки-варианта ответа
    fn draw_options(&mut self) {
        let ctx = self.ctx.clone();
        let bw = 105.0;
        let bh = 120.0;
        let gap = 28.0;
        let total = bw * 3.0 + gap * 2.0;
        let start_x = (CANVAS_W - total) / 2.0;
        let by = 470.0;
        for i in 0..3 {
            let bx = start_x + i as f64 * (bw + gap);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.12;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            // Тактильная белая карточка без серой рамки: мягкий бортик-тень снизу
            draw_tactile_card(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0, "#ffffff", "#cfd8dc");
            // Зелёная рамка только при мягкой подсказке ИЛИ во время паузы
            // показа результата (правильный вариант подсвечен 1 секунду)
            let is_hint = self.state.hint_active && i == self.state.correct_idx;
            let is_pause_correct = self.next_round_at.is_some() && i == self.state.correct_idx;
            if is_hint || is_pause_correct {
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
            let opt = &self.state.options[i];
            if self.state.level == SubLevel::Shades {
                // «Оттенки»: НЕ рисуем цветной квадрат внутри карточки — он
                // выдавал бы правильный предмет. Только чистая белая тактильная
                // карточка и крупный предмет (эмодзи) по центру.
                // Цветной эмодзи-шрифт — эмодзи отображаются в цвете.
                ctx.set_font(&format!("52px {}", EMOJI_FONT));
                let tw = text_width(&ctx, opt.label);
                let _ = ctx.fill_text(opt.label, -tw / 2.0, 18.0);
            } else {
                // «Цвета» и «Смешивание»: цветной квадрат + подпись снизу
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0 + 12.0, -bh / 2.0 + 12.0, bw - 24.0, bh - 52.0, 10.0);
                ctx.set_fill_style_str(opt.hex);
                ctx.fill();
                // Подпись (название цвета или эмодзи предмета)
                if !opt.label.is_empty() {
                    ctx.set_fill_style_str("#37474f");
                    let font_size = if opt.label.chars().count() > 2 { 13 } else { 28 };
                    ctx.set_font(&format!("bold {}px Arial", font_size));
                    let tw = text_width(&ctx, opt.label);
                    let _ = ctx.fill_text(opt.label, -tw / 2.0, bh / 2.0 - 14.0);
                }
            }
            ctx.restore();
        }
    }

    fn draw_message(&mut self) {
        if let Some(msg) = &self.state.message {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str(if msg.contains("Отлично") || msg.contains("Правильно") {
                "#2e7d32"
            } else {
                "#e65100"
            });
            ctx.set_font("bold 24px Arial");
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
            // Озвучиваем правила модального окна «Как играть?» (текст активного подуровня)
            crate::common::speak(self.state.level.help_text(), Self::sound_on());
            return;
        }

        // Кнопка «Меню»
        let (mbx, mby, mbw, mbh) = menu_button_rect();
        if point_in_rect(x, y, mbx, mby, mbw, mbh) {
            self.menu_requested = true;
            return;
        }

        // Переключатель подуровней (единый сегментированный контрол)
        let levels = [SubLevel::Basic, SubLevel::Shades, SubLevel::Mixing];
        for (i, lv) in levels.iter().enumerate() {
            let (bx, by, bw, bh) = segmented_rect(i, 3);
            if point_in_rect(x, y, bx, by, bw, bh) {
                if self.state.level != *lv {
                    self.state.level = *lv;
                    self.state.wrong_streak = 0;
                    self.next_round_at = None;
                    // Колода принадлежит предыдущему подуровню — очищаем
                    self.state.deck.clear();
                    self.new_round();
                }
                return;
            }
        }

        // Пауза показа результата: карточки заблокированы от повторного нажатия
        if self.next_round_at.is_some() {
            return;
        }

        // Карточки-варианты
        let obw = 105.0;
        let obh = 120.0;
        let ogap = 28.0;
        let ototal = obw * 3.0 + ogap * 2.0;
        let ostart_x = (CANVAS_W - ototal) / 2.0;
        for i in 0..3 {
            let bx = ostart_x + i as f64 * (obw + ogap);
            if point_in_rect(x, y, bx, 470.0, obw, obh) {
                self.btn_press[i] = 1.0;
                self.check_option(i);
                return;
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
            "level={:?}|score={}|correct={}|msg={}",
            self.state.level,
            self.state.score,
            self.state.correct_idx,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

/// Прямоугольник кнопки «🏠 Меню» — единый App Bar (тактильная, только иконка)
fn menu_button_rect() -> (f64, f64, f64, f64) {
    (16.0, 16.0, 48.0, 44.0)
}