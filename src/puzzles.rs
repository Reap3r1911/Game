//! Раздел «Пазлы» — спокойный пазл без фрустрации для детей с РАС.
//! 6 встроенных сюжетов (Три котёнка, Овечка, Динозаврик, Паровозик,
//! Подводный мир, Космос) рисуются на скрытом оффскрин-канвасе
//! `puzzle-source-canvas` (300×300) прямо в Rust; кнопка «📷 Своё фото»
//! вызывает JS-мост `window.__pickPuzzleImage()` — пользовательское фото
//! с телефона обрезается по центру (cover) на тот же канвас, и Rust
//! подхватывает его по флагу `window.__puzzleCustomReady`.
//! Механика: «нажал деталь внизу → нажал пустой слот сверху»; сложности
//! 2×2 (4 детали) и 3×3 (9 деталей); после 2 ошибок подряд нужная клетка
//! мягко подсвечивается зелёной рамкой #66bb6a (безошибочное обучение);
//! при сборке — похвала «Ура! Картинка собрана! Отлично!», +1 звезда на
//! жетонную доску и переход к следующей картинке через 1.5с.

use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android) — вместо чёрно-белых контуров
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

// ---------- Геометрия ----------

/// Поле сборки: x=60, y=175, 300×300 (по центру экрана)
const FIELD_X: f64 = 60.0;
const FIELD_Y: f64 = 175.0;
const FIELD_SIZE: f64 = 300.0;

/// Лоток деталей: y=495..665
const TRAY_TOP: f64 = 495.0;

// ---------- Сюжеты ----------

/// Встроенные сюжеты (названия для озвучки)
const SCENE_TITLES: [&str; 6] = [
    "Три котёнка",
    "Овечка",
    "Динозаврик",
    "Паровозик",
    "Подводный мир",
    "Космос",
];

/// Состояние приложения
struct State {
    /// Индекс текущей картинки (0..6; 6 = пользовательское фото)
    scene_idx: usize,
    /// Пользовательское фото загружено и используется
    custom_photo: bool,
    /// Сложность: 0 = 2×2 (4 детали), 1 = 3×3 (9 деталей)
    difficulty: usize,
    /// Кол-во деталей по сложности
    pieces: usize,
    /// Порядок слотов в лотке (перемешан Фишером–Йетсом): tray[i] — id детали
    tray: Vec<usize>,
    /// Занята ли клетка поля слотом с id детали (None — пуста)
    placed: Vec<Option<usize>>,
    /// Выбранная деталь в лотке (id) или None
    selected: Option<usize>,
    /// Ошибок подряд по выбранной детали (после 2 — подсветка нужного слота)
    wrong_streak: u32,
    /// Подсвеченный слот (нужная клетка после 2 ошибок), пока не исправлено
    hint_slot: Option<usize>,
    /// Все ли детали собраны
    solved: bool,
    /// Момент завершения сборки (мс) — переход к следующей картинке через 1.5с
    solved_at: Option<f64>,
    message: Option<String>,
    msg_until: Option<f64>,
    score: u32,
}

impl State {
    fn new() -> Self {
        Self {
            scene_idx: 0,
            custom_photo: false,
            difficulty: 0,
            pieces: 4,
            tray: Vec::new(),
            placed: vec![None; 4],
            selected: None,
            wrong_streak: 0,
            hint_slot: None,
            solved: false,
            solved_at: None,
            message: None,
            msg_until: None,
            score: 0,
        }
    }

    /// Начать новый раунд для текущей сложности: перемешать детали Фишером–Йетсом
    fn start_round(&mut self) {
        self.pieces = if self.difficulty == 0 { 4 } else { 9 };
        self.placed = vec![None; self.pieces];
        self.tray = (0..self.pieces).collect();
        // Фишер–Йетс
        let mut seed = js_sys::Date::now() as u32 | 1;
        for i in (1..self.tray.len()).rev() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let j = (seed >> 8) as usize % (i + 1);
            self.tray.swap(i, j);
        }
        self.selected = None;
        self.wrong_streak = 0;
        self.hint_slot = None;
        self.solved = false;
        self.solved_at = None;
    }

    /// Название текущей картинки (для озвучки и подписи)
    fn scene_title(&self) -> &'static str {
        if self.custom_photo {
            "Твоя картинка"
        } else {
            SCENE_TITLES[self.scene_idx.min(SCENE_TITLES.len() - 1)]
        }
    }
}

// ---------- Приложение ----------

/// Приложение раздела «Пазлы»
pub struct PuzzlesApp {
    ctx: CanvasRenderingContext2d,
    /// Оффскрин-канвас 300×300 с текущей картинкой (общий с JS)
    source: HtmlCanvasElement,
    state: State,
    last_frame_ms: f64,
    pub score_bump_requested: bool,
    pub menu_requested: bool,
    #[allow(dead_code)]
    pub goto_section: Option<usize>,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,
}

impl PuzzlesApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        // Оффскрин-канвас из index.html (скрыт через display:none)
        let source = web_sys::window()
            .ok_or_else(|| JsValue::from_str("Нет окна"))?
            .document()
            .ok_or_else(|| JsValue::from_str("Нет документа"))?
            .get_element_by_id("puzzle-source-canvas")
            .ok_or_else(|| JsValue::from_str("Канвас пазла не найден"))?
            .dyn_into::<HtmlCanvasElement>()?;

        let mut app = Self {
            ctx,
            source: source.clone(),
            state: State::new(),
            last_frame_ms: js_sys::Date::now(),
            score_bump_requested: false,
            menu_requested: false,
            goto_section: None,
            show_help: false,
        };
        // Рисуем первый сюжет на оффскрин-канвасе и стартуем раунд
        app.render_source_scene();
        app.state.start_round();
        crate::common::speak(
            "Собери картинку! Нажми на деталь внизу, потом на пустое место сверху.",
            Self::sound_on(),
        );
        Ok(app)
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    // ---------- Оффскрин-канвас: встроенные сюжеты и фото пользователя ----------

    /// Подхватить пользовательское фото из JS (__puzzleCustomReady), если есть.
    /// Возвращает true, если фото подхвачено в этом тике (финальное QA
    /// 22.12.2026: повторный выбор фото во время активного кастомного раунда
    /// тоже должен перезапускать раунд).
    fn poll_custom_photo(&mut self) -> bool {
        let Some(window) = web_sys::window() else { return false };
        let Ok(ready) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__puzzleCustomReady")) else { return false };
        if ready == JsValue::TRUE {
            // Сбрасываем флаг — фото уже на канвасе, используем его
            let _ = js_sys::Reflect::set(
                &window,
                &js_sys::JsString::from("__puzzleCustomReady"),
                &JsValue::FALSE,
            );
            self.state.custom_photo = true;
            return true;
        }
        false
    }

    /// Вызвать JS-мост window.__pickPuzzleImage() (кнопка «📷 Своё фото»)
    fn pick_custom_image(&self) {
        if let Some(window) = web_sys::window() {
            if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__pickPuzzleImage")) {
                if f.is_function() {
                    let f: js_sys::Function = f.into();
                    let _ = f.call0(&window);
                }
            }
        }
    }

    /// Отрисовать текущий сюжет (или оставить фото) на оффскрин-канвасе 300×300
    fn render_source_scene(&mut self) {
        // Фото пользователя не перерисовываем — оно уже на канвасе
        if self.state.custom_photo {
            return;
        }
        let Ok(Some(ctx_obj)) = self.source.get_context("2d") else { return };
        let Ok(c) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() else { return };
        c.set_fill_style_str("#ffffff");
        c.fill_rect(0.0, 0.0, 300.0, 300.0);
        match self.state.scene_idx.min(SCENE_TITLES.len() - 1) {
            0 => draw_scene_kittens(&c),
            1 => draw_scene_sheep(&c),
            2 => draw_scene_dino(&c),
            3 => draw_scene_train(&c),
            4 => draw_scene_underwater(&c),
            _ => draw_scene_space(&c),
        }
    }

    /// Сменить картинку на следующую (по кругу); фото пользователя отменяется
    fn next_scene(&mut self) {
        if self.state.custom_photo {
            // Возвращаемся к встроенным сюжетам
            self.state.custom_photo = false;
            self.state.scene_idx = 0;
        } else {
            self.state.scene_idx = (self.state.scene_idx + 1) % SCENE_TITLES.len();
        }
        self.render_source_scene();
    }

    // ---------- Геометрия ----------

    /// Прямоугольник клетки поля сборки (row, col) при текущей сложности
    fn slot_rect(&self, idx: usize) -> (f64, f64, f64, f64) {
        let n = if self.state.difficulty == 0 { 2 } else { 3 };
        let cell = FIELD_SIZE / n as f64;
        let row = idx / n;
        let col = idx % n;
        (FIELD_X + col as f64 * cell, FIELD_Y + row as f64 * cell, cell, cell)
    }

    /// Прямоугольник i-й детали в лотке (аккуратная сетка тактильных карточек)
    fn tray_rect(i: usize) -> (f64, f64, f64, f64) {
        // До 9 деталей: сетка до 5 в ряд; карточки 62×62 с шагом 70
        let per_row = if i < 5 { 5 } else { 4 };
        let row = if i < 5 { 0 } else { 1 };
        let col = if i < 5 { i } else { i - 5 };
        let size = 62.0;
        let gap_x = 70.0;
        let total_w = per_row as f64 * gap_x - (gap_x - size);
        let start_x = (CANVAS_W - total_w) / 2.0;
        (start_x + col as f64 * gap_x, TRAY_TOP + row as f64 * 78.0, size, size)
    }

    /// Кнопка «📷 Своё фото» (справа на строке сложности)
    fn photo_btn_rect() -> (f64, f64, f64, f64) {
        (298.0, 79.0, 106.0, 32.0)
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();
        // Фон — динамический цвет неба по погоде + мягкие холмы травы
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        crate::common::draw_grass_hills(&ctx);

        self.draw_header();
        self.draw_difficulty_switcher();
        self.draw_field();
        self.draw_tray();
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
                "Собери картинку по кусочкам! Нажми на деталь внизу — она подсветится. Потом нажми на пустое место сверху: если клетка верная, деталь встанет на своё место. Если ошибся — ничего страшного, попробуй ещё раз, а после двух попыток нужное место мягко посветит зелёным. Собери все детали — и картинка засияет!",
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

    /// Заголовок раздела — в единой верхней панели App Bar (y=16..60)
    fn draw_header(&mut self) {
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 21px Arial");
        let title = "Пазлы";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Переключатель сложности «2×2» / «3×3» + кнопка «📷 Своё фото»
    fn draw_difficulty_switcher(&mut self) {
        let ctx = self.ctx.clone();
        // Сегмент на 2 вкладки занимает левые 282px (справа место под фото)
        for i in 0..2 {
            let (_, gy, _, gh) = segmented_rect(i, 3);
            // Сжимаем ширину вкладок до (388-106-10)/2 ≈ 136
            let w = 136.0;
            let x = if i == 0 { 16.0 } else { 158.0 };
            let active = self.state.difficulty == i;
            draw_tactile_card(&ctx, x, gy, w, gh, 10.0, if active { "#1976d2" } else { "#ffffff" }, if active { "#1565c0" } else { "#cfd8dc" });
            ctx.set_fill_style_str(if active { "#ffffff" } else { "#546e7a" });
            ctx.set_font("bold 13px Arial");
            let label = if i == 0 { "2×2 (4 детали)" } else { "3×3 (9 деталей)" };
            let tw = text_width(&ctx, label);
            let _ = ctx.fill_text(label, x + (w - tw) / 2.0, gy + gh / 2.0 + 5.0);
        }
        // Кнопка «📷 Своё фото»
        let (bx, by, bw, bh) = Self::photo_btn_rect();
        draw_tactile_card(&ctx, bx, by, bw, bh, 10.0, "#e8f5e9", "#a5d6a7");
        ctx.set_fill_style_str("#2e7d32");
        ctx.set_font(&format!("bold 12px {}", EMOJI_FONT));
        let label = "📷 Своё фото";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 4.0);
    }

    /// Поле сборки: рамка + полупрозрачная «тень» картинки (alpha 0.22) +
    /// сетка слотов; собранные детали — alpha 1.0 через draw_image с裁кой
    fn draw_field(&mut self) {
        let ctx = self.ctx.clone();
        // Тактильная подложка поля
        draw_tactile_card(&ctx, FIELD_X - 8.0, FIELD_Y - 8.0, FIELD_SIZE + 16.0, FIELD_SIZE + 16.0, 16.0, "#ffffff", "#cfd8dc");

        // Полупрозрачная «тень» собранной картинки — подсказка, куда что
        ctx.save();
        ctx.set_global_alpha(0.22);
        let _ = ctx.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &self.source, 0.0, 0.0, 300.0, 300.0, FIELD_X, FIELD_Y, FIELD_SIZE, FIELD_SIZE,
        );
        ctx.restore();

        // Сетка слотов (исчезает при полной сборке)
        if !self.state.solved {
            for idx in 0..self.state.pieces {
                let (sx, sy, sw, sh) = self.slot_rect(idx);
                ctx.set_stroke_style_str("rgba(44, 62, 80, 0.35)");
                ctx.set_line_width(1.5);
                ctx.begin_path();
                ctx.rect(sx, sy, sw, sh);
                ctx.stroke();
                // Зелёная рамка подсказки после 2 ошибок подряд
                if self.state.hint_slot == Some(idx) {
                    ctx.set_stroke_style_str("#66bb6a");
                    ctx.set_line_width(4.0);
                    ctx.begin_path();
                    ctx.rect(sx + 2.0, sy + 2.0, sw - 4.0, sh - 4.0);
                    ctx.stroke();
                }
            }
        }

        // Собранные детали: alpha 1.0, вырезанный кусок картинки в слот
        for idx in 0..self.state.pieces {
            if let Some(_piece_id) = self.state.placed[idx] {
                let (sx, sy, sw, sh) = self.slot_rect(idx);
                let n = if self.state.difficulty == 0 { 2 } else { 3 };
                let src_cell = 300.0 / n as f64;
                let row = idx / n;
                let col = idx % n;
                ctx.save();
                // Клип по клетке слота + вырез соответствующего куска источника
                ctx.begin_path();
                ctx.rect(sx, sy, sw, sh);
                ctx.clip();
                let _ = ctx.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                    &self.source,
                    col as f64 * src_cell,
                    row as f64 * src_cell,
                    src_cell,
                    src_cell,
                    sx,
                    sy,
                    sw,
                    sh,
                );
                ctx.restore();
            }
        }

        // Рамка «сияния» при полной сборке: золотая обводка поля
        if self.state.solved {
            let now = js_sys::Date::now();
            let pulse = ((now / 300.0).sin() * 0.5 + 0.5) * 0.4 + 0.6;
            ctx.save();
            ctx.set_global_alpha(pulse);
            ctx.set_stroke_style_str("#fdd835");
            ctx.set_line_width(5.0);
            ctx.begin_path();
            round_rect(&ctx, FIELD_X - 6.0, FIELD_Y - 6.0, FIELD_SIZE + 12.0, FIELD_SIZE + 12.0, 14.0);
            ctx.stroke();
            ctx.restore();
        }

        // Название картинки под полем (что собираем)
        ctx.set_fill_style_str("#546e7a");
        ctx.set_font("bold 13px Arial");
        let title = self.state.scene_title();
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, FIELD_Y + FIELD_SIZE + 22.0);
    }

    /// Лоток несобранных деталей: тактильные карточки с вырезанными кусками
    fn draw_tray(&mut self) {
        let ctx = self.ctx.clone();
        // Подложка лотка (y=495..665)
        draw_tactile_card(&ctx, 16.0, TRAY_TOP - 8.0, 388.0, 178.0, 16.0, "#ffffff", "#cfd8dc");
        ctx.set_fill_style_str("#78909c");
        ctx.set_font("bold 12px Arial");
        let hint = "Детали:";
        let _ = ctx.fill_text(hint, 30.0, TRAY_TOP + 4.0);

        for (slot, &piece_id) in self.state.tray.iter().enumerate() {
            // Пропускаем уже собранные детали (их нет в лотке)
            if self.state.placed[piece_id].is_some() {
                continue;
            }
            let (tx, ty, tw2, th) = Self::tray_rect(slot);
            let selected = self.state.selected == Some(piece_id);
            // Выбранная деталь приподнимается и подсвечивается зелёной рамкой
            let lift = if selected { 4.0 } else { 0.0 };
            draw_tactile_card(
                &ctx,
                tx,
                ty - lift,
                tw2,
                th,
                10.0,
                "#fffdf7",
                if selected { "#66bb6a" } else { "#cfd8dc" },
            );
            // Вырезанный кусок картинки в карточке детали
            let n = if self.state.difficulty == 0 { 2 } else { 3 };
            let src_cell = 300.0 / n as f64;
            let row = piece_id / n;
            let col = piece_id % n;
            ctx.save();
            ctx.begin_path();
            round_rect(&ctx, tx + 3.0, ty - lift + 3.0, tw2 - 6.0, th - 6.0, 8.0);
            ctx.clip();
            let _ = ctx.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                &self.source,
                col as f64 * src_cell,
                row as f64 * src_cell,
                src_cell,
                src_cell,
                tx + 3.0,
                ty - lift + 3.0,
                tw2 - 6.0,
                th - 6.0,
            );
            ctx.restore();
        }
    }

    /// Сообщение на траве (y=700) — над жетонной доской (y=786)
    fn draw_message(&mut self) {
        if let Some(msg) = &self.state.message {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str(if msg.contains("Отлично") || msg.contains("собрана") {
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

        // Кнопка «?» — открыть подсказку с озвучкой правил
        let (hbx, hby, hbw, hbh) = help_button_rect();
        if point_in_rect(x, y, hbx, hby, hbw, hbh) {
            self.show_help = true;
            crate::common::speak(
                "Собери картинку по кусочкам! Нажми на деталь внизу — она подсветится. Потом нажми на пустое место сверху: если клетка верная, деталь встанет на своё место.",
                Self::sound_on(),
            );
            return;
        }

        // Кнопка «Меню»
        if point_in_rect(x, y, 16.0, 16.0, 48.0, 44.0) {
            self.menu_requested = true;
            return;
        }

        // Переключатель сложности: 2×2 / 3×3 — перезапуск раунда
        for i in 0..2 {
            let (_, gy, _, gh) = segmented_rect(i, 3);
            let bx = if i == 0 { 16.0 } else { 158.0 };
            if point_in_rect(x, y, bx, gy, 136.0, gh) {
                if self.state.difficulty != i {
                    self.state.difficulty = i;
                    self.state.start_round();
                    let label = if i == 0 { "Пазл два на два" } else { "Пазл три на три" };
                    crate::common::speak(label, Self::sound_on());
                }
                return;
            }
        }

        // Кнопка «📷 Своё фото» — вызов JS-моста выбора файла
        let (pbx, pby, pbw, pbh) = Self::photo_btn_rect();
        if point_in_rect(x, y, pbx, pby, pbw, pbh) {
            crate::common::speak("Выбери картинку на телефоне", Self::sound_on());
            self.pick_custom_image();
            return;
        }

        // Раунд завершён — нажатия заблокированы (переход через 1.5с в тике)
        if self.state.solved {
            return;
        }

        // Лоток: выбор детали (подсветка + приподнимается)
        for slot in 0..self.state.tray.len() {
            let (tx, ty, tw2, th) = Self::tray_rect(slot);
            if point_in_rect(x, y, tx, ty - 4.0, tw2, th + 8.0) {
                let piece_id = self.state.tray[slot];
                // Уже собранная деталь в лоток не возвращается
                if self.state.placed[piece_id].is_some() {
                    continue;
                }
                self.state.selected = Some(piece_id);
                self.state.wrong_streak = 0;
                self.state.hint_slot = None;
                return;
            }
        }

        // Поле: нажатие на пустой слот — попытка поставить выбранную деталь
        if let Some(piece_id) = self.state.selected {
            for idx in 0..self.state.pieces {
                let (sx, sy, sw, sh) = self.slot_rect(idx);
                if !point_in_rect(x, y, sx, sy, sw, sh) {
                    continue;
                }
                // Слот занят — мягко игнорируем (без ошибки)
                if self.state.placed[idx].is_some() {
                    return;
                }
                // Верный слот? Деталь idx подходит к piece_id == idx
                if idx == piece_id {
                    self.state.placed[idx] = Some(piece_id);
                    self.state.selected = None;
                    self.state.wrong_streak = 0;
                    self.state.hint_slot = None;
                    crate::common::speak("Верно!", Self::sound_on());
                    // Все детали собраны?
                    if self.state.placed.iter().all(|p| p.is_some()) {
                        self.state.solved = true;
                        self.state.solved_at = Some(js_sys::Date::now());
                        self.state.score += 1;
                        self.score_bump_requested = true;
                        self.set_message("Ура! Картинка собрана! Отлично! ⭐");
                        crate::common::speak("Ура! Картинка собрана! Отлично!", Self::sound_on());
                    }
                } else {
                    // Ошибка: деталь остаётся выбранной, без красных крестиков;
                    // после 2 ошибок подряд — зелёная рамка на нужном слоте
                    self.state.wrong_streak += 1;
                    if self.state.wrong_streak >= 2 {
                        self.state.hint_slot = Some(piece_id);
                        crate::common::speak("Попробуй клетку, которая светится зелёным", Self::sound_on());
                    } else {
                        crate::common::speak("Попробуй ещё раз!", Self::sound_on());
                    }
                }
                return;
            }
        }
    }

    fn set_message(&mut self, msg: &str) {
        self.state.message = Some(msg.to_string());
        let keep = msg.contains("Отлично") || msg.contains("собрана");
        self.state.msg_until = if keep { None } else { Some(js_sys::Date::now() + 1800.0) };
    }

    pub fn on_mouse_move(&mut self, _x: f64, _y: f64) {}
    pub fn on_mouse_up(&mut self) {}

    /// Кадр: анимации + отрисовка
    pub fn tick_with(&mut self, shared: &mut crate::SharedRef) {
        let now_ms = js_sys::Date::now();
        let _dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);
        self.last_frame_ms = now_ms;

        // Пользовательское фото из JS? (кнопка «📷 Своё фото»). Раунд
        // перезапускается при КАЖДОМ подхвате — включая повторный выбор
        // фото во время активного кастомного раунда (иначе собранные
        // детали оставались бы на новом изображении, финальное QA 22.12.2026)
        if self.poll_custom_photo() {
            // Фото подхвачено: новый раунд на картинке пользователя
            self.state.start_round();
            self.set_message("Пазл из твоей картинки!");
            crate::common::speak("Пазл из твоей картинки! Нажми на деталь внизу.", Self::sound_on());
        }

        // Автоскрытие сообщения
        if let Some(until) = self.state.msg_until {
            if now_ms >= until {
                self.state.message = None;
                self.state.msg_until = None;
            }
        }

        // После сборки через 1.5с — переход к следующей картинке
        if self.state.solved {
            if let Some(at) = self.state.solved_at {
                if now_ms - at >= 1500.0 {
                    self.next_scene();
                    self.state.start_round();
                    let title = self.state.scene_title();
                    crate::common::speak(&format!("Собираем: {}!", title), Self::sound_on());
                }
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
            "scene={}|custom={}|diff={}|placed={}/{}|sel={:?}|score={}|msg={}",
            self.state.scene_idx,
            self.state.custom_photo,
            self.state.difficulty,
            self.state.placed.iter().filter(|p| p.is_some()).count(),
            self.state.pieces,
            self.state.selected,
            self.state.score,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

// ---------- Встроенные сюжеты (300×300, яркие и добрые) ----------

/// 1. «Три котёнка»: солнечная полянка с бабочками и тремя котятами
fn draw_scene_kittens(c: &CanvasRenderingContext2d) {
    // Небо и полянка
    c.set_fill_style_str("#b3e5fc");
    c.fill_rect(0.0, 0.0, 300.0, 190.0);
    c.set_fill_style_str("#a5d6a7");
    c.fill_rect(0.0, 190.0, 300.0, 110.0);
    // Солнышко
    c.set_fill_style_str("#fdd835");
    c.begin_path();
    let _ = c.arc(250.0, 45.0, 26.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Бабочки (два кружка-крыла + тельце)
    for (bx, by) in [(60.0, 70.0), (150.0, 50.0)] {
        c.set_fill_style_str("#ec407a");
        c.begin_path();
        let _ = c.arc(bx - 7.0, by, 8.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
        c.begin_path();
        let _ = c.arc(bx + 7.0, by, 8.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
        c.set_fill_style_str("#5d4037");
        c.begin_path();
        let _ = c.arc(bx, by, 3.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Цветочки на полянке
    for (fx, fy) in [(40.0, 250.0), (120.0, 270.0), (230.0, 255.0)] {
        c.set_fill_style_str("#ffffff");
        for a in 0..5 {
            let ang = a as f64 * std::f64::consts::PI * 2.0 / 5.0;
            c.begin_path();
            let _ = c.arc(fx + ang.cos() * 7.0, fy + ang.sin() * 7.0, 5.0, 0.0, std::f64::consts::PI * 2.0);
            c.fill();
        }
        c.set_fill_style_str("#fdd835");
        c.begin_path();
        let _ = c.arc(fx, fy, 4.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Три котёнка: туловище + голова + ушки (рыжий, серый, с бантиком)
    let cats: [(&str, f64); 3] = [("#fb8c00", 75.0), ("#9e9e9e", 150.0), ("#ffcc80", 225.0)];
    for (fur, cx) in cats.iter() {
        // Туловище
        c.set_fill_style_str(fur);
        c.begin_path();
        let _ = c.ellipse(*cx, 210.0, 26.0, 34.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
        // Голова
        c.begin_path();
        let _ = c.arc(*cx, 155.0, 30.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
        // Ушки (треугольники)
        c.begin_path();
        c.move_to(cx - 26.0, 138.0);
        c.line_to(cx - 32.0, 112.0);
        c.line_to(cx - 10.0, 130.0);
        c.close_path();
        c.fill();
        c.begin_path();
        c.move_to(cx + 26.0, 138.0);
        c.line_to(cx + 32.0, 112.0);
        c.line_to(cx + 10.0, 130.0);
        c.close_path();
        c.fill();
        // Глазки и носик
        c.set_fill_style_str("#37474f");
        c.begin_path();
        let _ = c.arc(cx - 10.0, 152.0, 3.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
        c.begin_path();
        let _ = c.arc(cx + 10.0, 152.0, 3.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
        c.set_fill_style_str("#ec407a");
        c.begin_path();
        let _ = c.arc(*cx, 162.0, 3.5, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Бантик на сером котёнке (центральном)
    c.set_fill_style_str("#e91e63");
    c.begin_path();
    c.move_to(150.0, 182.0);
    c.line_to(134.0, 174.0);
    c.line_to(140.0, 190.0);
    c.close_path();
    c.fill();
    c.begin_path();
    c.move_to(150.0, 182.0);
    c.line_to(166.0, 174.0);
    c.line_to(160.0, 190.0);
    c.close_path();
    c.fill();
}

/// 2. «Овечка»: пушистая овечка среди цветов и облачков
fn draw_scene_sheep(c: &CanvasRenderingContext2d) {
    // Небо, облачка, луг
    c.set_fill_style_str("#b3e5fc");
    c.fill_rect(0.0, 0.0, 300.0, 200.0);
    c.set_fill_style_str("#a5d6a7");
    c.fill_rect(0.0, 200.0, 300.0, 100.0);
    // Облачка
    c.set_fill_style_str("#ffffff");
    for (ox, oy) in [(60.0, 50.0), (220.0, 70.0)] {
        for dx in [-14.0f64, 0.0, 14.0] {
            c.begin_path();
            let _ = c.arc(ox + dx, oy, 13.0, 0.0, std::f64::consts::PI * 2.0);
            c.fill();
        }
    }
    // Шубка — кудрявое облако из кругов
    c.set_fill_style_str("#fafafa");
    let wool: [(f64, f64, f64); 7] = [
        (150.0, 150.0, 42.0),
        (115.0, 160.0, 30.0),
        (185.0, 160.0, 30.0),
        (125.0, 190.0, 28.0),
        (175.0, 190.0, 28.0),
        (150.0, 120.0, 30.0),
        (150.0, 195.0, 30.0),
    ];
    for (wx, wy, wr) in wool.iter() {
        c.begin_path();
        let _ = c.arc(*wx, *wy, *wr, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Мордочка и ножки
    c.set_fill_style_str("#8d6e63");
    c.begin_path();
    let _ = c.ellipse(150.0, 175.0, 24.0, 20.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Ушки
    c.begin_path();
    let _ = c.ellipse(122.0, 165.0, 10.0, 6.0, -0.4, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    c.begin_path();
    let _ = c.ellipse(178.0, 165.0, 10.0, 6.0, 0.4, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Глазки
    c.set_fill_style_str("#37474f");
    c.begin_path();
    let _ = c.arc(142.0, 172.0, 2.5, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    c.begin_path();
    let _ = c.arc(158.0, 172.0, 2.5, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Ножки
    c.set_fill_style_str("#6d4c41");
    for lx in [125.0f64, 145.0, 165.0] {
        c.begin_path();
        round_rect(c, lx - 5.0, 215.0, 10.0, 30.0, 4.0);
        c.fill();
    }
    // Цветочки вокруг
    for (fx, fy) in [(50.0, 260.0), (250.0, 255.0), (90.0, 280.0), (210.0, 275.0)] {
        c.set_fill_style_str("#f48fb1");
        for a in 0..5 {
            let ang = a as f64 * std::f64::consts::PI * 2.0 / 5.0;
            c.begin_path();
            let _ = c.arc(fx + ang.cos() * 6.0, fy + ang.sin() * 6.0, 4.5, 0.0, std::f64::consts::PI * 2.0);
            c.fill();
        }
        c.set_fill_style_str("#fff176");
        c.begin_path();
        let _ = c.arc(fx, fy, 3.5, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
}

/// 3. «Динозаврик»: добрый зелёный динозаврик, вулкан, пальмы, солнышко
fn draw_scene_dino(c: &CanvasRenderingContext2d) {
    // Небо и земля
    c.set_fill_style_str("#ffe0b2");
    c.fill_rect(0.0, 0.0, 300.0, 210.0);
    c.set_fill_style_str("#aed581");
    c.fill_rect(0.0, 210.0, 300.0, 90.0);
    // Солнышко
    c.set_fill_style_str("#ffb300");
    c.begin_path();
    let _ = c.arc(50.0, 45.0, 24.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Вулкан (треугольник + лавa)
    c.set_fill_style_str("#8d6e63");
    c.begin_path();
    c.move_to(215.0, 210.0);
    c.line_to(255.0, 90.0);
    c.line_to(295.0, 210.0);
    c.close_path();
    c.fill();
    c.set_fill_style_str("#ff7043");
    c.begin_path();
    c.move_to(243.0, 90.0);
    c.line_to(255.0, 60.0);
    c.line_to(267.0, 90.0);
    c.close_path();
    c.fill();
    // Пальмы (ствол + листья)
    for px in [35.0f64, 105.0] {
        c.set_fill_style_str("#795548");
        c.begin_path();
        round_rect(c, px - 5.0, 150.0, 10.0, 60.0, 4.0);
        c.fill();
        c.set_fill_style_str("#66bb6a");
        for a in 0..5 {
            let ang = std::f64::consts::PI + a as f64 * std::f64::consts::PI / 4.0;
            c.begin_path();
            let _ = c.ellipse(px + ang.cos() * 18.0, 150.0 + ang.sin() * 12.0, 16.0, 7.0, ang, 0.0, std::f64::consts::PI * 2.0);
            c.fill();
        }
    }
    // Тело динозаврика (зелёный овал)
    c.set_fill_style_str("#66bb6a");
    c.begin_path();
    let _ = c.ellipse(150.0, 230.0, 60.0, 40.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Шея и голова
    c.begin_path();
    round_rect(c, 190.0, 150.0, 26.0, 70.0, 10.0);
    c.fill();
    c.begin_path();
    let _ = c.arc(203.0, 140.0, 26.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Хвост
    c.begin_path();
    c.move_to(95.0, 230.0);
    c.line_to(55.0, 200.0);
    c.line_to(100.0, 250.0);
    c.close_path();
    c.fill();
    // Пластины на спине
    c.set_fill_style_str("#43a047");
    for (px, py) in [(120.0, 195.0), (145.0, 188.0), (170.0, 195.0)] {
        c.begin_path();
        c.move_to(px - 10.0, py);
        c.line_to(px, py - 16.0);
        c.line_to(px + 10.0, py);
        c.close_path();
        c.fill();
    }
    // Глаз и улыбка
    c.set_fill_style_str("#ffffff");
    c.begin_path();
    let _ = c.arc(210.0, 135.0, 6.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    c.set_fill_style_str("#37474f");
    c.begin_path();
    let _ = c.arc(212.0, 135.0, 3.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Ножки
    c.set_fill_style_str("#66bb6a");
    for lx in [120.0f64, 170.0] {
        c.begin_path();
        round_rect(c, lx - 8.0, 255.0, 16.0, 30.0, 6.0);
        c.fill();
    }
}

/// 4. «Паровозик»: яркий паровозик с вагончиками, горы и радуга
fn draw_scene_train(c: &CanvasRenderingContext2d) {
    // Небо и земля
    c.set_fill_style_str("#b3e5fc");
    c.fill_rect(0.0, 0.0, 300.0, 200.0);
    c.set_fill_style_str("#a5d6a7");
    c.fill_rect(0.0, 200.0, 300.0, 100.0);
    // Радуга (полудуги)
    let rainbow: [(&str, f64); 5] = [
        ("#e53935", 130.0),
        ("#fb8c00", 122.0),
        ("#fdd835", 114.0),
        ("#43a047", 106.0),
        ("#1e88e5", 98.0),
    ];
    for (color, r) in rainbow.iter() {
        c.set_stroke_style_str(color);
        c.set_line_width(8.0);
        c.begin_path();
        let _ = c.arc(150.0, 200.0, *r, std::f64::consts::PI, std::f64::consts::PI * 2.0);
        c.stroke();
    }
    // Горы на горизонте
    c.set_fill_style_str("#90a4ae");
    c.begin_path();
    c.move_to(0.0, 200.0);
    c.line_to(50.0, 130.0);
    c.line_to(100.0, 200.0);
    c.close_path();
    c.fill();
    c.begin_path();
    c.move_to(220.0, 200.0);
    c.line_to(270.0, 140.0);
    c.line_to(300.0, 200.0);
    c.close_path();
    c.fill();
    // Рельсы
    c.set_fill_style_str("#6d4c41");
    c.fill_rect(10.0, 250.0, 280.0, 8.0);
    // Паровоз: котёл + кабина + труба + дым
    c.set_fill_style_str("#e53935");
    c.begin_path();
    round_rect(c, 40.0, 190.0, 110.0, 50.0, 12.0);
    c.fill();
    c.begin_path();
    round_rect(c, 150.0, 160.0, 50.0, 80.0, 8.0);
    c.fill();
    c.set_fill_style_str("#37474f");
    c.begin_path();
    round_rect(c, 55.0, 150.0, 20.0, 40.0, 6.0);
    c.fill();
    // Дым (круги)
    c.set_fill_style_str("#eceff1");
    for (dx, dy, r) in [(65.0, 130.0, 12.0), (80.0, 112.0, 9.0), (92.0, 98.0, 7.0)] {
        c.begin_path();
        let _ = c.arc(dx, dy, r, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Колёса паровоза
    c.set_fill_style_str("#4e342e");
    for wx in [70.0f64, 120.0, 175.0] {
        c.begin_path();
        let _ = c.arc(wx, 245.0, 14.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Вагончики (два, с окошками)
    for vx in [210.0f64, 265.0] {
        c.set_fill_style_str("#1e88e5");
        c.begin_path();
        round_rect(c, vx - 22.0, 195.0, 44.0, 45.0, 6.0);
        c.fill();
        c.set_fill_style_str("#bbdefb");
        c.begin_path();
        round_rect(c, vx - 12.0, 203.0, 24.0, 18.0, 4.0);
        c.fill();
        c.set_fill_style_str("#4e342e");
        c.begin_path();
        let _ = c.arc(vx - 10.0, 245.0, 8.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
        c.begin_path();
        let _ = c.arc(vx + 10.0, 245.0, 8.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
}

/// 5. «Подводный мир»: дельфин, рыбки, осьминог и кораллы
fn draw_scene_underwater(c: &CanvasRenderingContext2d) {
    // Вода (градиент не нужен — два слоя синего)
    c.set_fill_style_str("#4fc3f7");
    c.fill_rect(0.0, 0.0, 300.0, 300.0);
    c.set_fill_style_str("#29b6f6");
    c.fill_rect(0.0, 150.0, 300.0, 150.0);
    // Песок на дне
    c.set_fill_style_str("#ffe082");
    c.fill_rect(0.0, 260.0, 300.0, 40.0);
    // Пузырьки
    c.set_fill_style_str("rgba(255,255,255,0.7)");
    for (bx, by, r) in [(40.0, 60.0, 6.0), (55.0, 40.0, 4.0), (260.0, 90.0, 5.0)] {
        c.begin_path();
        let _ = c.arc(bx, by, r, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Дельфин (серый овал + плавники + хвост)
    c.set_fill_style_str("#78909c");
    c.begin_path();
    let _ = c.ellipse(150.0, 120.0, 55.0, 26.0, -0.15, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Плавник dorsal
    c.begin_path();
    c.move_to(140.0, 98.0);
    c.line_to(155.0, 75.0);
    c.line_to(165.0, 100.0);
    c.close_path();
    c.fill();
    // Хвост
    c.begin_path();
    c.move_to(98.0, 125.0);
    c.line_to(75.0, 105.0);
    c.line_to(80.0, 140.0);
    c.close_path();
    c.fill();
    // Глаз дельфина
    c.set_fill_style_str("#263238");
    c.begin_path();
    let _ = c.arc(185.0, 115.0, 3.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Рыбки (три, разного цвета: овал + хвост + глаз)
    let fish: [(&str, f64, f64); 3] = [("#ff7043", 60.0, 190.0), ("#fdd835", 230.0, 170.0), ("#ab47bc", 120.0, 220.0)];
    for (color, fx, fy) in fish.iter() {
        c.set_fill_style_str(color);
        c.begin_path();
        let _ = c.ellipse(*fx, *fy, 20.0, 12.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
        // Хвостик
        c.begin_path();
        c.move_to(*fx - 18.0, *fy);
        c.line_to(*fx - 30.0, *fy - 9.0);
        c.line_to(*fx - 30.0, *fy + 9.0);
        c.close_path();
        c.fill();
        // Глазок
        c.set_fill_style_str("#263238");
        c.begin_path();
        let _ = c.arc(*fx + 10.0, *fy - 3.0, 2.5, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Осьминог (голова + щупальца)
    c.set_fill_style_str("#ef5350");
    c.begin_path();
    let _ = c.arc(245.0, 235.0, 22.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    for i in 0..4 {
        let tx = 228.0 + i as f64 * 11.0;
        c.begin_path();
        round_rect(c, tx - 4.0, 250.0, 8.0, 22.0, 4.0);
        c.fill();
    }
    // Глазки осьминога
    c.set_fill_style_str("#ffffff");
    c.begin_path();
    let _ = c.arc(238.0, 230.0, 5.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    c.begin_path();
    let _ = c.arc(252.0, 230.0, 5.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    c.set_fill_style_str("#263238");
    c.begin_path();
    let _ = c.arc(239.0, 230.0, 2.5, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    c.begin_path();
    let _ = c.arc(253.0, 230.0, 2.5, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Кораллы (рогатые ветки на дне)
    c.set_fill_style_str("#ff8a65");
    for cx in [40.0f64, 170.0] {
        for a in [-0.5f64, 0.0, 0.5] {
            c.begin_path();
            let _ = c.ellipse(cx + a * 12.0, 268.0, 6.0, 16.0, a, 0.0, std::f64::consts::PI * 2.0);
            c.fill();
        }
    }
}

/// 6. «Космос»: ракета, планеты, звёзды и луна
fn draw_scene_space(c: &CanvasRenderingContext2d) {
    // Космос (тёмно-синий)
    c.set_fill_style_str("#1a237e");
    c.fill_rect(0.0, 0.0, 300.0, 300.0);
    // Звёзды (жёлтые точки и крестики)
    c.set_fill_style_str("#fff59d");
    for i in 0..18 {
        let sx = 20.0 + (i as f64 * 47.0) % 260.0;
        let sy = 20.0 + (i as f64 * 83.0) % 260.0;
        c.begin_path();
        let _ = c.arc(sx, sy, 2.0 + (i as f64 * 7.0) % 2.0, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Луна (серый круг с кратерами)
    c.set_fill_style_str("#e0e0e0");
    c.begin_path();
    let _ = c.arc(250.0, 55.0, 26.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    c.set_fill_style_str("#bdbdbd");
    for (mx, my, mr) in [(242.0, 48.0, 5.0), (258.0, 62.0, 4.0), (248.0, 66.0, 3.0)] {
        c.begin_path();
        let _ = c.arc(mx, my, mr, 0.0, std::f64::consts::PI * 2.0);
        c.fill();
    }
    // Планета Сатурн (круг + кольцо)
    c.set_fill_style_str("#ffb74d");
    c.begin_path();
    let _ = c.arc(60.0, 90.0, 20.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    c.set_stroke_style_str("#ffcc80");
    c.set_line_width(4.0);
    c.begin_path();
    let _ = c.ellipse(60.0, 90.0, 32.0, 9.0, -0.3, 0.0, std::f64::consts::PI * 2.0);
    c.stroke();
    // Ракета (корпус + нос + иллюминатор + пламя)
    c.set_fill_style_str("#eceff1");
    c.begin_path();
    round_rect(c, 135.0, 120.0, 40.0, 90.0, 16.0);
    c.fill();
    // Нос ракеты (красный конус)
    c.set_fill_style_str("#e53935");
    c.begin_path();
    c.move_to(135.0, 135.0);
    c.line_to(155.0, 95.0);
    c.line_to(175.0, 135.0);
    c.close_path();
    c.fill();
    // Иллюминатор
    c.set_fill_style_str("#4fc3f7");
    c.begin_path();
    let _ = c.arc(155.0, 155.0, 10.0, 0.0, std::f64::consts::PI * 2.0);
    c.fill();
    // Плавники
    c.set_fill_style_str("#e53935");
    c.begin_path();
    c.move_to(135.0, 185.0);
    c.line_to(118.0, 215.0);
    c.line_to(135.0, 210.0);
    c.close_path();
    c.fill();
    c.begin_path();
    c.move_to(175.0, 185.0);
    c.line_to(192.0, 215.0);
    c.line_to(175.0, 210.0);
    c.close_path();
    c.fill();
    // Пламя (оранжево-жёлтые языки)
    c.set_fill_style_str("#fb8c00");
    c.begin_path();
    c.move_to(140.0, 210.0);
    c.line_to(155.0, 250.0);
    c.line_to(170.0, 210.0);
    c.close_path();
    c.fill();
    c.set_fill_style_str("#fdd835");
    c.begin_path();
    c.move_to(147.0, 210.0);
    c.line_to(155.0, 235.0);
    c.line_to(163.0, 210.0);
    c.close_path();
    c.fill();
}