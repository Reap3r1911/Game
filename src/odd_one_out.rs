//! Раздел «Что лишнее?» — когнитивный тренажёр (Блок C ROADMAP).
//! На экране 4 крупные тактильные карточки (сетка 2×2): 3 предмета из одной
//! категории и 1 лишний. Ребёнок выбирает лишний предмет — развитие логики,
//! обобщения и речи.
//! Методика РАС: безошибочное обучение (после 2 ошибок подряд — мягкая зелёная
//! подсветка лишней карточки, без красных крестиков), пауза 1.0с после верного
//! ответа перед следующим раундом, +1 звезда в общий счёт.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

/// Предмет на карточке: цветное эмодзи + подпись для чтения и озвучки
#[derive(Clone, Copy)]
struct Item {
    emoji: &'static str,
    name: &'static str,
}

/// Набор из 4 предметов: три (`items[0..3]`) — из одной категории,
/// `items[3]` — лишний. Порядок карточек перемешивается в State.
struct Set {
    items: [Item; 4],
}

const SETS: [Set; 16] = [
    // Фрукты и овощи (лишний — морковь)
    Set { items: [
        Item { emoji: "🍎", name: "Яблоко" },
        Item { emoji: "🍌", name: "Банан" },
        Item { emoji: "🍇", name: "Виноград" },
        Item { emoji: "🥕", name: "Морковь" },
    ] },
    // Овощи и фрукты (лишний — банан)
    Set { items: [
        Item { emoji: "🥒", name: "Огурец" },
        Item { emoji: "🍅", name: "Помидор" },
        Item { emoji: "🥦", name: "Брокколи" },
        Item { emoji: "🍌", name: "Банан" },
    ] },
    // Ягоды (лишний — огурец)
    Set { items: [
        Item { emoji: "🍓", name: "Клубника" },
        Item { emoji: "🫐", name: "Черника" },
        Item { emoji: "🍒", name: "Вишня" },
        Item { emoji: "🥒", name: "Огурец" },
    ] },
    // Транспорт (лишний — мяч)
    Set { items: [
        Item { emoji: "🚗", name: "Машинка" },
        Item { emoji: "🚌", name: "Автобус" },
        Item { emoji: "✈️", name: "Самолёт" },
        Item { emoji: "⚽", name: "Мяч" },
    ] },
    // Животные (лишний — трактор)
    Set { items: [
        Item { emoji: "🐱", name: "Кот" },
        Item { emoji: "🐶", name: "Собака" },
        Item { emoji: "🐰", name: "Заяц" },
        Item { emoji: "🚜", name: "Трактор" },
    ] },
    // Одежда (лишний — яблоко)
    Set { items: [
        Item { emoji: "🧥", name: "Куртка" },
        Item { emoji: "👕", name: "Футболка" },
        Item { emoji: "🧣", name: "Шарф" },
        Item { emoji: "🍎", name: "Яблоко" },
    ] },
    // Еда (лишний — кукла)
    Set { items: [
        Item { emoji: "🍞", name: "Хлеб" },
        Item { emoji: "🥛", name: "Молоко" },
        Item { emoji: "🍪", name: "Печенье" },
        Item { emoji: "🧸", name: "Кукла" },
    ] },
    // Посуда (лишний — мяч)
    Set { items: [
        Item { emoji: "🍽️", name: "Тарелка" },
        Item { emoji: "🥄", name: "Ложка" },
        Item { emoji: "🫖", name: "Чайник" },
        Item { emoji: "⚽", name: "Мяч" },
    ] },
    // Игрушки (лишний — чайник)
    Set { items: [
        Item { emoji: "🧸", name: "Мишка" },
        Item { emoji: "🪀", name: "Йо-йо" },
        Item { emoji: "🧩", name: "Пазл" },
        Item { emoji: "🫖", name: "Чайник" },
    ] },
    // Зима (лишний — летний зонт)
    Set { items: [
        Item { emoji: "⛄", name: "Снеговик" },
        Item { emoji: "🎿", name: "Лыжи" },
        Item { emoji: "🧣", name: "Шарф" },
        Item { emoji: "☂️", name: "Зонт" },
    ] },
    // Лето (лишний — санки)
    Set { items: [
        Item { emoji: "☀️", name: "Солнце" },
        Item { emoji: "🍉", name: "Арбуз" },
        Item { emoji: "🏖️", name: "Пляж" },
        Item { emoji: "🛷", name: "Санки" },
    ] },
    // Домашние животные (лишний — лев)
    Set { items: [
        Item { emoji: "🐱", name: "Кот" },
        Item { emoji: "🐄", name: "Корова" },
        Item { emoji: "🐑", name: "Овца" },
        Item { emoji: "🦁", name: "Лев" },
    ] },
    // Овощи (лишний — груша)
    Set { items: [
        Item { emoji: "🥕", name: "Морковь" },
        Item { emoji: "🥒", name: "Огурец" },
        Item { emoji: "🍅", name: "Помидор" },
        Item { emoji: "🍐", name: "Груша" },
    ] },
    // Фрукты (лишний — огурец)
    Set { items: [
        Item { emoji: "🍎", name: "Яблоко" },
        Item { emoji: "🍊", name: "Апельсин" },
        Item { emoji: "🍉", name: "Арбуз" },
        Item { emoji: "🥒", name: "Огурец" },
    ] },
    // Обувь (лишний — чайник)
    Set { items: [
        Item { emoji: "👟", name: "Кроссовок" },
        Item { emoji: "👢", name: "Сапог" },
        Item { emoji: "🩴", name: "Шлёпка" },
        Item { emoji: "🫖", name: "Чайник" },
    ] },
    // Овощи (лишний — мяч)
    Set { items: [
        Item { emoji: "🥦", name: "Брокколи" },
        Item { emoji: "🌽", name: "Кукуруза" },
        Item { emoji: "🥔", name: "Картошка" },
        Item { emoji: "⚽", name: "Мяч" },
    ] },
];

/// Состояние раздела
struct State {
    /// Индекс текущего набора (0..SETS.len())
    set_idx: usize,
    /// Перемешанный порядок карточек (индексы 0..4); лишний — исходный 3-й
    order: [usize; 4],
    message: Option<String>,
    msg_until: Option<f64>,
    wrong_streak: u32,
    hint_active: bool,
    score: u32,
    /// Колода (Shuffle Bag) индексов наборов — без повторов подряд
    deck: Vec<usize>,
    last_set: Option<usize>,
}

/// Приложение раздела «Что лишнее?»
pub struct OddOneOutApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    rng: Rng,
    btn_press: [f64; 4],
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

impl OddOneOutApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            state: State {
                set_idx: 0,
                order: [0, 1, 2, 3],
                message: None,
                msg_until: None,
                wrong_streak: 0,
                hint_active: false,
                score: 0,
                deck: Vec::new(),
                last_set: None,
            },
            rng: Rng((js_sys::Date::now() as u32).max(1)),
            btn_press: [0.0; 4],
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

    /// Извлечение индекса набора из колоды (Shuffle Bag): без повторов подряд
    fn next_from_deck(&mut self, len: usize) -> usize {
        if self.state.deck.is_empty() {
            self.state.deck = (0..len).collect();
            for i in (1..len).rev() {
                let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
                self.state.deck.swap(i, j);
            }
            if len > 1 {
                if let Some(last) = self.state.last_set {
                    if *self.state.deck.last().unwrap() == last {
                        self.state.deck.swap(0, len - 1);
                    }
                }
            }
        }
        let idx = self.state.deck.pop().unwrap_or(0);
        self.state.last_set = Some(idx);
        idx
    }

    /// Новый раунд: набор из колоды + перемешанные позиции карточек
    fn new_round(&mut self) {
        self.state.message = None;
        self.state.msg_until = None;
        self.state.hint_active = false;
        self.next_round_at = None;
        self.state.set_idx = self.next_from_deck(SETS.len());
        // Перемешиваем позиции четырёх карточек (Фишер–Йетс)
        self.state.order = [0, 1, 2, 3];
        for i in (1..4).rev() {
            let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
            self.state.order.swap(i, j);
        }
        // Озвучка задания: «Найди, что лишнее!» (один раз на раунд)
        crate::common::speak("Найди, что лишнее!", Self::sound_on());
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Предметы текущего набора в перемешанном порядке
    fn current_items(&self) -> [Item; 4] {
        let src = &SETS[self.state.set_idx].items;
        [src[self.state.order[0]], src[self.state.order[1]], src[self.state.order[2]], src[self.state.order[3]]]
    }

    /// Позиция лишней карточки в перемешанном порядке (исходный 3-й)
    fn odd_pos(&self) -> usize {
        self.state.order.iter().position(|&o| o == 3).unwrap_or(3)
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
        // Пауза показа результата: лишняя карточка подсвечена зелёным 1 сек,
        // затем новый раунд (карточки заблокированы от повторного нажатия)
        self.next_round_at = Some(js_sys::Date::now() + 1000.0);
    }

    fn on_wrong(&mut self) {
        // Безошибочное обучение: после 2 ошибок — мягкая зелёная подсветка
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

    /// Проверка нажатой карточки (позиция в перемешанном порядке).
    /// Верна только одна — лишняя карточка набора.
    fn check_card(&mut self, idx: usize) {
        if idx == self.odd_pos() {
            self.on_success();
        } else {
            self.on_wrong();
        }
    }

    // ---------- Геометрия ----------

    /// Прямоугольник карточки i в сетке 2×2 (крупные тактильные карточки)
    fn card_rect(i: usize) -> (f64, f64, f64, f64) {
        let bw = 180.0;
        let bh = 230.0;
        let gap_x = 20.0;
        let gap_y = 24.0;
        let total_w = bw * 2.0 + gap_x;
        let start_x = (CANVAS_W - total_w) / 2.0;
        let col = i % 2;
        let row = i / 2;
        (start_x + col as f64 * (bw + gap_x), 150.0 + row as f64 * (bh + gap_y), bw, bh)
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
        self.draw_question();
        self.draw_cards();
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
                "Посмотри на четыре карточки. Три предмета подходят друг к другу, а один — лишний. Найди и нажми на лишнюю карточку. Если ошибёшься — ничего страшного: после двух попыток нужная карточка подсветится зелёным.",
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
        let title = "Что лишнее?";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Вопрос над сеткой карточек
    fn draw_question(&mut self) {
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 18px Arial");
        let q = "Найди, что лишнее!";
        let qw = text_width(&ctx, q);
        let _ = ctx.fill_text(q, (CANVAS_W - qw) / 2.0, 132.0);
    }

    /// Четыре крупные тактильные карточки 2×2: цветное эмодзи + подпись.
    /// Подсветки: hint_active — лишняя карточка зелёным;
    /// во время паузы верного ответа — тоже зелёная рамка.
    fn draw_cards(&mut self) {
        let ctx = self.ctx.clone();
        let items = self.current_items();
        let odd = self.odd_pos();
        for i in 0..4 {
            let (bx, by, bw, bh) = Self::card_rect(i);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.08;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            // Тактильная белая карточка без серой рамки
            draw_tactile_card(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 16.0, "#ffffff", "#cfd8dc");
            let is_hint = self.state.hint_active && i == odd;
            let is_pause_correct = self.next_round_at.is_some() && i == odd;
            if is_hint || is_pause_correct {
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 16.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
            // Крупное цветное эмодзи предмета
            ctx.set_font(&format!("72px {}", EMOJI_FONT));
            let tw = text_width(&ctx, items[i].emoji);
            let _ = ctx.fill_text(items[i].emoji, -tw / 2.0, 14.0);
            // Подпись словом снизу — умный перенос, не вылезает за карточку
            ctx.set_fill_style_str("#37474f");
            let name = items[i].name;
            let font_size = if name.chars().count() > 12 { 12 } else { 15 };
            ctx.set_font(&format!("bold {}px Arial", font_size));
            draw_wrapped_text(&ctx, name, 0.0, bh / 2.0 - 30.0, bw - 20.0, 17.0);
            ctx.restore();
        }
    }

    /// Сообщение на траве (y=700) — над жетонной доской (y=786)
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
                "Посмотри на четыре карточки. Три предмета подходят друг к другу, а один — лишний. Найди и нажми на лишнюю карточку. Если ошибёшься — ничего страшного: после двух попыток нужная карточка подсветится зелёным.",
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

        // Пауза показа результата: карточки заблокированы от повторного нажатия
        if self.next_round_at.is_some() {
            return;
        }

        // Карточки-варианты (сетка 2×2)
        for i in 0..4 {
            let (bx, by, bw, bh) = Self::card_rect(i);
            if point_in_rect(x, y, bx, by, bw, bh) {
                self.btn_press[i] = 1.0;
                self.check_card(i);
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
            "set={}|score={}|msg={}",
            self.state.set_idx,
            self.state.score,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}