//! Раздел «Раскраска» — спокойная творческая зона для детей с РАС.
//! 6 крупных милых векторных рисунков (Котёнок, Три котёнка, Овечка,
//! Динозаврик, Паровозик, Бабочка) с толстым тёмным контуром `#2c3e50` (4px).
//! Каждая картинка — из 7–9 крупных отдельных зон-деталей с явным хит-тестом.
//! Механика: тап-заливка выбранным цветом из палитры из 8 баночек
//! (краски + белый ластик), озвучка названия цвета голосом, кнопка «Очистить»
//! и кнопка «Готово! ⭐» (загорается зелёным при ≥4 окрашенных деталях:
//! похвала «Очень красиво! Отлично!», +1 звезда, переход к следующему рисунку).
//! Методика РАС: никакой ошибки — любое нажатие цвета или детали безопасно;
//! плавные блики при заливке; озвучка через `crate::common::speak` +
//! `crate::app_settings()`.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

/// Цвет обводки деталей рисунка (тёмный графитовый, толстый 4px)
const OUTLINE: &str = "#2c3e50";

/// Светло-кремовый цвет незалитой детали
const BLANK_FILL: &str = "#ffffff";

/// Допуск попадания пальцем (логические px): мелкие детали (ушки овечки,
/// пластины динозаврика, усики бабочки, бантики) меньше кончика пальца
/// на смартфоне — хит-тест расширен на 6px во все стороны (финальное QA
/// 22.12.2026). Отрисовка не меняется — расширяется только зона нажатия.
const TOUCH_PAD: f64 = 6.0;

// ---------- Геометрия деталей ----------

/// Тип фигуры детали (хит-тест и отрисовка)
#[derive(Clone, Copy)]
enum Shape {
    /// Круг: центр + радиус
    Circle(f64, f64, f64),
    /// Эллипс: центр + полуоси + поворот (рад)
    Ellipse(f64, f64, f64, f64, f64),
    /// Прямоугольник со скруглением
    Rect(f64, f64, f64, f64, f64),
    /// Треугольник: 3 вершины
    Tri([(f64, f64); 3]),
}

/// Одна зона-деталь рисунка
struct Part {
    shape: Shape,
    /// Выбранный цвет (None — не окрашена, белая)
    color: Option<&'static str>,
    /// Момент заливки (мс) — для мягкого эффекта блика
    filled_at: Option<f64>,
}

impl Part {
    fn new(shape: Shape) -> Self {
        Self { shape, color: None, filled_at: None }
    }

    /// Хит-тест попадания точки в деталь (с допуском пальца TOUCH_PAD)
    fn hit(&self, x: f64, y: f64) -> bool {
        match self.shape {
            Shape::Circle(cx, cy, r) => {
                let rr = r + TOUCH_PAD;
                (x - cx).powi(2) + (y - cy).powi(2) <= rr * rr
            }
            Shape::Ellipse(cx, cy, rx, ry, rot) => {
                // Поворот точки в систему координат эллипса
                let dx = x - cx;
                let dy = y - cy;
                let cos = (-rot).cos();
                let sin = (-rot).sin();
                let lx = dx * cos - dy * sin;
                let ly = dx * sin + dy * cos;
                let rx2 = rx + TOUCH_PAD;
                let ry2 = ry + TOUCH_PAD;
                (lx * lx) / (rx2 * rx2) + (ly * ly) / (ry2 * ry2) <= 1.0
            }
            Shape::Rect(rx, ry, w, h, _r) => {
                x >= rx - TOUCH_PAD && x <= rx + w + TOUCH_PAD
                    && y >= ry - TOUCH_PAD && y <= ry + h + TOUCH_PAD
            }
            Shape::Tri([p1, p2, p3]) => {
                point_in_tri(x, y, p1, p2, p3)
                    || dist_to_seg(x, y, p1, p2) <= TOUCH_PAD
                    || dist_to_seg(x, y, p2, p3) <= TOUCH_PAD
                    || dist_to_seg(x, y, p3, p1) <= TOUCH_PAD
            }
        }
    }

    /// Отрисовка детали: заливка (цвет или белый) + толстый контур 4px
    fn draw(&self, ctx: &CanvasRenderingContext2d) {
        let fill = self.color.unwrap_or(BLANK_FILL);
        match self.shape {
            Shape::Circle(cx, cy, r) => {
                ctx.begin_path();
                let _ = ctx.arc(cx, cy, r, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(fill);
                ctx.fill();
                ctx.set_stroke_style_str(OUTLINE);
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
            Shape::Ellipse(cx, cy, rx, ry, rot) => {
                ctx.save();
                let _ = ctx.translate(cx, cy);
                let _ = ctx.rotate(rot);
                ctx.begin_path();
                let _ = ctx.ellipse(0.0, 0.0, rx, ry, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(fill);
                ctx.fill();
                ctx.set_stroke_style_str(OUTLINE);
                ctx.set_line_width(4.0);
                ctx.stroke();
                ctx.restore();
            }
            Shape::Rect(x, y, w, h, r) => {
                ctx.begin_path();
                round_rect(ctx, x, y, w, h, r);
                ctx.set_fill_style_str(fill);
                ctx.fill();
                ctx.set_stroke_style_str(OUTLINE);
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
            Shape::Tri([p1, p2, p3]) => {
                ctx.begin_path();
                ctx.move_to(p1.0, p1.1);
                ctx.line_to(p2.0, p2.1);
                ctx.line_to(p3.0, p3.1);
                ctx.close_path();
                ctx.set_fill_style_str(fill);
                ctx.fill();
                ctx.set_stroke_style_str(OUTLINE);
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
        }
    }
}

/// Проверка точки в треугольнике (знакопеременная площадь)
fn point_in_tri(x: f64, y: f64, a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    let d1 = sign(x, y, a, b);
    let d2 = sign(x, y, b, c);
    let d3 = sign(x, y, c, a);
    let has_neg = (d1 < 0.0) || (d2 < 0.0) || (d3 < 0.0);
    let has_pos = (d1 > 0.0) || (d2 > 0.0) || (d3 > 0.0);
    !(has_neg && has_pos)
}

/// Расстояние от точки до отрезка (допуск хит-теста треугольников)
fn dist_to_seg(px: f64, py: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        ((px - a.0) * dx + (py - a.1) * dy) / len2
    } else {
        0.0
    };
    let t = t.clamp(0.0, 1.0);
    let cx = a.0 + t * dx;
    let cy = a.1 + t * dy;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

fn sign(x: f64, y: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    (x - b.0) * (a.1 - b.1) - (a.0 - b.0) * (y - b.1)
}

// ---------- Сюжеты ----------

/// fabrika: создаёт набор деталей одного сюжета
type PartsFactory = fn() -> Vec<Part>;

/// Название сюжета + фабрика деталей
struct Scene {
    title: &'static str,
    make: PartsFactory,
}

const SCENES: [Scene; 6] = [
    Scene { title: "Котёнок", make: make_kitten },
    Scene { title: "Три котёнка", make: make_three_kittens },
    Scene { title: "Овечка", make: make_sheep },
    Scene { title: "Динозаврик", make: make_dino },
    Scene { title: "Паровозик", make: make_train },
    Scene { title: "Бабочка", make: make_butterfly },
];

// ---------- Палитра ----------

/// Баночка-краска в палитре
struct Paint {
    name: &'static str,
    color: &'static str,
}

/// 8 баночек: 7 красок + белый ластик
const PAINTS: [Paint; 8] = [
    Paint { name: "Красный", color: "#e53935" },
    Paint { name: "Оранжевый", color: "#fb8c00" },
    Paint { name: "Жёлтый", color: "#fdd835" },
    Paint { name: "Зелёный", color: "#43a047" },
    Paint { name: "Голубой", color: "#29b6f6" },
    Paint { name: "Синий", color: "#1e88e5" },
    Paint { name: "Фиолетовый", color: "#8e24aa" },
    Paint { name: "Розовый", color: "#ec407a" },
];

/// Белый ластик (индекс 7 в палитре — отдельная кнопка «Очистить» дублирует)
const ERASER: &str = "#ffffff";

// ---------- Состояние ----------

struct State {
    /// Индекс текущего сюжета (0..6)
    scene_idx: usize,
    /// Детали текущего рисунка
    parts: Vec<Part>,
    /// Индекс выбранной баночки (None — не выбрана)
    selected_paint: Option<usize>,
    message: Option<String>,
    msg_until: Option<f64>,
    score: u32,
}

// ---------- Приложение ----------

/// Приложение раздела «Раскраска»
pub struct ColoringApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    /// Сжатие баночек при клике (упругий отклик)
    btn_press: [f64; 8],
    last_frame_ms: f64,
    pub score_bump_requested: bool,
    pub menu_requested: bool,
    #[allow(dead_code)]
    pub goto_section: Option<usize>,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,
}

impl ColoringApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let app = Self {
            ctx,
            state: State {
                scene_idx: 0,
                parts: (SCENES[0].make)(),
                selected_paint: None,
                message: None,
                msg_until: None,
                score: 0,
            },
            btn_press: [0.0; 8],
            last_frame_ms: js_sys::Date::now(),
            score_bump_requested: false,
            menu_requested: false,
            goto_section: None,
            show_help: false,
        };
        // Озвучка первого сюжета при старте
        crate::common::speak("Раскрасим котёнка! Выбери цвет и нажми на картинку.", Self::sound_on());
        Ok(app)
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Окрашено ли хотя бы 4 детали (кнопка «Готово!» загорается зелёным)
    fn enough_colored(&self) -> bool {
        self.state.parts.iter().filter(|p| p.color.is_some()).count() >= 4
    }

    /// Сколько деталей уже окрашено
    fn colored_count(&self) -> usize {
        self.state.parts.iter().filter(|p| p.color.is_some()).count()
    }

    fn set_message(&mut self, msg: &str) {
        self.state.message = Some(msg.to_string());
        let keep = msg.contains("Отлично") || msg.contains("красиво");
        self.state.msg_until = if keep {
            None
        } else {
            Some(js_sys::Date::now() + 1800.0)
        };
    }

    /// Выбрать баночку-краску: подсветка + озвучка названия цвета
    fn select_paint(&mut self, idx: usize) {
        self.state.selected_paint = Some(idx);
        if idx < PAINTS.len() {
            let name = PAINTS[idx].name;
            crate::common::speak(&format!("{}!", name), Self::sound_on());
        }
    }

    /// Очистить рисунок: все детали снова белые
    fn clear_picture(&mut self) {
        for p in self.state.parts.iter_mut() {
            p.color = None;
            p.filled_at = None;
        }
        self.set_message("Рисунок очищен!");
        crate::common::speak("Рисунок очищен. Выбирай цвет!", Self::sound_on());
    }

    /// Кнопка «Готово! ⭐»: похвала, +1 звезда, переход к следующему рисунку
    fn finish_picture(&mut self) {
        self.state.score += 1;
        self.score_bump_requested = true;
        self.set_message("Очень красиво! Отлично! ⭐");
        // Похвала: серия из 5 шагов завершена — «Ура! Пять звёзд! Отлично!»
        if self.state.score > 0 && self.state.score % 5 == 0 {
            crate::common::speak("Ура! Пять звёзд! Очень красиво! Отлично!", Self::sound_on());
        } else {
            crate::common::speak("Очень красиво! Отлично!", Self::sound_on());
        }
        // Переход к следующему рисунку (по кругу)
        self.state.scene_idx = (self.state.scene_idx + 1) % SCENES.len();
        self.state.parts = (SCENES[self.state.scene_idx].make)();
        self.state.selected_paint = None;
    }

    /// Нажатие на деталь рисунка: заливка выбранным цветом (+ мягкий блик)
    fn fill_part(&mut self, idx: usize) {
        let paint_idx = match self.state.selected_paint {
            Some(p) => p,
            None => {
                // Цвет ещё не выбран — мягкая подсказка
                self.set_message("Сначала выбери цвет!");
                crate::common::speak("Сначала выбери цвет!", Self::sound_on());
                return;
            }
        };
        let color = if paint_idx < PAINTS.len() { PAINTS[paint_idx].color } else { ERASER };
        let part = &mut self.state.parts[idx];
        part.color = Some(color);
        part.filled_at = Some(js_sys::Date::now());
    }

    // ---------- Геометрия ----------

    /// Прямоугольник i-й баночки палитры (8 круглых баночек в ряд, y=545..665)
    fn paint_rect(i: usize) -> (f64, f64, f64, f64) {
        let bw = 44.0;
        let gap = 4.0;
        let total = bw * 8.0 + gap * 7.0;
        let start_x = (CANVAS_W - total) / 2.0;
        (start_x + i as f64 * (bw + gap), 560.0, bw, bw)
    }

    /// Прямоугольник кнопки «Очистить» (слева под палитрой)
    fn clear_btn_rect() -> (f64, f64, f64, f64) {
        (30.0, 625.0, 160.0, 44.0)
    }

    /// Прямоугольник кнопки «Готово! ⭐» (справа под палитрой)
    fn done_btn_rect() -> (f64, f64, f64, f64) {
        (230.0, 625.0, 160.0, 44.0)
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();
        // Фон — динамический цвет неба по погоде + мягкие холмы травы
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        crate::common::draw_grass_hills(&ctx);

        self.draw_header();
        self.draw_scene_switcher();
        self.draw_picture();
        self.draw_palette();
        self.draw_action_buttons();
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
                "Выбери цветную баночку внизу — и нажми на картинку, чтобы раскрасить её. Кнопка «Очистить» сотрёт краску, а кнопка «Готово! ⭐» похвалит тебя, когда раскрасишь хотя бы 4 детали. Раскрась котёнка, овечку, динозаврика или паровозик — как тебе нравится!",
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
        let title = "Раскраска";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Переключатель сюжетов: кнопки «‹» и «›» по краям + название по центру
    fn draw_scene_switcher(&mut self) {
        let ctx = self.ctx.clone();
        // Тактильная карточка-подложка (y=74..116, единая строка настроек)
        draw_tactile_card(&ctx, 16.0, 74.0, 388.0, 42.0, 14.0, "#ffffff", "#cfd8dc");
        // Кнопка «‹» (предыдущий сюжет)
        let (lx, ly, lw, lh) = (24.0, 79.0, 32.0, 32.0);
        ctx.begin_path();
        round_rect(&ctx, lx, ly, lw, lh, 10.0);
        ctx.set_fill_style_str("#eceff1");
        ctx.fill();
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 20px Arial");
        let _ = ctx.fill_text("‹", lx + lw / 2.0 - 4.0, ly + lh / 2.0 + 7.0);
        // Название сюжета по центру
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 17px Arial");
        let title = SCENES[self.state.scene_idx].title;
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 79.0 + 32.0 / 2.0 + 6.0);
        // Кнопка «›» (следующий сюжет)
        let (rx, ry, rw, rh) = (364.0, 79.0, 32.0, 32.0);
        ctx.begin_path();
        round_rect(&ctx, rx, ry, rw, rh, 10.0);
        ctx.set_fill_style_str("#eceff1");
        ctx.fill();
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 20px Arial");
        let _ = ctx.fill_text("›", rx + rw / 2.0 - 4.0, ry + rh / 2.0 + 7.0);
    }

    /// Рисунок текущего сюжета: все детали (заливка + контур 4px) + блик заливки
    fn draw_picture(&mut self) {
        let ctx = self.ctx.clone();
        // Белая тактильная подложка-«лист» под рисунком (y=130..530)
        draw_tactile_card(&ctx, 20.0, 130.0, 380.0, 400.0, 18.0, "#fffdf7", "#e0d8c8");

        let now = js_sys::Date::now();
        for part in self.state.parts.iter() {
            part.draw(&ctx);
            // Мягкий блик при свежей заливке (первые 400 мс): белое кольцо
            if let Some(at) = part.filled_at {
                let age = now - at;
                if age < 400.0 {
                    let t = age / 400.0;
                    ctx.save();
                    ctx.set_global_alpha((1.0 - t) * 0.5);
                    match part.shape {
                        Shape::Circle(cx, cy, r) => {
                            ctx.begin_path();
                            let _ = ctx.arc(cx, cy, r + 6.0 * t, 0.0, std::f64::consts::PI * 2.0);
                            ctx.set_stroke_style_str("#ffffff");
                            ctx.set_line_width(3.0);
                            ctx.stroke();
                        }
                        _ => {}
                    }
                    ctx.restore();
                }
            }
        }

        // Счётчик окрашенных деталей (малый текст под листом)
        let colored = self.colored_count();
        let total = self.state.parts.len();
        ctx.set_fill_style_str("#78909c");
        ctx.set_font("12px Arial");
        let s = format!("Окрашено деталей: {} из {}", colored, total);
        let tw = text_width(&ctx, &s);
        let _ = ctx.fill_text(&s, (CANVAS_W - tw) / 2.0, 543.0);
    }

    /// Палитра: 8 крупных круглых баночек-красок (y=560..604)
    fn draw_palette(&mut self) {
        let ctx = self.ctx.clone();
        for i in 0..PAINTS.len() {
            let (bx, by, bw, bh) = Self::paint_rect(i);
            let press = self.btn_press[i];
            // Приподнимается при выборе / сжатии (упругий отклик)
            let lift = if self.state.selected_paint == Some(i) { 4.0 } else { 0.0 };
            let scale = 1.0 - press * 0.1;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0 - lift;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            // Тень баночки
            ctx.begin_path();
            let _ = ctx.arc(0.0, 4.0, bw / 2.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#cfd8dc");
            ctx.fill();
            // Тело баночки — цвет краски
            ctx.begin_path();
            let _ = ctx.arc(0.0, 0.0, bw / 2.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str(PAINTS[i].color);
            ctx.fill();
            // Белая крышечка сверху
            ctx.begin_path();
            let _ = ctx.arc(0.0, -bw / 2.0 + 6.0, 8.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#ffffff");
            ctx.fill();
            // Рамка выбранной баночки (мягкая зелёная)
            if self.state.selected_paint == Some(i) {
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, bw / 2.0 + 4.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(3.0);
                ctx.stroke();
            }
            ctx.restore();
        }
    }

    /// Кнопки «Очистить» и «Готово! ⭐» под палитрой (y=625..669)
    fn draw_action_buttons(&mut self) {
        let ctx = self.ctx.clone();
        // «Очистить» — спокойная серо-голубая тактильная кнопка
        let (cx, cy, cw, ch) = Self::clear_btn_rect();
        draw_tactile_card(&ctx, cx, cy, cw, ch, 12.0, "#eceff1", "#cfd8dc");
        ctx.set_fill_style_str("#455a64");
        ctx.set_font("bold 16px Arial");
        let label = "Очистить";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, cx + (cw - tw) / 2.0, cy + ch / 2.0 + 6.0);

        // «Готово! ⭐» — серая, пока деталей < 4; зелёная тактильная, когда ≥ 4
        let (dx, dy, dw, dh) = Self::done_btn_rect();
        let ready = self.enough_colored();
        draw_tactile_card(
            &ctx,
            dx,
            dy,
            dw,
            dh,
            12.0,
            if ready { "#a5d6a7" } else { "#eceff1" },
            if ready { "#81c784" } else { "#cfd8dc" },
        );
        ctx.set_fill_style_str(if ready { "#1b5e20" } else { "#90a4ae" });
        ctx.set_font(&format!("bold 16px {}", EMOJI_FONT));
        let label = "Готово! ⭐";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, dx + (dw - tw) / 2.0, dy + dh / 2.0 + 6.0);
    }

    /// Сообщение на траве (y=700) — над жетонной доской (y=786)
    fn draw_message(&mut self) {
        if let Some(msg) = &self.state.message {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str(if msg.contains("Отлично") || msg.contains("красиво") {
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
                "Выбери цветную баночку внизу — и нажми на картинку, чтобы раскрасить её. Кнопка «Очистить» сотрёт краску, а кнопка «Готово! ⭐» похвалит тебя, когда раскрасишь хотя бы 4 детали.",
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

        // Переключатель сюжетов: «‹» — предыдущий, «›» — следующий
        let (lx, ly, lw, lh) = (24.0, 79.0, 32.0, 32.0);
        if point_in_rect(x, y, lx, ly, lw, lh) {
            self.state.scene_idx = (self.state.scene_idx + SCENES.len() - 1) % SCENES.len();
            self.state.parts = (SCENES[self.state.scene_idx].make)();
            self.state.selected_paint = None;
            return;
        }
        let (rx, ry, rw, rh) = (364.0, 79.0, 32.0, 32.0);
        if point_in_rect(x, y, rx, ry, rw, rh) {
            self.state.scene_idx = (self.state.scene_idx + 1) % SCENES.len();
            self.state.parts = (SCENES[self.state.scene_idx].make)();
            self.state.selected_paint = None;
            return;
        }

        // Палитра: выбор баночки-краски (+ озвучка названия цвета)
        for i in 0..PAINTS.len() {
            let (bx, by, bw, bh) = Self::paint_rect(i);
            if point_in_rect(x, y, bx, by - 4.0, bw, bh + 8.0) {
                self.btn_press[i] = 1.0;
                self.select_paint(i);
                return;
            }
        }

        // Кнопка «Очистить»
        if point_in_rect(x, y, Self::clear_btn_rect().0, Self::clear_btn_rect().1, Self::clear_btn_rect().2, Self::clear_btn_rect().3) {
            self.clear_picture();
            return;
        }

        // Кнопка «Готово! ⭐» — активна только при ≥ 4 окрашенных деталях
        if point_in_rect(x, y, Self::done_btn_rect().0, Self::done_btn_rect().1, Self::done_btn_rect().2, Self::done_btn_rect().3) {
            if self.enough_colored() {
                self.finish_picture();
            } else {
                // Мягкая подсказка: ещё не хватает деталей
                let need = 4 - self.colored_count();
                self.set_message(&format!("Раскрась ещё {} деталь!", need));
                crate::common::speak("Раскрась ещё немного деталей!", Self::sound_on());
            }
            return;
        }

        // Детали рисунка: заливка выбранным цветом. Хит-тест — в обратном
        // порядке отрисовки (сверху вниз): поздние детали рисуются ПОВЕРХ
        // ранних, поэтому тап должен красить ту деталь, которая ВИДНА в этой
        // точке. Прямой порядок красть бы тапы у верхних деталей: брюшко
        // динозаврика, мордочка и бантик котёнка, ушки овечки и кружки на
        // крыльях бабочки были полностью недостижимы (финальное QA 22.12.2026).
        for (i, part) in self.state.parts.iter().enumerate().rev() {
            if part.hit(x, y) {
                self.fill_part(i);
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

        // Сжатие баночек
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
            "scene={}|colored={}/{}|paint={:?}|score={}|msg={}",
            self.state.scene_idx,
            self.colored_count(),
            self.state.parts.len(),
            self.state.selected_paint,
            self.state.score,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}

// ---------- Фабрики сюжетов (6 рисунков по 7–9 зон) ----------

/// 1. «Котёнок»: голова, ушки ×2, бантик, мордочка, туловище, хвостик, клубок
fn make_kitten() -> Vec<Part> {
    vec![
        // Туловище (эллипс под головой)
        Part::new(Shape::Ellipse(210.0, 400.0, 70.0, 85.0, 0.0)),
        // Хвостик (изогнутый — эллипс сбоку)
        Part::new(Shape::Ellipse(300.0, 420.0, 55.0, 18.0, -0.5)),
        // Голова (большой круг)
        Part::new(Shape::Circle(210.0, 270.0, 75.0)),
        // Ушко левое (треугольник)
        Part::new(Shape::Tri([(160.0, 225.0), (140.0, 165.0), (195.0, 200.0)])),
        // Ушко правое (треугольник)
        Part::new(Shape::Tri([(260.0, 225.0), (280.0, 165.0), (225.0, 200.0)])),
        // Бантик (два треугольника + узел — одна зона: лента слева)
        Part::new(Shape::Tri([(185.0, 340.0), (150.0, 325.0), (165.0, 355.0)])),
        // Мордочка (oval ниже центра головы)
        Part::new(Shape::Ellipse(210.0, 295.0, 40.0, 30.0, 0.0)),
        // Клубок (круг справа внизу)
        Part::new(Shape::Circle(330.0, 480.0, 32.0)),
    ]
}

/// 2. «Три котёнка»: три головы + три туловища + бантик центрального
fn make_three_kittens() -> Vec<Part> {
    vec![
        // Рыжий котёнок (слева): туловище + голова
        Part::new(Shape::Ellipse(90.0, 420.0, 45.0, 60.0, 0.0)),
        Part::new(Shape::Circle(90.0, 320.0, 48.0)),
        // Серый котёнок (центр): туловище + голова
        Part::new(Shape::Ellipse(210.0, 420.0, 45.0, 60.0, 0.0)),
        Part::new(Shape::Circle(210.0, 320.0, 48.0)),
        // Котёнок с бантиком (справа): туловище + голова
        Part::new(Shape::Ellipse(330.0, 420.0, 45.0, 60.0, 0.0)),
        Part::new(Shape::Circle(330.0, 320.0, 48.0)),
        // Бантик центрального котёнка (зона)
        Part::new(Shape::Tri([(210.0, 365.0), (180.0, 352.0), (192.0, 378.0)])),
    ]
}

/// 3. «Овечка»: кудрявое облачко-шубка, мордочка, ушки ×2, ножки ×2, цветочек
fn make_sheep() -> Vec<Part> {
    vec![
        // Шубка — кудрявое облако (большой эллипс)
        Part::new(Shape::Ellipse(210.0, 330.0, 105.0, 80.0, 0.0)),
        // Кудри по краю шубки (три круга-«облачка»)
        Part::new(Shape::Circle(140.0, 290.0, 38.0)),
        Part::new(Shape::Circle(280.0, 290.0, 38.0)),
        // Мордочка (oval спереди шубки)
        Part::new(Shape::Ellipse(210.0, 390.0, 42.0, 34.0, 0.0)),
        // Ушко левое
        Part::new(Shape::Ellipse(165.0, 370.0, 16.0, 10.0, -0.4)),
        // Ушко правое
        Part::new(Shape::Ellipse(255.0, 370.0, 16.0, 10.0, 0.4)),
        // Ножки (два прямоугольника)
        Part::new(Shape::Rect(165.0, 400.0, 22.0, 55.0, 8.0)),
        Part::new(Shape::Rect(235.0, 400.0, 22.0, 55.0, 8.0)),
        // Цветочек рядом (круг-сердцевина)
        Part::new(Shape::Circle(340.0, 470.0, 20.0)),
    ]
}

/// 4. «Динозаврик»: тело, пластины на спине ×3, животик, голова, шея, солнышко
fn make_dino() -> Vec<Part> {
    vec![
        // Тело (большой эллипс)
        Part::new(Shape::Ellipse(200.0, 380.0, 95.0, 65.0, 0.0)),
        // Пластина на спине 1 (треугольник)
        Part::new(Shape::Tri([(150.0, 320.0), (170.0, 280.0), (190.0, 320.0)])),
        // Пластина на спине 2 (треугольник)
        Part::new(Shape::Tri([(195.0, 315.0), (215.0, 272.0), (235.0, 315.0)])),
        // Пластина на спине 3 (треугольник)
        Part::new(Shape::Tri([(240.0, 320.0), (260.0, 282.0), (280.0, 320.0)])),
        // Животик (эллипс внутри тела)
        Part::new(Shape::Ellipse(200.0, 400.0, 60.0, 40.0, 0.0)),
        // Шея (прямоугольник-труба вверх)
        Part::new(Shape::Rect(270.0, 250.0, 34.0, 90.0, 12.0)),
        // Голова (круг сверху шеи)
        Part::new(Shape::Circle(287.0, 230.0, 38.0)),
        // Солнышко (круг в углу)
        Part::new(Shape::Circle(80.0, 190.0, 30.0)),
    ]
}

/// 5. «Паровозик»: труба, кабина, котёл, колёса ×2, дымок, рельсы
fn make_train() -> Vec<Part> {
    vec![
        // Котёл (горизонтальный цилиндр — скруглённый прямоугольник)
        Part::new(Shape::Rect(120.0, 330.0, 180.0, 70.0, 20.0)),
        // Кабина (квадрат сзади)
        Part::new(Shape::Rect(300.0, 290.0, 70.0, 110.0, 12.0)),
        // Труба (вертикальная труба спереди)
        Part::new(Shape::Rect(140.0, 260.0, 26.0, 70.0, 8.0)),
        // Дымок (круг над трубой)
        Part::new(Shape::Circle(153.0, 225.0, 24.0)),
        // Колесо левое
        Part::new(Shape::Circle(170.0, 430.0, 30.0)),
        // Колесо правое
        Part::new(Shape::Circle(290.0, 430.0, 30.0)),
        // Рельсы (длинная планка под колёсами)
        Part::new(Shape::Rect(90.0, 470.0, 300.0, 16.0, 6.0)),
    ]
}

/// 6. «Бабочка»: туловище, верхние крылья ×2, нижние крылья ×2, кружочки ×2, усики
fn make_butterfly() -> Vec<Part> {
    vec![
        // Туловище (вертикальный овал по центру)
        Part::new(Shape::Ellipse(210.0, 340.0, 16.0, 70.0, 0.0)),
        // Верхнее левое крыло (большой овал)
        Part::new(Shape::Ellipse(130.0, 280.0, 65.0, 48.0, -0.3)),
        // Верхнее правое крыло (большой овал)
        Part::new(Shape::Ellipse(290.0, 280.0, 65.0, 48.0, 0.3)),
        // Нижнее левое крыло (овал поменьше)
        Part::new(Shape::Ellipse(145.0, 390.0, 50.0, 38.0, 0.25)),
        // Нижнее правое крыло (овал поменьше)
        Part::new(Shape::Ellipse(275.0, 390.0, 50.0, 38.0, -0.25)),
        // Кружочек на левом верхнем крыле
        Part::new(Shape::Circle(125.0, 275.0, 14.0)),
        // Кружочек на правом верхнем крыле
        Part::new(Shape::Circle(295.0, 275.0, 14.0)),
        // Усики (две тонкие планки от головы)
        Part::new(Shape::Rect(196.0, 250.0, 8.0, 30.0, 4.0)),
    ]
}