//! Раздел «Понятия и сравнение» — когнитивный тренажёр (Блок C ч.2 ROADMAP).
//! Сверху — карточка вопроса («Где большой?», «Где много?», «Где чистый?»…),
//! снизу — 2 крупные тактильные карточки-противоположности с наглядной
//! визуализацией: размер одного предмета (крупно/мелко), количество
//! (россыпь/одинарный), контрастные пары («Чистый/Грязный», «День/Ночь»…).
//! В каждом раунде случайно спрашивается то одно понятие пары, то
//! противоположное. Методика РАС: безошибочное обучение (после 2 ошибок —
//! мягкая зелёная подсветка правильной карточки), пауза 1.0с после верного
//! ответа, +1 звезда в общий счёт.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

/// Тип визуализации пары карточек
#[derive(Clone, Copy, PartialEq, Debug)]
enum Viz {
    /// Один и тот же предмет: крупно (96px) против мелко (38px)
    Size,
    /// Россыпь из 6–7 эмодзи против одного эмодзи
    Count,
    /// Контрастная пара: разные эмодзи + подписи
    Pair,
}

/// Карточка-противоположность: вопрос понятия + визуализация
struct SideCard {
    /// Вопрос этого понятия («Где большой?»)
    question: &'static str,
    /// Подпись под визуализацией («Большой», «Маленький»)
    label: &'static str,
    viz: Viz,
    /// Явный признак «мажора» пары (true — «Большой»/«Много», false —
    /// «Маленький»/«Мало») — для отрисовки Size/Count без проверки подстрок
    is_major: bool,
    /// Для Size/Count: эмодзи предмета или россыпи
    emoji: &'static str,
    /// Для Pair: два контрастных эмодзи (верх/низ)
    emoji2: &'static str,
}

/// Пара понятий-противоположностей: левая и правая карточки.
/// В каждом раунде случайно спрашивается то одно понятие, то противоположное;
/// стороны перемешиваются в State.
struct Pair {
    left: SideCard,
    right: SideCard,
}

const PAIRS: [Pair; 18] = [
    // 1. Большой / Маленький — один предмет, разный размер
    Pair {
        left: SideCard { question: "Где большой?", label: "Большой", viz: Viz::Size, is_major: true, emoji: "🐘", emoji2: "" },
        right: SideCard { question: "Где маленький?", label: "Маленький", viz: Viz::Size, is_major: false, emoji: "🐘", emoji2: "" },
    },
    // 2. Много / Мало — россыпь против одного
    Pair {
        left: SideCard { question: "Где много?", label: "Много", viz: Viz::Count, is_major: true, emoji: "🍎", emoji2: "" },
        right: SideCard { question: "Где мало?", label: "Мало", viz: Viz::Count, is_major: false, emoji: "🍎", emoji2: "" },
    },
    // 3. Чистый / Грязный
    Pair {
        left: SideCard { question: "Где чистый?", label: "Чистый", viz: Viz::Pair, is_major: false, emoji: "🧼", emoji2: "✨" },
        right: SideCard { question: "Где грязный?", label: "Грязный", viz: Viz::Pair, is_major: false, emoji: "🐖", emoji2: "💩" },
    },
    // 4. Горячий / Холодный
    Pair {
        left: SideCard { question: "Где горячий?", label: "Горячий", viz: Viz::Pair, is_major: false, emoji: "☕", emoji2: "🔥" },
        right: SideCard { question: "Где холодный?", label: "Холодный", viz: Viz::Pair, is_major: false, emoji: "🧊", emoji2: "⛄" },
    },
    // 5. День / Ночь
    Pair {
        left: SideCard { question: "Где день?", label: "День", viz: Viz::Pair, is_major: false, emoji: "☀️", emoji2: "🌻" },
        right: SideCard { question: "Где ночь?", label: "Ночь", viz: Viz::Pair, is_major: false, emoji: "🌙", emoji2: "⭐" },
    },
    // 6. Пустой / Полный
    Pair {
        left: SideCard { question: "Где пустой?", label: "Пустой", viz: Viz::Pair, is_major: false, emoji: "🫙", emoji2: "🕳️" },
        right: SideCard { question: "Где полный?", label: "Полный", viz: Viz::Pair, is_major: false, emoji: "🍯", emoji2: "🎁" },
    },
    // 7. Весёлый / Грустный
    Pair {
        left: SideCard { question: "Где весёлый?", label: "Весёлый", viz: Viz::Pair, is_major: false, emoji: "😄", emoji2: "🎉" },
        right: SideCard { question: "Где грустный?", label: "Грустный", viz: Viz::Pair, is_major: false, emoji: "😢", emoji2: "🌧️" },
    },
    // 8. Быстрый / Медленный
    Pair {
        left: SideCard { question: "Где быстрый?", label: "Быстрый", viz: Viz::Pair, is_major: false, emoji: "🚀", emoji2: "🐆" },
        right: SideCard { question: "Где медленный?", label: "Медленный", viz: Viz::Pair, is_major: false, emoji: "🐢", emoji2: "🦥" },
    },
    // 9. Внутри / Снаружи
    Pair {
        left: SideCard { question: "Где внутри?", label: "Внутри", viz: Viz::Pair, is_major: false, emoji: "🏠", emoji2: "🧸" },
        right: SideCard { question: "Где снаружи?", label: "Снаружи", viz: Viz::Pair, is_major: false, emoji: "🌳", emoji2: "🚲" },
    },
    // 10. Высоко / Низко
    Pair {
        left: SideCard { question: "Где высоко?", label: "Высоко", viz: Viz::Pair, is_major: false, emoji: "🦒", emoji2: "☁️" },
        right: SideCard { question: "Где низко?", label: "Низко", viz: Viz::Pair, is_major: false, emoji: "🐁", emoji2: "🕳️" },
    },
    // 11. Большой мяч / Маленький мяч (другой предмет)
    Pair {
        left: SideCard { question: "Где большой мяч?", label: "Большой", viz: Viz::Size, is_major: true, emoji: "⚽", emoji2: "" },
        right: SideCard { question: "Где маленький мяч?", label: "Маленький", viz: Viz::Size, is_major: false, emoji: "⚽", emoji2: "" },
    },
    // 12. Много звёзд / Мало звёзд
    Pair {
        left: SideCard { question: "Где много звёзд?", label: "Много", viz: Viz::Count, is_major: true, emoji: "⭐", emoji2: "" },
        right: SideCard { question: "Где мало звёзд?", label: "Мало", viz: Viz::Count, is_major: false, emoji: "⭐", emoji2: "" },
    },
    // 13. Длинный / Короткий
    Pair {
        left: SideCard { question: "Где длинный?", label: "Длинный", viz: Viz::Pair, is_major: false, emoji: "🐍", emoji2: "🚂" },
        right: SideCard { question: "Где короткий?", label: "Короткий", viz: Viz::Pair, is_major: false, emoji: "🐛", emoji2: "🖍️" },
    },
    // 14. Сильный / Слабый
    Pair {
        left: SideCard { question: "Где сильный?", label: "Сильный", viz: Viz::Pair, is_major: false, emoji: "💪", emoji2: "🦍" },
        right: SideCard { question: "Где слабый?", label: "Слабый", viz: Viz::Pair, is_major: false, emoji: "🐣", emoji2: "🪶" },
    },
    // 15. Тёплый / Прохладный
    Pair {
        left: SideCard { question: "Где тёплый?", label: "Тёплый", viz: Viz::Pair, is_major: false, emoji: "🧣", emoji2: "☀️" },
        right: SideCard { question: "Где прохладный?", label: "Прохладный", viz: Viz::Pair, is_major: false, emoji: "🍦", emoji2: "❄️" },
    },
    // 16. Светлый / Тёмный
    Pair {
        left: SideCard { question: "Где светлый?", label: "Светлый", viz: Viz::Pair, is_major: false, emoji: "💡", emoji2: "🌞" },
        right: SideCard { question: "Где тёмный?", label: "Тёмный", viz: Viz::Pair, is_major: false, emoji: "🌑", emoji2: "🦇" },
    },
    // 17. Много / Мало конфет
    Pair {
        left: SideCard { question: "Где много конфет?", label: "Много", viz: Viz::Count, is_major: true, emoji: "🍬", emoji2: "" },
        right: SideCard { question: "Где мало конфет?", label: "Мало", viz: Viz::Count, is_major: false, emoji: "🍬", emoji2: "" },
    },
    // 18. Большой дом / Маленький дом
    Pair {
        left: SideCard { question: "Где большой дом?", label: "Большой", viz: Viz::Size, is_major: true, emoji: "🏰", emoji2: "" },
        right: SideCard { question: "Где маленький дом?", label: "Маленький", viz: Viz::Size, is_major: false, emoji: "🏠", emoji2: "" },
    },
];

/// Состояние раздела
struct State {
    /// Индекс текущей пары (0..PAIRS.len())
    pair_idx: usize,
    /// Какое понятие спрашивается в этом раунде: 0 — левое, 1 — правое
    asked_side: u8,
    /// Перемешаны ли стороны (ложь: правильная карточка справа или слева)
    swapped: bool,
    message: Option<String>,
    msg_until: Option<f64>,
    wrong_streak: u32,
    hint_active: bool,
    score: u32,
    /// Колода (Shuffle Bag) индексов пар — без повторов подряд
    deck: Vec<usize>,
    last_pair: Option<usize>,
}

/// Приложение раздела «Понятия и сравнение»
pub struct ConceptsApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    rng: Rng,
    btn_press: [f64; 2],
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

impl ConceptsApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            state: State {
                pair_idx: 0,
                asked_side: 0,
                swapped: false,
                message: None,
                msg_until: None,
                wrong_streak: 0,
                hint_active: false,
                score: 0,
                deck: Vec::new(),
                last_pair: None,
            },
            rng: Rng((js_sys::Date::now() as u32).max(1)),
            btn_press: [0.0; 2],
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

    /// Новый раунд: пара из колоды + случайное понятие + перемешивание сторон
    fn new_round(&mut self) {
        self.state.message = None;
        self.state.msg_until = None;
        self.state.hint_active = false;
        self.next_round_at = None;
        self.state.pair_idx = self.next_from_deck(PAIRS.len());
        // Случайно спрашиваем то одно понятие пары, то противоположное
        self.state.asked_side = if self.rng.next_u32() % 2 == 0 { 0 } else { 1 };
        // Перемешиваем стороны: правильная карточка может быть слева или справа
        self.state.swapped = self.rng.next_u32() % 2 == 0;
        // Озвучка задания: вопрос понятия (один раз на раунд)
        let pair = &PAIRS[self.state.pair_idx];
        let card = if self.state.asked_side == 0 { &pair.left } else { &pair.right };
        crate::common::speak(card.question, Self::sound_on());
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Карточка-ответ, соответствующая спрашиваемому понятию
    fn asked_card(&self) -> &'static SideCard {
        let pair = &PAIRS[self.state.pair_idx];
        if self.state.asked_side == 0 { &pair.left } else { &pair.right }
    }

    /// Позиция правильной карточки на экране (0 — слева, 1 — справа)
    /// с учётом перемешивания сторон
    fn correct_pos(&self) -> usize {
        // asked_side: 0 — левая карточка пары, 1 — правая.
        // swapped: стороны показаны в обратном порядке.
        match (self.state.asked_side == 0, self.state.swapped) {
            (true, false) => 0,
            (true, true) => 1,
            (false, false) => 1,
            (false, true) => 0,
        }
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
        // Пауза показа результата: правильная карточка подсвечена зелёным 1 сек,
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

    /// Проверка нажатой карточки (0 — слева, 1 — справа)
    fn check_card(&mut self, idx: usize) {
        if idx == self.correct_pos() {
            self.on_success();
        } else {
            self.on_wrong();
        }
    }

    // ---------- Геометрия ----------

    /// Прямоугольник карточки-противоположности i (0 — слева, 1 — справа):
    /// w=180, h=230, y=260..490 — под карточкой вопроса, выше холмов травы
    fn card_rect(i: usize) -> (f64, f64, f64, f64) {
        let bw = 180.0;
        let bh = 230.0;
        let gap = 20.0;
        let total_w = bw * 2.0 + gap;
        let start_x = (CANVAS_W - total_w) / 2.0;
        (start_x + i as f64 * (bw + gap), 260.0, bw, bh)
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
        self.draw_question_card();
        self.draw_cards();
        // Жетонная доска «5 шагов до награды» — нижняя полоса экрана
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
                "Посмотри на вопрос сверху и на две карточки внизу. Нажми на карточку, которая подходит к вопросу: например, «Где большой?» — нажми на большую картинку. Если ошибёшься — ничего страшного: после двух попыток нужная карточка подсветится зелёным.",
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
        let title = "Понятия";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Карточка вопроса сверху («стеклянная» карточка с вопросом понятия)
    fn draw_question_card(&mut self) {
        let ctx = self.ctx.clone();
        let card = self.asked_card();

        // «Стеклянная» карточка: мягкая тень +4px и полупрозрачный белый фон
        let (cx, cy, cw, ch) = (40.0, 130.0, 340.0, 100.0);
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

        // Вопрос крупно по центру карточки
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 26px Arial");
        let qw = text_width(&ctx, card.question);
        let _ = ctx.fill_text(card.question, cx + (cw - qw) / 2.0, cy + ch / 2.0 + 10.0);
    }

    /// Две крупные тактильные карточки-противоположности с наглядной
    /// визуализацией. Подсветки: hint_active — правильная карточка зелёным;
    /// во время паузы верного ответа — тоже зелёная рамка.
    fn draw_cards(&mut self) {
        let ctx = self.ctx.clone();
        let pair = &PAIRS[self.state.pair_idx];
        // Стороны в показанном порядке (с учётом перемешивания)
        let (left_card, right_card) = if self.state.swapped {
            (&pair.right, &pair.left)
        } else {
            (&pair.left, &pair.right)
        };
        let correct = self.correct_pos();
        for (i, card) in [left_card, right_card].iter().enumerate() {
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
            let is_hint = self.state.hint_active && i == correct;
            let is_pause_correct = self.next_round_at.is_some() && i == correct;
            if is_hint || is_pause_correct {
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 16.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
            // Визуализация понятия
            match card.viz {
                Viz::Size => {
                    // Один предмет: крупно (96px) или мелко (38px)
                    let size = if card.is_major { 96.0 } else { 38.0 };
                    ctx.set_font(&format!("{}px {}", size as u32, EMOJI_FONT));
                    let tw = text_width(&ctx, card.emoji);
                    let _ = ctx.fill_text(card.emoji, -tw / 2.0, size / 2.0 - 10.0);
                }
                Viz::Count => {
                    // Россыпь из 6–7 эмодзи (много) или один эмодзи (мало)
                    if card.is_major {
                        // Россыпь 7 эмодзи в две строки
                        ctx.set_font(&format!("30px {}", EMOJI_FONT));
                        let positions: [(f64, f64); 7] = [
                            (-52.0, -60.0), (0.0, -68.0), (52.0, -60.0),
                            (-38.0, -18.0), (38.0, -18.0),
                            (-52.0, 24.0), (52.0, 24.0),
                        ];
                        for (px, py) in positions.iter() {
                            let _ = ctx.fill_text(card.emoji, *px - 15.0, *py);
                        }
                    } else {
                        // Один эмодзи по центру
                        ctx.set_font(&format!("64px {}", EMOJI_FONT));
                        let tw = text_width(&ctx, card.emoji);
                        let _ = ctx.fill_text(card.emoji, -tw / 2.0, 10.0);
                    }
                }
                Viz::Pair => {
                    // Контрастная пара: два эмодзи стопкой + подписи
                    ctx.set_font(&format!("56px {}", EMOJI_FONT));
                    let tw1 = text_width(&ctx, card.emoji);
                    let _ = ctx.fill_text(card.emoji, -tw1 / 2.0, -18.0);
                    if !card.emoji2.is_empty() {
                        let tw2 = text_width(&ctx, card.emoji2);
                        let _ = ctx.fill_text(card.emoji2, -tw2 / 2.0, 46.0);
                    }
                }
            }
            // Подпись понятия снизу — умный перенос, не вылезает за карточку
            ctx.set_fill_style_str("#37474f");
            let font_size = if card.label.chars().count() > 10 { 12 } else { 15 };
            ctx.set_font(&format!("bold {}px Arial", font_size));
            draw_wrapped_text(&ctx, card.label, 0.0, bh / 2.0 - 24.0, bw - 20.0, 16.0);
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
                "Посмотри на вопрос сверху и на две карточки внизу. Нажми на карточку, которая подходит к вопросу: например, «Где большой?» — нажми на большую картинку. Если ошибёшься — ничего страшного: после двух попыток нужная карточка подсветится зелёным.",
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

        // Две карточки-противоположности
        for i in 0..2 {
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
            "pair={}|asked={}|swapped={}|score={}|msg={}",
            self.state.pair_idx,
            self.state.asked_side,
            self.state.swapped,
            self.state.score,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}