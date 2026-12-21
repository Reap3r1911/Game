//! Раздел «Эмоции» — чувства и способы помощи себе.
//! Режим «Какая эмоция?»: ситуация + эмодзи сверху, три названия эмоций снизу.
//! Режим «Что поможет?»: ситуация («Если я злюсь») + три спокойных действия.
//! Спокойная подача для детей с РАС: безошибочное обучение, автопереход 1.0с.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

/// Режим внутри раздела
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    WhichEmotion, // «Какая эмоция?» — угадать чувство по ситуации
    WhatHelps,    // «Что поможет?» — выбрать спокойный способ справиться
}

impl Mode {
    fn label(&self) -> &'static str {
        match self {
            Mode::WhichEmotion => "Какая эмоция?",
            Mode::WhatHelps => "Что поможет?",
        }
    }
}

/// Вариант ответа: эмодзи + подпись
#[derive(Clone, Copy)]
struct OptionCard {
    emoji: &'static str,
    name: &'static str,
}

/// Сценарий «Какая эмоция?»: ситуация с эмодзи + три варианта эмоций
/// (правильная — первый в options; порядок перемешивается в State)
struct EmotionScene {
    /// Короткая ситуация («Подарили долгожданную игрушку»)
    situation: &'static str,
    /// Эмодзи эмоции крупно на карточке задания
    icon: &'static str,
    /// Три варианта эмоций; правильный — первый
    options: [OptionCard; 3],
}

const EMOTION_SCENES: [EmotionScene; 6] = [
    EmotionScene {
        situation: "Подарили долгожданную игрушку",
        icon: "😊",
        options: [
            OptionCard { emoji: "😊", name: "Радость" },
            OptionCard { emoji: "😢", name: "Грусть" },
            OptionCard { emoji: "😠", name: "Злость" },
        ],
    },
    EmotionScene {
        situation: "Сломалась любимая машинка",
        icon: "😢",
        options: [
            OptionCard { emoji: "😢", name: "Грусть" },
            OptionCard { emoji: "😊", name: "Радость" },
            OptionCard { emoji: "😨", name: "Страх" },
        ],
    },
    EmotionScene {
        situation: "Разбили чашку",
        icon: "😨",
        options: [
            OptionCard { emoji: "😨", name: "Страх" },
            OptionCard { emoji: "😊", name: "Радость" },
            OptionCard { emoji: "😌", name: "Спокойствие" },
        ],
    },
    EmotionScene {
        situation: "Не получается собрать башню",
        icon: "😠",
        options: [
            OptionCard { emoji: "😠", name: "Злость" },
            OptionCard { emoji: "😢", name: "Грусть" },
            OptionCard { emoji: "😮", name: "Удивление" },
        ],
    },
    EmotionScene {
        situation: "Увидел волшебный фокус",
        icon: "😮",
        options: [
            OptionCard { emoji: "😮", name: "Удивление" },
            OptionCard { emoji: "😠", name: "Злость" },
            OptionCard { emoji: "😢", name: "Грусть" },
        ],
    },
    EmotionScene {
        situation: "Слушаю тихую музыку",
        icon: "😌",
        options: [
            OptionCard { emoji: "😌", name: "Спокойствие" },
            OptionCard { emoji: "😮", name: "Удивление" },
            OptionCard { emoji: "😊", name: "Радость" },
        ],
    },
];

/// Сценарий «Что поможет?»: ситуация + три действия.
/// Первое действие (`actions[0]`) — спокойный и полезный способ справиться;
/// два других (`actions[1]`, `actions[2]`) — неподходящие импульсивные
/// реакции. Порядок перемешивается в State; правильный — исходный 0-й.
struct HelpScene {
    /// Ситуация («Если я злюсь»)
    situation: &'static str,
    /// Эмодзи эмоции крупно на карточке задания
    icon: &'static str,
    /// Три действия; правильное (спокойное) — первое
    actions: [OptionCard; 3],
}

const HELP_SCENES: [HelpScene; 6] = [
    HelpScene {
        situation: "Если я злюсь",
        icon: "😠",
        actions: [
            OptionCard { emoji: "🌬️", name: "Глубоко подышать" },
            OptionCard { emoji: "📢", name: "Громко кричать" },
            OptionCard { emoji: "✊", name: "Стучать по столу" },
        ],
    },
    HelpScene {
        situation: "Если мне грустно",
        icon: "😢",
        actions: [
            OptionCard { emoji: "🧸", name: "Обнять игрушку" },
            OptionCard { emoji: "💥", name: "Ломать игрушки" },
            OptionCard { emoji: "😠", name: "Злиться на всех" },
        ],
    },
    HelpScene {
        situation: "Если мне страшно",
        icon: "😨",
        actions: [
            OptionCard { emoji: "🤝", name: "Позвать взрослого" },
            OptionCard { emoji: "🏃", name: "Убежать одному" },
            OptionCard { emoji: "🙈", name: "Прятаться в шкафу" },
        ],
    },
    HelpScene {
        situation: "Если я устал",
        icon: "😫",
        actions: [
            OptionCard { emoji: "🧘", name: "Посидеть тихо" },
            OptionCard { emoji: "🔊", name: "Громко шуметь" },
            OptionCard { emoji: "🧸", name: "Бросать вещи" },
        ],
    },
    HelpScene {
        situation: "Если громкий шум",
        icon: "🙉",
        actions: [
            OptionCard { emoji: "🎧", name: "Закрыть уши" },
            OptionCard { emoji: "🗣️", name: "Кричать в ответ" },
            OptionCard { emoji: "😤", name: "Толкать других" },
        ],
    },
    HelpScene {
        situation: "Если не получается",
        icon: "😤",
        actions: [
            OptionCard { emoji: "🙋", name: "Попросить помощи" },
            OptionCard { emoji: "🧩", name: "Сломать деталь" },
            OptionCard { emoji: "💢", name: "Кричать и злиться" },
        ],
    },
];

/// Состояние раздела
struct State {
    mode: Mode,
    /// Индекс сценария эмоции (режим WhichEmotion)
    emotion_idx: usize,
    /// Индекс сценария помощи (режим WhatHelps)
    help_idx: usize,
    /// Перемешанный порядок вариантов (индексы 0..3); правильный — исходный 0-й
    order: [usize; 3],
    message: Option<String>,
    msg_until: Option<f64>,
    wrong_streak: u32,
    hint_active: bool,
    score: u32,
    /// Колода (Shuffle Bag) индексов сценариев — без повторов подряд
    deck: Vec<usize>,
    last_scene: Option<usize>,
}

/// Приложение раздела «Эмоции»
pub struct EmotionsApp {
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

impl EmotionsApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            state: State {
                mode: Mode::WhichEmotion,
                emotion_idx: 0,
                help_idx: 0,
                order: [0, 1, 2],
                message: None,
                msg_until: None,
                wrong_streak: 0,
                hint_active: false,
                score: 0,
                deck: Vec::new(),
                last_scene: None,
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

    /// Извлечение индекса сценария из колоды (Shuffle Bag): без повторов подряд
    fn next_from_deck(&mut self, len: usize) -> usize {
        if self.state.deck.is_empty() {
            self.state.deck = (0..len).collect();
            for i in (1..len).rev() {
                let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
                self.state.deck.swap(i, j);
            }
            if len > 1 {
                if let Some(last) = self.state.last_scene {
                    if *self.state.deck.last().unwrap() == last {
                        self.state.deck.swap(0, len - 1);
                    }
                }
            }
        }
        let idx = self.state.deck.pop().unwrap_or(0);
        self.state.last_scene = Some(idx);
        idx
    }

    /// Новый раунд под текущий режим: сценарий из колоды + перемешанные варианты
    fn new_round(&mut self) {
        self.state.message = None;
        self.state.msg_until = None;
        self.state.hint_active = false;
        self.next_round_at = None;
        match self.state.mode {
            Mode::WhichEmotion => {
                self.state.emotion_idx = self.next_from_deck(EMOTION_SCENES.len());
            }
            Mode::WhatHelps => {
                self.state.help_idx = self.next_from_deck(HELP_SCENES.len());
            }
        }
        // Перемешиваем позиции трёх вариантов (Фишер-Йетс)
        self.state.order = [0, 1, 2];
        for i in (1..3).rev() {
            let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
            self.state.order.swap(i, j);
        }
        // Озвучка задания: текст ситуации (один раз на раунд)
        match self.state.mode {
            Mode::WhichEmotion => {
                crate::common::speak(
                    &format!("{} Какая эмоция?", EMOTION_SCENES[self.state.emotion_idx].situation),
                    Self::sound_on(),
                );
            }
            Mode::WhatHelps => {
                crate::common::speak(
                    &format!("{} Что поможет?", HELP_SCENES[self.state.help_idx].situation),
                    Self::sound_on(),
                );
            }
        }
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Варианты текущего сценария в перемешанном порядке
    fn current_options(&self) -> [OptionCard; 3] {
        let src: &[OptionCard] = match self.state.mode {
            Mode::WhichEmotion => &EMOTION_SCENES[self.state.emotion_idx].options,
            Mode::WhatHelps => &HELP_SCENES[self.state.help_idx].actions,
        };
        [src[self.state.order[0]], src[self.state.order[1]], src[self.state.order[2]]]
    }

    /// Индекс правильного варианта в перемешанном порядке (исходный 0-й)
    fn correct_pos(&self) -> usize {
        self.state.order.iter().position(|&o| o == 0).unwrap_or(0)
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
        if self.state.mode == Mode::WhatHelps {
            // «Что поможет?»: верный — спокойный полезный способ справиться
            self.set_message("Отличный способ! ⭐");
            if self.state.score > 0 && self.state.score % 5 == 0 {
                crate::common::speak("Ура! Пять звёзд! Отличный способ!", Self::sound_on());
            } else {
                crate::common::speak("Отличный способ!", Self::sound_on());
            }
        } else {
            self.set_message("Отлично! ⭐");
            // Похвала: серия из 5 шагов завершена — «Ура! Пять звёзд! Отлично!»
            if self.state.score > 0 && self.state.score % 5 == 0 {
                crate::common::speak("Ура! Пять звёзд! Отлично!", Self::sound_on());
            } else {
                crate::common::speak("Отлично!", Self::sound_on());
            }
        }
        // Пауза показа результата: правильный вариант подсвечен зелёным 1 сек,
        // затем новый раунд (карточки заблокированы от повторного нажатия)
        self.next_round_at = Some(js_sys::Date::now() + 1000.0);
    }

    fn on_wrong(&mut self) {
        // Безошибочное обучение: после 2 ошибок — мягкая подсветка
        self.state.wrong_streak += 1;
        if self.state.wrong_streak >= 2 {
            self.state.hint_active = true;
            if self.state.mode == Mode::WhatHelps {
                self.set_message("Попробуй другой способ");
                crate::common::speak("Попробуй другой способ", Self::sound_on());
            } else {
                self.set_message("Смотри на зелёную карточку!");
                crate::common::speak("Смотри на зелёную подсказку", Self::sound_on());
            }
        } else {
            if self.state.mode == Mode::WhatHelps {
                self.set_message("Попробуй другой способ");
                crate::common::speak("Попробуй другой способ", Self::sound_on());
            } else {
                self.set_message("Попробуй ещё раз!");
                crate::common::speak("Попробуй ещё раз", Self::sound_on());
            }
        }
    }

    /// Проверка нажатого варианта (позиция в перемешанном порядке).
    /// Строгая проверка единственного правильного ответа в обоих режимах:
    /// «Какая эмоция?» и «Что поможет?» (в «Что поможет?» правильный —
    /// спокойный полезный способ; импульсивные реакции — неверны).
    fn check_option(&mut self, idx: usize) {
        if idx == self.correct_pos() {
            self.on_success();
        } else {
            self.on_wrong();
        }
    }

    // ---------- Геометрия ----------

    /// Прямоугольник крупной «стеклянной» карточки задания
    fn task_card_rect() -> (f64, f64, f64, f64) {
        (85.0, 170.0, 250.0, 230.0)
    }

    /// Прямоугольник карточки-варианта i (три внизу, выше травы)
    fn option_rect(&self, i: usize) -> (f64, f64, f64, f64) {
        let bw = 116.0;
        let bh = 150.0;
        let gap = 20.0;
        let total = bw * 3.0 + gap * 2.0;
        let start_x = (CANVAS_W - total) / 2.0;
        (start_x + i as f64 * (bw + gap), 450.0, bw, bh)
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
        self.draw_task();
        self.draw_options();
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
                "Посмотри на лицо и выбери, какая эмоция показана. Во втором режиме выбери, что поможет почувствовать себя лучше. Если ошибёшься — ничего страшного, правильный вариант подсветится сам.",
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
        let title = "Эмоции";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Переключатель режимов — единый сегментированный контрол
    fn draw_mode_switcher(&mut self) {
        let ctx = self.ctx.clone();
        let labels = [Mode::WhichEmotion.label(), Mode::WhatHelps.label()];
        let active = match self.state.mode {
            Mode::WhichEmotion => 0,
            Mode::WhatHelps => 1,
        };
        draw_segmented_control(&ctx, &labels, active);
    }

    /// Крупная «стеклянная» карточка задания: ситуация + эмодзи эмоции
    fn draw_task(&mut self) {
        let ctx = self.ctx.clone();
        let (situation, icon) = match self.state.mode {
            Mode::WhichEmotion => {
                let s = &EMOTION_SCENES[self.state.emotion_idx];
                (s.situation, s.icon)
            }
            Mode::WhatHelps => {
                let s = &HELP_SCENES[self.state.help_idx];
                (s.situation, s.icon)
            }
        };

        // Вопрос сверху
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 18px Arial");
        let q = match self.state.mode {
            Mode::WhichEmotion => "Какая это эмоция?",
            Mode::WhatHelps => "Что поможет справиться?",
        };
        let qw = text_width(&ctx, q);
        let _ = ctx.fill_text(q, (CANVAS_W - qw) / 2.0, 150.0);

        // «Стеклянная» карточка: мягкая тень +4px и полупрозрачный белый фон
        let (cx, cy, cw, ch) = Self::task_card_rect();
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
        // Крупный эмодзи эмоции — цветным эмодзи-шрифтом
        ctx.set_font(&format!("84px {}", EMOJI_FONT));
        let iw = text_width(&ctx, icon);
        let _ = ctx.fill_text(icon, cx + (cw - iw) / 2.0, cy + ch / 2.0 + 10.0);
        // Ситуация — текст под эмодзи (с переносом на две строки при длинном)
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 15px Arial");
        let words: Vec<&str> = situation.split(' ').collect();
        if text_width(&ctx, situation) > cw - 20.0 {
            // Ищем точку переноса примерно посередине по словам
            let mut split = words.len() / 2;
            for i in 1..words.len() {
                if text_width(&ctx, &words[..i].join(" ")) > (cw - 30.0) / 2.0 {
                    split = i;
                    break;
                }
            }
            let line1 = words[..split].join(" ");
            let line2 = words[split..].join(" ");
            let tw1 = text_width(&ctx, &line1);
            let tw2 = text_width(&ctx, &line2);
            let _ = ctx.fill_text(&line1, cx + (cw - tw1) / 2.0, cy + ch - 40.0);
            let _ = ctx.fill_text(&line2, cx + (cw - tw2) / 2.0, cy + ch - 20.0);
        } else {
            let tw = text_width(&ctx, situation);
            let _ = ctx.fill_text(situation, cx + (cw - tw) / 2.0, cy + ch - 24.0);
        }
    }

    /// Три карточки-варианта внизу: эмодзи + подпись.
    /// Подсветки: hint_active — правильный вариант зелёным;
    /// во время паузы верного ответа — тоже зелёный.
    fn draw_options(&mut self) {
        let ctx = self.ctx.clone();
        let opts = self.current_options();
        let correct = self.correct_pos();
        for i in 0..3 {
            let (bx, by, bw, bh) = self.option_rect(i);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.1;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            // Тактильная белая карточка без серой рамки
            draw_tactile_card(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0, "#ffffff", "#cfd8dc");
            let is_hint = self.state.hint_active && i == correct;
            let is_pause_correct = self.next_round_at.is_some() && i == correct;
            if is_hint || is_pause_correct {
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
            // Эмодзи варианта — цветным эмодзи-шрифтом
            ctx.set_font(&format!("52px {}", EMOJI_FONT));
            let tw = text_width(&ctx, opts[i].emoji);
            let _ = ctx.fill_text(opts[i].emoji, -tw / 2.0, 6.0);
            // Подпись словом снизу — умный перенос, не вылезает за карточку
            ctx.set_fill_style_str("#37474f");
            let name = opts[i].name;
            let font_size = if name.chars().count() > 12 { 11 } else { 13 };
            ctx.set_font(&format!("bold {}px Arial", font_size));
            draw_wrapped_text(&ctx, name, 0.0, bh / 2.0 - 22.0, bw - 16.0, 16.0);
            ctx.restore();
        }
    }

    /// Ряд звёзд счёта раздела (на траве)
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
                "Посмотри на лицо и выбери, какая эмоция показана. Во втором режиме выбери, что поможет почувствовать себя лучше. Если ошибёшься — ничего страшного, правильный вариант подсветится сам.",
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

        // Переключатель режимов (единый сегментированный контрол)
        for (i, m) in [Mode::WhichEmotion, Mode::WhatHelps].iter().enumerate() {
            let (bx, by, bw, bh) = segmented_rect(i, 2);
            if point_in_rect(x, y, bx, by, bw, bh) {
                if self.state.mode != *m {
                    self.state.mode = *m;
                    self.state.wrong_streak = 0;
                    self.state.hint_active = false;
                    self.next_round_at = None;
                    // Колода сценариев очищается при смене режима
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
        for i in 0..3 {
            let (bx, by, bw, bh) = self.option_rect(i);
            if point_in_rect(x, y, bx, by, bw, bh) {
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
            "mode={:?}|scene={}|score={}|msg={}",
            self.state.mode,
            if self.state.mode == Mode::WhichEmotion { self.state.emotion_idx } else { self.state.help_idx },
            self.state.score,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}