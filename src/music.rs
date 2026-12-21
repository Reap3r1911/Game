//! Раздел «Музыка» — спокойный радужный металлофон для детей с РАС.
//! Два режима (segmented_rect сверху):
//! 1) «Свободная игра» — ребёнок нажимает крупные цветные пластины, слышит
//!    мягкую ноту (JS-хелпер window.__playNote: синусоида + обертон, attack
//!    ~15мс, release ~450мс, gain ~0.18, жёсткий лимит ноты 0.9с) и видит всплывающую ноту/звёздочку;
//!    настраиваемый таймер-ограничитель 5с|10с|15с|20с|∞ (по умолчанию 5с):
//!    при истечении — тишина, «Время игры вышло — тишина 🌿» и «▶ Играть ещё»;
//!    во время отсчёта — кнопка «⏹ Стоп» (досрочная тишина);
//! 2) «Повтори мелодию» — приложение проигрывает короткую добрую мелодию
//!    (3–4 ноты из 11 фрагментов через Shuffle Bag), ребёнок повторяет её
//!    по памяти. Кнопка «🔊 Послушать ещё раз» всегда доступна; во время
//!    авто-показа она становится «⏹ Стоп» (мгновенно глушит ноты и передаёт
//!    ход ребёнку); после 2 ошибок
//!    подряд нужная пластина мягко подсвечивается зелёным контуром #66bb6a;
//!    за сыгранную мелодию — похвала «Отлично! Красиво сыграно!» и +1 звезда.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

// ---------- Геометрия пластин ----------

/// Зона металлофона: y=190..610, 8 горизонтальных пластин-брусочков
const PLATE_X: f64 = 26.0;
const PLATE_W: f64 = 368.0;
const PLATE_H: f64 = 40.0;
const PLATE_GAP: f64 = 12.0;
const PLATES_TOP: f64 = 190.0;

/// Прямоугольник i-й пластины металлофона (0..8)
fn plate_rect(i: usize) -> (f64, f64, f64, f64) {
    (PLATE_X, PLATES_TOP + i as f64 * (PLATE_H + PLATE_GAP), PLATE_W, PLATE_H)
}

// ---------- Ноты радужного металлофона ----------

/// 8 нот: До Ре Ми Фа Соль Ля Си До² — частоты первой октавы и До²
const NOTES: [(&str, f64); 8] = [
    ("До", 261.63),
    ("Ре", 293.66),
    ("Ми", 329.63),
    ("Фа", 349.23),
    ("Соль", 392.0),
    ("Ля", 440.0),
    ("Си", 493.88),
    ("До²", 523.25),
];

/// Радужные цвета пластин (тёплые, не кричащие — пастельно-яркие тона)
const PLATE_COLORS: [(&str, &str); 8] = [
    ("#ef5350", "#c62828"), // До — красный
    ("#ffa726", "#ef6c00"), // Ре — оранжевый
    ("#ffee58", "#f9a825"), // Ми — жёлтый
    ("#66bb6a", "#2e7d32"), // Фа — зелёный
    ("#29b6f6", "#0277bd"), // Соль — голубой
    ("#42a5f5", "#1565c0"), // Ля — синий
    ("#ab47bc", "#6a1b9a"), // Си — фиолетовый
    ("#ec407a", "#ad1457"), // До² — розовый
];

// ---------- Мелодии («Повтори мелодию») ----------

/// Короткая добрая мелодия: название + индексы нот (0..8)
struct Melody {
    title: &'static str,
    notes: &'static [usize],
}

/// 11 коротких фрагментов знакомых детских мелодий (3–4 ноты каждая)
const MELODIES: [Melody; 11] = [
    Melody { title: "В лесу родилась ёлочка", notes: &[0, 2, 4, 2] },
    Melody { title: "Жили у бабуси", notes: &[0, 1, 2, 4] },
    Melody { title: "Маленькой ёлочке", notes: &[4, 4, 2, 0] },
    Melody { title: "Собачий вальс", notes: &[0, 4, 2, 4] },
    Melody { title: "Каравай", notes: &[2, 2, 2, 0] },
    Melody { title: "Во поле берёза стояла", notes: &[4, 5, 4, 2] },
    Melody { title: "Колыбельная", notes: &[7, 5, 4, 2] },
    Melody { title: "Песенка дружба", notes: &[0, 2, 4, 5] },
    Melody { title: "Встреча весны", notes: &[2, 4, 5, 7] },
    Melody { title: "Тихий дождик", notes: &[5, 4, 2, 0] },
    Melody { title: "Здравствуй, утро", notes: &[0, 1, 2, 3] },
];

/// Длительность одной ноты в мс (между нотами пауза 180мс — спокойно)
const NOTE_MS: f64 = 520.0;
const NOTE_GAP_MS: f64 = 180.0;

/// Опции таймера-ограничителя «Свободная игра»: (подпись, секунд; None = ∞)
const TIMER_OPTIONS: [(&str, Option<f64>); 5] = [
    ("5с", Some(5.0)),
    ("10с", Some(10.0)),
    ("15с", Some(15.0)),
    ("20с", Some(20.0)),
    ("∞", None),
];

/// Прямоугольник кнопки i-й опции таймера (ряд y=124..156, 5 кнопок)
fn timer_rect(i: usize) -> (f64, f64, f64, f64) {
    let gw = (388.0 - 4.0 * 4.0) / 5.0; // 74.4
    (16.0 + i as f64 * (gw + 4.0), 124.0, gw, 32.0)
}

/// Прямоугольник кнопки «▶ Играть ещё» (появляется после истечения таймера)
fn play_again_rect() -> (f64, f64, f64, f64) {
    (16.0, 124.0, 388.0, 32.0)
}

/// Прямоугольник кнопки «⏹ Стоп» (рядом с прогрессом, пока идёт отсчёт)
fn timer_stop_rect() -> (f64, f64, f64, f64) {
    (310.0, 158.0, 94.0, 28.0)
}

// ---------- Состояние приложения ----------

struct State {
    /// Режим: 0 = «Свободная игра», 1 = «Повтори мелодию»
    mode: usize,
    score: u32,
    // --- Свободная игра ---
    /// Всплывающая нота: (индекс ноты, момент появления мс)
    popup: Option<(usize, f64)>,
    /// Таймер-ограничитель звучания: индекс опции в TIMER_OPTIONS
    /// (0..4 = 5с, 10с, 15с, 20с, ∞; по умолчанию 5с)
    timer_limit: usize,
    /// Осталось секунд текущего отрезка игры (None — отсчёт не идёт)
    timer_remaining: Option<f64>,
    /// Момент старта текущего отрезка (мс)
    timer_started_at: f64,
    /// Таймер истёк: тишина, кнопка «▶ Играть ещё»
    timer_expired: bool,
    /// Момент истечения таймера (мс) — пауза 0.8с перед новой партией по пластине
    timer_expired_at: f64,
    // --- Повтори мелодию ---
    /// Индекс текущей мелодии в MELODIES
    melody_idx: usize,
    /// Колода Shuffle Bag индексов мелодий (без повторов подряд)
    deck: Vec<usize>,
    last_melody: Option<usize>,
    /// Фаза проигрывания: 0 = ждём старт/повтор, 1 = играет пример,
    /// 2 = ребёнок повторяет, 3 = мелодия сыграна (пауза похвалы)
    phase: u8,
    /// Очередь нот текущей фазы проигрывания (для подсветки пластин)
    play_queue: Vec<usize>,
    /// Индекс текущей играющей ноты в очереди (-1 — нет)
    play_idx: i32,
    /// Момент начала текущей ноты примера (мс)
    note_started_at: f64,
    /// Позиция ребёнка в мелодии (сколько нот уже повторено верно)
    repeat_pos: usize,
    /// Ошибок подряд (после 2 — зелёная подсветка нужной пластины)
    wrong_streak: u32,
    /// Подсвеченная пластина-подсказка (нужная нота после 2 ошибок)
    hint_plate: Option<usize>,
    /// Момент завершения мелодии (мс) — переход к следующей через 1.5с
    done_at: Option<f64>,
    /// Последняя нажатая пластина для упругой анимации: (индекс, момент мс)
    pressed_plate: Option<(usize, f64)>,
    message: Option<String>,
    msg_until: Option<f64>,
}

impl State {
    fn new() -> Self {
        let mut s = Self {
            mode: 0,
            score: 0,
            popup: None,
            timer_limit: 0,
            timer_remaining: None,
            timer_started_at: 0.0,
            timer_expired: false,
            timer_expired_at: 0.0,
            melody_idx: 0,
            deck: Vec::new(),
            last_melody: None,
            phase: 0,
            play_queue: Vec::new(),
            play_idx: -1,
            note_started_at: 0.0,
            repeat_pos: 0,
            wrong_streak: 0,
            hint_plate: None,
            done_at: None,
            pressed_plate: None,
            message: None,
            msg_until: None,
        };
        s.refill_deck();
        s.pick_melody();
        s
    }

    /// Пересобрать колоду Shuffle Bag (индексы 0..MELODIES.len())
    fn refill_deck(&mut self) {
        self.deck = (0..MELODIES.len()).collect();
        // Фишер–Йетс с временным семенем от времени суток
        let mut seed = js_sys::Date::now() as u32 | 1;
        for i in (1..self.deck.len()).rev() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let j = (seed >> 8) as usize % (i + 1);
            self.deck.swap(i, j);
        }
    }

    /// Взять следующую мелодию из колоды (без повтора последней)
    fn pick_melody(&mut self) {
        if self.deck.is_empty() {
            self.refill_deck();
        }
        // Убираем последнюю мелодию, если она ещё в колоде (защита от повтора)
        if let Some(last) = self.last_melody {
            if let Some(pos) = self.deck.iter().position(|&m| m == last) {
                self.deck.remove(pos);
            }
        }
        let idx = self.deck.pop().unwrap_or(0);
        self.melody_idx = idx;
        self.last_melody = Some(idx);
    }

    /// Начать проигрывание текущей мелодии (фаза 1)
    fn start_playback(&mut self) {
        let m = &MELODIES[self.melody_idx];
        self.play_queue = m.notes.to_vec();
        self.play_idx = 0;
        self.note_started_at = js_sys::Date::now();
        self.phase = 1;
        self.repeat_pos = 0;
        self.wrong_streak = 0;
        self.hint_plate = None;
        self.done_at = None;
    }

    /// Начать повтор ребёнком (фаза 2) — после окончания примера
    fn start_repeat(&mut self) {
        self.phase = 2;
        self.repeat_pos = 0;
        self.wrong_streak = 0;
        self.hint_plate = None;
    }

    /// Следующая ожидаемая нота мелодии (для подсказки и проверки)
    fn expected_note(&self) -> usize {
        let m = &MELODIES[self.melody_idx];
        m.notes[self.repeat_pos.min(m.notes.len() - 1)]
    }
}

// ---------- Приложение ----------

/// Приложение раздела «Музыка»
pub struct MusicApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    last_frame_ms: f64,
    pub score_bump_requested: bool,
    pub menu_requested: bool,
    #[allow(dead_code)]
    pub goto_section: Option<usize>,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,
}

impl MusicApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let app = Self {
            ctx,
            state: State::new(),
            last_frame_ms: js_sys::Date::now(),
            score_bump_requested: false,
            menu_requested: false,
            goto_section: None,
            show_help: false,
        };
        crate::common::speak(
            "Музыка! Нажимай на цветные пластины — они поют. Или повтори мелодию!",
            Self::sound_on(),
        );
        Ok(app)
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Проиграть ноту через JS-хелпер window.__playNote(freq, durationMs).
    /// Если звук выключен в настройках — не вызываем (тишина для РАС).
    fn play_note(&self, note_idx: usize) {
        if !Self::sound_on() {
            return;
        }
        let Some(window) = web_sys::window() else { return };
        let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__playNote")) else { return };
        if !f.is_function() {
            return;
        }
        let f: js_sys::Function = f.into();
        let freq = NOTES[note_idx.min(NOTES.len() - 1)].1;
        let _ = f.call2(
            &window,
            &JsValue::from_f64(freq),
            &JsValue::from_f64(NOTE_MS),
        );
    }

    /// Останавливает все звучащие ноты металлофона (JS-хелпер __appStopSound).
    /// Вызывается при закрытии модалки «?» и при выходе в меню, чтобы звук
    /// не продолжал звучать поверх других экранов (РАС-стандарт).
    fn stop_sound(&self) {
        let Some(window) = web_sys::window() else { return };
        if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__appStopSound")) {
            if f.is_function() {
                let f: js_sys::Function = f.into();
                let _ = f.call0(&window);
            }
        }
    }

    // ---------- Геометрия кнопок ----------

    /// Кнопка «🔊 Послушать ещё раз» (режим «Повтори мелодию», под пластинами)
    fn listen_btn_rect() -> (f64, f64, f64, f64) {
        (90.0, 625.0, 240.0, 48.0)
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();
        // Фон — динамический цвет неба по погоде + мягкие холмы травы
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        crate::common::draw_grass_hills(&ctx);

        self.draw_header();
        self.draw_mode_switcher();
        if self.state.mode == 0 {
            self.draw_timer_controls();
        }
        self.draw_xylophone();
        if self.state.mode == 1 {
            self.draw_listen_button();
        }
        // Жетонная доска «5 шагов до награды» — нижняя полоса экрана
        draw_token_board(&ctx, self.state.score, CANVAS_W / 2.0, 786.0);
        self.draw_message();

        // Кнопка «Меню» поверх всего + бейдж счёта + кнопка «?» (единый App Bar)
        self.draw_menu_button();
        crate::menu::draw_score_badge(shared);
        draw_help_button(&ctx);
        draw_stop_button(&ctx, crate::app_settings().1);

        // Модальное окно подсказки — поверх всех элементов экрана
        if self.show_help {
            draw_help_modal(
                &ctx,
                "Как играть?",
                "Это радужный металлофон! Нажимай на цветные пластины — каждая поёт свою нотку: До, Ре, Ми, Фа, Соль, Ля, Си, До. Во второй игре «Повтори мелодию» послушай, как поют пластины, а потом повтори ту же последовательность. Если забыл нотку — нажми «Послушать ещё раз», а после двух попыток нужная пластина мягко посветит зелёным!",
            );
        }
    }

    fn draw_menu_button(&mut self) {
        let ctx = self.ctx.clone();
        // Тактильная кнопка без серой рамки: мягкий бортик-тень снизу
        draw_tactile_card(&ctx, 16.0, 16.0, 48.0, 44.0, 12.0, "#ffffff", "#cfd8dc");
        ctx.set_fill_style_str("#37474f");
        // Эмодзи «🏠» — цветным эмодзи-шрифтом
        ctx.set_font(&format!("bold 20px {}", EMOJI_FONT));
        let label = "🏠";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, 16.0 + (48.0 - tw) / 2.0, 16.0 + 44.0 / 2.0 + 7.0);
    }

    /// Заголовок раздела — в единой верхней панели App Bar (y=16..60),
    /// центрированный в области x=68..304 (draw_app_bar_title)
    fn draw_header(&mut self) {
        draw_app_bar_title(&self.ctx, "Музыка");
    }

    /// Переключатель режимов: «Свободная игра» / «Повтори мелодию»
    fn draw_mode_switcher(&mut self) {
        let ctx = self.ctx.clone();
        draw_segmented_control(&ctx, &["🎵 Свободная игра", "🔁 Повтори мелодию"], self.state.mode);
    }

    /// Радужный металлофон: 8 крупных тактильных пластин-брусочков
    /// с винтами крепления и упругой анимацией нажатия (press)
    fn draw_xylophone(&mut self) {
        let ctx = self.ctx.clone();
        let now = js_sys::Date::now();

        for i in 0..8 {
            let (px, py, pw, ph) = plate_rect(i);
            let (color, shadow) = PLATE_COLORS[i];

            // Упругая анимация нажатия: пластина «утапливается» на press_ms
            let press = self.press_amount(i, now);
            let lift = press * 4.0; // до 4px вниз при нажатии

            // Подложка-тень (бортик) — смещается вместе с пластиной
            draw_tactile_card(&ctx, px, py + lift, pw, ph, 12.0, color, shadow);

            // Винты крепления по краям пластины (тактильные детали металлофона)
            ctx.set_fill_style_str("rgba(255,255,255,0.85)");
            for screw_x in [px + 16.0, px + pw - 16.0] {
                ctx.begin_path();
                let _ = ctx.arc(screw_x, py + lift + ph / 2.0, 4.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Штрих на винте
                ctx.set_stroke_style_str("rgba(0,0,0,0.25)");
                ctx.set_line_width(1.2);
                ctx.begin_path();
                ctx.move_to(screw_x - 2.2, py + lift + ph / 2.0);
                ctx.line_to(screw_x + 2.2, py + lift + ph / 2.0);
                ctx.stroke();
            }

            // Название ноты по центру пластины (крупно, белым с тенью)
            let name = NOTES[i].0;
            ctx.set_font("bold 17px Arial");
            let tw = text_width(&ctx, name);
            // Тень текста для читаемости на ярком фоне
            ctx.set_fill_style_str("rgba(0,0,0,0.25)");
            let _ = ctx.fill_text(name, px + (pw - tw) / 2.0 + 1.0, py + lift + ph / 2.0 + 6.0 + 1.0);
            ctx.set_fill_style_str("#ffffff");
            let _ = ctx.fill_text(name, px + (pw - tw) / 2.0, py + lift + ph / 2.0 + 6.0);

            // Зелёная рамка-подсказка после 2 ошибок подряд (режим повтора)
            if self.state.hint_plate == Some(i) {
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.begin_path();
                round_rect(&ctx, px + 2.0, py + lift + 2.0, pw - 4.0, ph - 4.0, 10.0);
                ctx.stroke();
            }

            // Подсветка играющей ноты примера мелодии (мягкое белое свечение)
            if self.state.mode == 1 && self.state.phase == 1 && self.state.play_idx as usize == i {
                let pulse = ((now / 200.0).sin() * 0.5 + 0.5) * 0.35 + 0.25;
                ctx.save();
                ctx.set_global_alpha(pulse);
                ctx.set_stroke_style_str("#ffffff");
                ctx.set_line_width(4.0);
                ctx.begin_path();
                round_rect(&ctx, px + 2.0, py + lift + 2.0, pw - 4.0, ph - 4.0, 10.0);
                ctx.stroke();
                ctx.restore();
            }
        }

        // Всплывающая нота/звёздочка над нажатой пластиной (свободная игра)
        if let Some((note_idx, started_at)) = self.state.popup {
            let age = now - started_at;
            if age < 900.0 {
                // Плавный всплывающий полёт вверх + затухание
                let t = age / 900.0;
                let alpha = 1.0 - t;
                let rise = t * 34.0;
                let (px, py, pw, _) = plate_rect(note_idx);
                let cx = px + pw / 2.0;
                let cy = py - 8.0 - rise;
                ctx.save();
                ctx.set_global_alpha(alpha.max(0.0));
                // Звёздочка рядом с названием ноты
                draw_star(&ctx, cx - 34.0, cy - 6.0, 9.0);
                ctx.set_fill_style_str("#263238");
                ctx.set_font("bold 18px Arial");
                let name = NOTES[note_idx].0;
                let tw = text_width(&ctx, name);
                let _ = ctx.fill_text(name, cx - tw / 2.0 + 10.0, cy);
                ctx.restore();
            }
        }
    }

    /// Таймер-ограничитель «Свободная игра»: ряд 5с|10с|15с|20с|∞,
    /// при отсчёте — плавная полоска прогресса + кнопка «⏹ Стоп» рядом;
    /// при истечении — кнопка «▶ Играть ещё» на месте ряда.
    fn draw_timer_controls(&mut self) {
        let ctx = self.ctx.clone();
        if self.state.timer_expired {
            // Тишина после истечения: спокойная кнопка возврата к игре
            let (bx, by, bw, bh) = play_again_rect();
            draw_tactile_card(&ctx, bx, by, bw, bh, 12.0, "#e8f5e9", "#66bb6a");
            ctx.set_fill_style_str("#2e7d32");
            ctx.set_font(&format!("bold 16px {}", EMOJI_FONT));
            let label = "▶ Играть ещё";
            let tw = text_width(&ctx, label);
            let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 6.0);
            return;
        }
        // Ряд выбора длительности звучания
        for (i, (label, _)) in TIMER_OPTIONS.iter().enumerate() {
            let (bx, by, bw, bh) = timer_rect(i);
            let active = self.state.timer_limit == i;
            draw_tactile_card(
                &ctx, bx, by, bw, bh, 10.0,
                if active { "#bbdefb" } else { "#ffffff" },
                if active { "#64b5f6" } else { "#cfd8dc" },
            );
            ctx.set_fill_style_str(if active { "#0d47a1" } else { "#546e7a" });
            ctx.set_font("bold 15px Arial");
            let tw = text_width(&ctx, label);
            let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
        }
        // Прогресс текущего отрезка: зелёный → мягкий жёлтый по мере расхода
        if let Some(remaining) = self.state.timer_remaining {
            if let Some(limit) = TIMER_OPTIONS[self.state.timer_limit].1 {
                let frac = (remaining / limit).clamp(0.0, 1.0);
                // Интерполяция цвета: #66bb6a (осталось много) → #ffee58 (мало)
                let mix = |a: f64, b: f64| (a + (b - a) * (1.0 - frac)) as u8;
                let color = format!("#{:02x}{:02x}{:02x}", mix(102.0, 255.0), mix(187.0, 232.0), mix(106.0, 88.0));
                let (tx, ty, tw, th) = (16.0, 162.0, 288.0, 8.0);
                ctx.set_fill_style_str("#eceff1");
                ctx.begin_path();
                round_rect(&ctx, tx, ty, tw, th, 4.0);
                ctx.fill();
                ctx.set_fill_style_str(&color);
                ctx.begin_path();
                round_rect(&ctx, tx, ty, (tw * frac).max(8.0), th, 4.0);
                ctx.fill();
                // «⏹ Стоп» — остановить звук досрочно в любой момент
                let (sx, sy, sw, sh) = timer_stop_rect();
                draw_tactile_card(&ctx, sx, sy, sw, sh, 10.0, "#ffe0b2", "#ffb74d");
                ctx.set_fill_style_str("#e65100");
                ctx.set_font(&format!("bold 13px {}", EMOJI_FONT));
                let label = "⏹ Стоп";
                let tw2 = text_width(&ctx, label);
                let _ = ctx.fill_text(label, sx + (sw - tw2) / 2.0, sy + sh / 2.0 + 5.0);
            }
        }
    }

    /// Кнопка «⏹ Стоп» во время авто-показа (фаза 1) / «🔊 Послушать ещё раз»
    /// в остальное время (только в режиме «Повтори мелодию»)
    fn draw_listen_button(&mut self) {
        let ctx = self.ctx.clone();
        let (bx, by, bw, bh) = Self::listen_btn_rect();
        // demo_playing: идёт авто-показ нот — кнопка превращается в «⏹ Стоп"
        let demo_playing = self.state.phase == 1;
        draw_tactile_card(
            &ctx,
            bx,
            by,
            bw,
            bh,
            14.0,
            if demo_playing { "#ffe0b2" } else { "#e3f2fd" },
            if demo_playing { "#ffb74d" } else { "#90caf9" },
        );
        ctx.set_fill_style_str(if demo_playing { "#e65100" } else { "#1565c0" });
        ctx.set_font(&format!("bold 15px {}", EMOJI_FONT));
        let label = if demo_playing { "⏹ Стоп" } else { "🔊 Послушать ещё раз" };
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
    }

    /// Сообщение на траве (y=700) — над жетонной доской (y=786)
    fn draw_message(&mut self) {
        if let Some(msg) = &self.state.message {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str(if msg.contains("Отлично") || msg.contains("Красиво") {
                "#2e7d32"
            } else {
                "#e65100"
            });
            // Сообщение может содержать «⭐» — цветной эмодзи-шрифт
            ctx.set_font(&format!("bold 20px {}", EMOJI_FONT));
            let mw = text_width(&ctx, msg);
            let _ = ctx.fill_text(msg, (CANVAS_W - mw) / 2.0, 700.0);
        }
    }

    // ---------- Логика нажатий ----------

    /// Amount of press animation for plate i (0..1), decays after release
    fn press_amount(&self, i: usize, now: f64) -> f64 {
        // Пластина «утапливается» в момент нажатия и мягко выпрямляется за 250мс
        if let Some((pressed_idx, pressed_at)) = self.state.pressed_plate {
            if pressed_idx == i {
                let age = now - pressed_at;
                if age < 120.0 {
                    return 1.0; // полное нажатие
                }
                if age < 370.0 {
                    return 1.0 - (age - 120.0) / 250.0; // мягкое выпрямление
                }
            }
        }
        0.0
    }

    pub fn on_mouse_down(&mut self, x: f64, y: f64) {
        // Модальное окно подсказки открыто — любое нажатие закрывает его
        if self.show_help {
            self.show_help = false;
            // Останавливаем озвучку правил и звук металлофона, чтобы фразы
            // и ноты не звучали поверх задания (РАС-стандарт)
            crate::common::stop_speech();
            self.stop_sound();
            return;
        }

        let now = js_sys::Date::now();

        // Кнопка «?» — открыть подсказку с озвучкой правил. Авто-демонстрация
        // мелодии останавливается: пример и похвала не должны звучать/играть
        // поверх затемняющего оверлея (РАС-стандарт)
        let (hbx, hby, hbw, hbh) = help_button_rect();
        if point_in_rect(x, y, hbx, hby, hbw, hbh) {
            self.show_help = true;
            // Останавливаем ВСЮ авто-демонстрацию: пример (фаза 1) и паузу
            // похвалы (фаза 3, автостарт новой мелодии через 1.5с) — иначе
            // tick запустил бы новую мелодию под оверлеем (аудит 22.12.2026)
            self.state.phase = 0;
            self.state.play_idx = -1;
            self.state.play_queue.clear();
            self.state.done_at = None;
            self.stop_sound();
            crate::common::speak(
                "Это радужный металлофон! Нажимай на цветные пластины — каждая поёт свою нотку. Во второй игре послушай мелодию и повтори её.",
                Self::sound_on(),
            );
            return;
        }

        // Кнопка «Меню»: останавливаем авто-демонстрацию мелодии и звук —
        // при выходе в меню ноты не должны продолжать звучать (РАС-стандарт)
        if point_in_rect(x, y, 16.0, 16.0, 48.0, 44.0) {
            self.state.phase = 0;
            self.state.play_idx = -1;
            self.state.play_queue.clear();
            self.state.done_at = None;
            self.stop_sound();
            self.menu_requested = true;
            return;
        }

        // Переключатель режимов
        for i in 0..2 {
            let (gx, gy, gw, gh) = segmented_rect(i, 2);
            if point_in_rect(x, y, gx, gy, gw, gh) {
                if self.state.mode != i {
                    self.state.mode = i;
                    if i == 1 {
                        // Вход в режим повтора — ВСЕГДА начинаем мелодию
                        // заново: при быстром переключении во время демонстрации
                        // (фаза 1/3) старый note_started_at пропускал бы ноты
                        // при повторном входе (финальное QA 22.12.2026)
                        self.state.start_playback();
                        crate::common::speak("Слушай внимательно!", Self::sound_on());
                    } else {
                        // Выход из режима повтора — глушим звучащие ноты
                        // демонстрации и сбрасываем фазы: звук не должен
                        // звучать поверх «Свободной игры» (РАС-стандарт),
                        // а фаза 1/3 не должна «доигрываться» при возврате
                        self.stop_sound();
                        self.state.phase = 0;
                        self.state.play_idx = -1;
                        self.state.play_queue.clear();
                        self.state.done_at = None;
                    }
                }
                return;
            }
        }

        // Кнопка «⏹ Стоп» (во время демо) / «🔊 Послушать ещё раз» (режим повтора)
        if self.state.mode == 1 {
            let (bx, by, bw, bh) = Self::listen_btn_rect();
            if point_in_rect(x, y, bx, by, bw, bh) {
                if self.state.phase == 1 {
                    // Мгновенный стоп авто-показа: глушим ноты, сбрасываем
                    // очередь демо и сразу передаём ход ребёнку (фаза 2)
                    self.stop_sound();
                    self.state.play_idx = -1;
                    self.state.play_queue.clear();
                    self.state.done_at = None;
                    self.state.start_repeat();
                } else if self.state.phase == 2 || self.state.phase == 0 {
                    // Перезапуск примера мелодии (кнопка всегда доступна в фазе 2)
                    self.state.start_playback();
                    crate::common::speak("Слушай внимательно!", Self::sound_on());
                }
                return;
            }
        }

        // Таймер-ограничитель (только «Свободная игра»)
        if self.state.mode == 0 {
            if self.state.timer_expired {
                // «▶ Играть ещё»: новый отрезок на выбранное время
                let (bx, by, bw, bh) = play_again_rect();
                if point_in_rect(x, y, bx, by, bw, bh) {
                    self.start_free_timer();
                    return;
                }
            } else {
                // Ряд 5с|10с|15с|20с|∞ — смена лимита (идёт отсчёт — сбрасываем)
                for i in 0..TIMER_OPTIONS.len() {
                    let (bx, by, bw, bh) = timer_rect(i);
                    if point_in_rect(x, y, bx, by, bw, bh) {
                        self.state.timer_limit = i;
                        self.state.timer_remaining = None;
                        self.state.timer_expired = false;
                        crate::common::stop_sound();
                        let label = TIMER_OPTIONS[i].0;
                        if TIMER_OPTIONS[i].1.is_some() {
                            self.set_message(&format!("Время игры: {} секунд", label.trim_end_matches('с')));
                        } else {
                            self.set_message("Время игры: без лимита");
                        }
                        return;
                    }
                }
                // «⏹ Стоп» — остановить звук досрочно, сбросить отсчёт
                if let Some(_) = self.state.timer_remaining {
                    let (sx, sy, sw, sh) = timer_stop_rect();
                    if point_in_rect(x, y, sx, sy, sw, sh) {
                        crate::common::stop_sound();
                        self.state.timer_remaining = None;
                        self.set_message("Тишина 🌿");
                        return;
                    }
                }
            }
        }

        // Пластины металлофона
        for i in 0..8 {
            let (px, py, pw, ph) = plate_rect(i);
            if !point_in_rect(x, y, px, py - 4.0, pw, ph + 8.0) {
                continue;
            }
            self.press_plate(i, now);
            match self.state.mode {
                0 => self.free_play(i),
                _ => self.repeat_play(i),
            }
            return;
        }
    }

    /// Запомнить нажатие пластины (для упругой анимации)
    fn press_plate(&mut self, i: usize, now: f64) {
        self.state.pressed_plate = Some((i, now));
    }

    /// Старт нового отрезка игры на выбранное время (по умолчанию 5с)
    fn start_free_timer(&mut self) {
        self.state.timer_expired = false;
        self.state.timer_remaining = TIMER_OPTIONS[self.state.timer_limit].1;
        if self.state.timer_remaining.is_some() {
            self.state.timer_started_at = js_sys::Date::now();
        }
    }

    /// Свободная игра: нота + всплывающая звёздочка с названием ноты.
    /// Таймер: первый тап запускает отсчёт; после истечения — пауза 0.8с,
    /// затем следующий тап запускает новый отрезок на выбранное время.
    fn free_play(&mut self, note_idx: usize) {
        if self.state.timer_expired {
            let now = js_sys::Date::now();
            if now - self.state.timer_expired_at < 800.0 {
                return; // пауза 0.8с после истечения — тишина
            }
            self.start_free_timer();
        } else if self.state.timer_remaining.is_none()
            && TIMER_OPTIONS[self.state.timer_limit].1.is_some()
        {
            self.start_free_timer();
        }
        self.play_note(note_idx);
        self.state.popup = Some((note_idx, js_sys::Date::now()));
        // Мягкая озвучка названия ноты (если включена)
        crate::common::speak(NOTES[note_idx].0, Self::sound_on());
    }

    /// Повтори мелодию: проверка нажатия ребёнка против ожидаемой ноты
    fn repeat_play(&mut self, note_idx: usize) {
        // Во время проигрывания примера нажатия ребёнка игнорируем (спокойно)
        if self.state.phase == 1 {
            return;
        }
        // Фаза похвалы — нажатия заблокированы (пауза 1.5с в тике)
        if self.state.phase == 3 {
            return;
        }
        // Нота всегда звучит при нажатии (даже неверная — без осуждения)
        self.play_note(note_idx);

        let expected = self.state.expected_note();
        if note_idx == expected {
            // Верная нота: продвигаемся по мелодии
            self.state.repeat_pos += 1;
            self.state.wrong_streak = 0;
            self.state.hint_plate = None;
            let m = &MELODIES[self.state.melody_idx];
            if self.state.repeat_pos >= m.notes.len() {
                // Мелодия сыграна целиком: похвала + звезда
                self.state.phase = 3;
                self.state.done_at = Some(js_sys::Date::now());
                self.state.score += 1;
                self.score_bump_requested = true;
                self.set_message("Отлично! Красиво сыграно! ⭐");
                crate::common::speak("Отлично! Красиво сыграно!", Self::sound_on());
            }
        } else {
            // Ошибка: без красных крестиков; после 2 подряд — зелёная рамка
            self.state.wrong_streak += 1;
            if self.state.wrong_streak >= 2 {
                self.state.hint_plate = Some(expected);
                crate::common::speak("Послушай, какая пластина светится зелёным", Self::sound_on());
            } else {
                crate::common::speak("Попробуй ещё раз!", Self::sound_on());
            }
        }
    }

    fn set_message(&mut self, msg: &str) {
        self.state.message = Some(msg.to_string());
        let keep = msg.contains("Отлично") || msg.contains("Красиво");
        self.state.msg_until = if keep { None } else { Some(js_sys::Date::now() + 1800.0) };
    }

    pub fn on_mouse_move(&mut self, _x: f64, _y: f64) {}
    pub fn on_mouse_up(&mut self) {}

    /// Кадр: анимации примера мелодии + отрисовка
    pub fn tick_with(&mut self, shared: &mut crate::SharedRef) {
        let now_ms = js_sys::Date::now();
        let _dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);
        self.last_frame_ms = now_ms;

        // Таймер-ограничитель «Свободная игры»: обратный отсчёт и тишина
        // при истечении (timer_remaining <= 0.0)
        if self.state.mode == 0 {
            if let (Some(limit), Some(_)) = (
                TIMER_OPTIONS[self.state.timer_limit].1,
                self.state.timer_remaining,
            ) {
                let remaining = limit - (now_ms - self.state.timer_started_at) / 1000.0;
                if remaining <= 0.0 {
                    self.state.timer_remaining = None;
                    self.state.timer_expired = true;
                    self.state.timer_expired_at = now_ms;
                    crate::common::stop_sound();
                    self.state.message = Some("Время игры вышло — тишина 🌿".to_string());
                    self.state.msg_until = None;
                } else {
                    self.state.timer_remaining = Some(remaining);
                }
            }
        }

        // Проигрывание примера мелодии (фаза 1): по очереди подсвечиваем
        // и звучат ноты; после последней ноты — переход к повтору ребёнка
        if self.state.mode == 1 && self.state.phase == 1 {
            let queue_len = self.state.play_queue.len();
            let idx = self.state.play_idx as usize;
            if idx < queue_len {
                // Нота звучит ровно один раз — в момент её начала
                if now_ms - self.state.note_started_at < 30.0 {
                    let note = self.state.play_queue[idx];
                    self.play_note(note);
                }
                // Длительность ноты + пауза — переходим к следующей
                if now_ms - self.state.note_started_at >= NOTE_MS + NOTE_GAP_MS {
                    if idx + 1 < queue_len {
                        self.state.play_idx += 1;
                        self.state.note_started_at = now_ms;
                    } else {
                        // Пример окончен — ребёнок повторяет
                        self.state.start_repeat();
                        crate::common::speak("А теперь повтори!", Self::sound_on());
                    }
                }
            }
        }

        // Пауза похвалы после сыгранной мелодии (фаза 3): через 1.5с — новая
        if self.state.mode == 1 && self.state.phase == 3 {
            if let Some(at) = self.state.done_at {
                if now_ms - at >= 1500.0 {
                    self.state.pick_melody();
                    self.state.start_playback();
                    crate::common::speak("Слушай новую мелодию!", Self::sound_on());
                }
            }
        }

        // Автоскрытие сообщения
        if let Some(until) = self.state.msg_until {
            if now_ms >= until {
                self.state.message = None;
                self.state.msg_until = None;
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
            "mode={}|timer={}|remaining={:?}|expired={}|melody={}|phase={}|pos={}/{}|score={}|msg={}",
            self.state.mode,
            TIMER_OPTIONS[self.state.timer_limit].0,
            self.state.timer_remaining,
            self.state.timer_expired,
            MELODIES[self.state.melody_idx].title,
            self.state.phase,
            self.state.repeat_pos,
            MELODIES[self.state.melody_idx].notes.len(),
            self.state.score,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}