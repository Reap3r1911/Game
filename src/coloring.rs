//! Раздел «Раскраска» — спокойная творческая зона для детей с РАС.
//! Настоящая заливка замкнутых областей Flood Fill по контурным раскраскам
//! из крупных студийных эмодзи (docs/index.html, скрытый `coloring-canvas`
//! 320×320, 6 сюжетов: Котёнок, Три котёнка, Овечка, Динозаврик, Паровозик,
//! Бабочка): JS рисует эмодзи и прогоняет пиксельный фильтр выделения границ
//! (разница с соседом > 38 → контур `#1e293b`, иначе белый) — идеальные
//! замкнутые области. «Своё фото» — тот же фильтр по снимку с телефона.
//! Механика: тап по картинке → `window.__coloringFill(x, y, color)`;
//! счётчик закрашенных областей (≥4 — кнопка «Готово! ⭐» загорается
//! зелёным: похвала, +1 звезда, переход к следующему рисунку); «Очистить» —
//! `window.__coloringLoad(current_index)`.
//! Методика РАС: никакой ошибки — любое нажатие цвета или области безопасно;
//! озвучка через `crate::common::speak` + `crate::app_settings()`.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

// ---------- Сюжеты (отрисовка — эмодзи + контурный фильтр в docs/index.html) ----------

/// Название сюжета (JS-список COLORING_SCENES, индекс = индекс сюжета)
struct Scene {
    title: &'static str,
}

const SCENES: [Scene; 6] = [
    Scene { title: "Котёнок" },
    Scene { title: "Три котёнка" },
    Scene { title: "Овечка" },
    Scene { title: "Динозаврик" },
    Scene { title: "Паровозик" },
    Scene { title: "Бабочка" },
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

// ---------- Состояние ----------

struct State {
    /// Индекс текущего сюжета (0..6; 6 — «Своё фото»)
    scene_idx: usize,
    /// Сколько областей закрашено на текущем рисунке (Flood Fill, > 0 пикселей)
    fill_count: usize,
    /// Текущий рисунок — загруженное пользователем фото (бинаризованный контур)
    is_custom: bool,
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
    /// Оффскрин-канвас из index.html: JS рисует эмодзи-контуры и Flood Fill
    source: web_sys::HtmlCanvasElement,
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
        // Оффскрин-канвас из index.html (скрыт через display:none)
        let source = web_sys::window()
            .ok_or_else(|| JsValue::from_str("Нет окна"))?
            .document()
            .ok_or_else(|| JsValue::from_str("Нет документа"))?
            .get_element_by_id("coloring-canvas")
            .ok_or_else(|| JsValue::from_str("Канвас раскраски не найден"))?
            .dyn_into::<web_sys::HtmlCanvasElement>()?;

        let mut app = Self {
            ctx,
            source: source.clone(),
            state: State {
                scene_idx: 0,
                fill_count: 0,
                is_custom: false,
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
        // Отрисовать первый сюжет (эмодзи + контурный фильтр) в offscreen-канвасе
        app.load_current_scene();
        // Озвучка первого сюжета при старте
        crate::common::speak("Раскрасим котёнка! Выбери цвет и нажми на картинку.", Self::sound_on());
        Ok(app)
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Закрашено ли хотя бы 4 области (кнопка «Готово!» загорается зелёным)
    fn enough_colored(&self) -> bool {
        self.state.fill_count >= 4
    }

    /// Сколько областей уже закрашено Flood Fill
    fn colored_count(&self) -> usize {
        self.state.fill_count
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

    /// Очистить рисунок: JS перерисовывает контур текущего сюжета
    fn clear_picture(&mut self) {
        self.load_current_scene();
        self.state.fill_count = 0;
        self.set_message("Рисунок очищен!");
        crate::common::speak("Рисунок очищен. Выбирай цвет!", Self::sound_on());
    }

    /// Кнопка «Готово! ⭐»: похвала, +1 звезда, переход к следующему рисунку
    fn finish_picture(&mut self) {
        self.state.score += 1;
        self.score_bump_requested = true;
        self.set_message("Очень красиво! Отлично! ⭐");
        if self.state.score > 0 && self.state.score % 5 == 0 {
            crate::common::speak("Ура! Пять звёзд! Очень красиво! Отлично!", Self::sound_on());
        } else {
            crate::common::speak("Очень красиво! Отлично!", Self::sound_on());
        }
        // Переход к следующему рисунку (по кругу), без «Своего фото»
        self.state.scene_idx = (self.state.scene_idx + 1) % SCENES.len();
        self.state.is_custom = false;
        self.state.selected_paint = None;
        self.load_current_scene();
    }

    /// Загрузка текущего сюжета в offscreen-канвас JS (`__coloringLoad`)
    fn load_current_scene(&mut self) {
        let Some(window) = web_sys::window() else { return };
        if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__coloringLoad")) {
            if f.is_function() {
                let f: js_sys::Function = f.into();
                let _ = f.call1(&window, &JsValue::from_f64(self.state.scene_idx as f64));
            }
        }
    }

    /// Запрос «Своего фото» у JS (`__coloringPickCustom`): телефон → бинаризация
    fn pick_custom_photo(&mut self) {
        let Some(window) = web_sys::window() else { return };
        if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__coloringPickCustom")) {
            if f.is_function() {
                let f: js_sys::Function = f.into();
                let _ = f.call0(&window);
            }
        }
    }

    /// Подхватить готовое «Своё фото» из JS (флаг __coloringCustomReady)
    fn check_custom_ready(&mut self) {
        let Some(window) = web_sys::window() else { return };
        if let Ok(v) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__coloringCustomReady")) {
            if v.as_bool().unwrap_or(false) {
                let _ = js_sys::Reflect::set(&window, &js_sys::JsString::from("__coloringCustomReady"), &JsValue::FALSE);
                self.state.scene_idx = 6;
                self.state.is_custom = true;
                self.state.fill_count = 0;
                self.state.selected_paint = None;
                self.set_message("Твоя картинка! Раскрашивай!");
                crate::common::speak("Твоя картинка! Раскрашивай!", Self::sound_on());
            }
        }
    }

    /// Тап по картинке: Flood Fill выбранным цветом в локальных координатах
    fn fill_picture(&mut self, x: f64, y: f64) {
        let paint_idx = match self.state.selected_paint {
            Some(p) => p,
            None => {
                self.set_message("Сначала выбери цвет!");
                crate::common::speak("Сначала выбери цвет!", Self::sound_on());
                return;
            }
        };
        if paint_idx >= PAINTS.len() {
            return;
        }
        let color = PAINTS[paint_idx].color;
        let Some(window) = web_sys::window() else { return };
        if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__coloringFill")) {
            if f.is_function() {
                let f: js_sys::Function = f.into();
                // JS возвращает число залитых пикселей: 0 — тап в контур
                // (не считаем), > 0 — область закрашена
                if let Ok(filled) = f.call3(
                    &window,
                    &JsValue::from_f64(x),
                    &JsValue::from_f64(y),
                    &JsValue::from_str(color),
                ) {
                    if filled.as_f64().unwrap_or(0.0) > 0.0 {
                        self.state.fill_count += 1;
                    }
                }
            }
        }
    }

    /// Прямоугольник картинки на главном холсте (50, 165, 320×320)
    fn picture_rect() -> (f64, f64, f64, f64) {
        (50.0, 165.0, 320.0, 320.0)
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
        (16.0, 625.0, 150.0, 44.0)
    }

    /// Прямоугольник кнопки «📷 Фото» (по центру под палитрой)
    fn photo_btn_rect() -> (f64, f64, f64, f64) {
        (176.0, 625.0, 68.0, 44.0)
    }

    /// Прямоугольник кнопки «Готово! ⭐» (справа под палитрой)
    fn done_btn_rect() -> (f64, f64, f64, f64) {
        (254.0, 625.0, 150.0, 44.0)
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

    /// Заголовок раздела — в единой верхней панели App Bar (y=16..60),
    /// центрированный в области x=68..304 (draw_app_bar_title)
    fn draw_header(&mut self) {
        draw_app_bar_title(&self.ctx, "Раскраска");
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
        // Название сюжета по центру («Своё фото» — отдельный режим)
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 17px Arial");
        let title = if self.state.is_custom { "Своё фото" } else { SCENES[self.state.scene_idx].title };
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

    /// Рисунок текущего сюжета: SVG-контур из offscreen-канваса (320×320)
    /// по центру холста в красивой рамке. Заливку (Flood Fill) выполняет JS.
    fn draw_picture(&mut self) {
        let ctx = self.ctx.clone();
        // Белая тактильная подложка-«лист» (рамка 42..378 × 157..493)
        draw_tactile_card(&ctx, 42.0, 157.0, 336.0, 336.0, 16.0, "#fffdf7", "#e0d8c8");
        // Собственно картинка: (50, 165, 320×320)
        let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.source, 50.0, 165.0, 320.0, 320.0,
        );

        // Счётчик закрашенных областей (малый текст под листом)
        let colored = self.colored_count();
        ctx.set_fill_style_str("#78909c");
        ctx.set_font("12px Arial");
        let s = if self.state.is_custom {
            format!("Твоё фото: закрашено областей: {}", colored)
        } else {
            format!("Закрашено областей: {}", colored)
        };
        let tw = text_width(&ctx, &s);
        let _ = ctx.fill_text(&s, (CANVAS_W - tw) / 2.0, 508.0);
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

        // «📷 Фото» — загрузить свою картинку-раскраску (JS бинаризует в контур)
        let (px, py, pw, ph) = Self::photo_btn_rect();
        draw_tactile_card(&ctx, px, py, pw, ph, 12.0, "#ede7f6", "#b39ddb");
        ctx.set_fill_style_str("#4527a0");
        ctx.set_font(&format!("bold 16px {}", EMOJI_FONT));
        let label = "📷";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, px + (pw - tw) / 2.0, py + ph / 2.0 + 6.0);

        // «Готово! ⭐» — серая, пока областей < 4; зелёная тактильная, когда ≥ 4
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
            self.state.is_custom = false;
            self.state.fill_count = 0;
            self.state.selected_paint = None;
            self.load_current_scene();
            return;
        }
        let (rx, ry, rw, rh) = (364.0, 79.0, 32.0, 32.0);
        if point_in_rect(x, y, rx, ry, rw, rh) {
            self.state.scene_idx = (self.state.scene_idx + 1) % SCENES.len();
            self.state.is_custom = false;
            self.state.fill_count = 0;
            self.state.selected_paint = None;
            self.load_current_scene();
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

        // Кнопка «📷 Фото» — загрузить свою картинку с телефона
        if point_in_rect(x, y, Self::photo_btn_rect().0, Self::photo_btn_rect().1, Self::photo_btn_rect().2, Self::photo_btn_rect().3) {
            self.pick_custom_photo();
            return;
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
                self.set_message(&format!("Раскрась ещё {} область!", need));
                crate::common::speak("Раскрась ещё немного деталей!", Self::sound_on());
            }
            return;
        }

        // Картинка: Flood Fill в локальных координатах (50,165,320×320).
        // JS заливает только замкнутую область под пальцем и не перекрашивает
        // тёмные контуры; Rust считает область только при > 0 залитых пикселей.
        let (px, py, pw, ph) = Self::picture_rect();
        if point_in_rect(x, y, px, py, pw, ph) {
            self.fill_picture(x - px, y - py);
        }
    }

    pub fn on_mouse_move(&mut self, _x: f64, _y: f64) {}
    pub fn on_mouse_up(&mut self) {}

    /// Кадр: анимации + отрисовка
    pub fn tick_with(&mut self, shared: &mut crate::SharedRef) {
        let now_ms = js_sys::Date::now();
        let dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);
        self.last_frame_ms = now_ms;

        // «Своё фото» готово в JS — переходим на него
        self.check_custom_ready();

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
            "scene={}|fills={}|custom={}|paint={:?}|score={}|msg={}",
            self.state.scene_idx,
            self.state.fill_count,
            self.state.is_custom,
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
