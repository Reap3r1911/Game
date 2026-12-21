//! Раздел «Органы человека»: добрый схематичный силуэт и изучение органов.
//! Спокойная подача для детей с РАС: без натуралистичной анатомии,
//! после 2 ошибок подряд — мягкая подсветка правильной зоны/карточки.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Орган на силуэте
struct Organ {
    name: &'static str,
    /// Векторная иконка (рисуются средствами canvas, одинаково на всех устройствах)
    icon: IconKind,
    /// Простое описание функции («Зачем нужен?»)
    func: &'static str,
    /// Центр органа на силуэте (координаты канваса 420x810)
    cx: f64,
    cy: f64,
    /// Радиус зоны нажатия/подсветки
    r: f64,
    /// Мягкий пастельный цвет органа
    color: &'static str,
}

/// Вид векторной иконки органа
#[derive(Clone, Copy, PartialEq)]
enum IconKind {
    Brain,
    Heart,
    Lungs,
    Stomach,
    Liver,
    Kidneys,
}

const ORGANS: [Organ; 6] = [
    Organ { name: "Мозг", icon: IconKind::Brain, func: "Помогает думать и управлять телом", cx: 210.0, cy: 235.0, r: 34.0, color: "#f8bbd0" },
    Organ { name: "Сердце", icon: IconKind::Heart, func: "Качает кровь по всему телу", cx: 232.0, cy: 375.0, r: 30.0, color: "#ef9a9a" },
    Organ { name: "Лёгкие", icon: IconKind::Lungs, func: "Помогают дышать воздухом", cx: 185.0, cy: 368.0, r: 34.0, color: "#b3e5fc" },
    Organ { name: "Желудок", icon: IconKind::Stomach, func: "Переваривает еду и даёт силы", cx: 205.0, cy: 438.0, r: 30.0, color: "#ffcc80" },
    Organ { name: "Печень", icon: IconKind::Liver, func: "Очищает организм от лишнего", cx: 250.0, cy: 432.0, r: 28.0, color: "#ce93d8" },
    Organ { name: "Почки", icon: IconKind::Kidneys, func: "Фильтруют лишнюю воду из крови", cx: 210.0, cy: 495.0, r: 28.0, color: "#a5d6a7" },
];

/// Режим внутри раздела
#[derive(Clone, Copy, PartialEq, Debug)]
enum SubMode {
    Where,   // «Где находится?» — нажать орган на силуэте или выбрать карточку
    Why,     // «Зачем нужен?» — описание функции с иконкой
}

impl SubMode {
    fn label(&self) -> &'static str {
        match self {
            SubMode::Where => "Где находится?",
            SubMode::Why => "Зачем нужен?",
        }
    }
}

/// Состояние раздела
struct State {
    mode: SubMode,
    /// Индекс текущего органа-задания в ORGANS
    target_idx: usize,
    /// Режим Where: три карточки-названия (индексы органов), правильный — correct_idx
    card_idxs: [usize; 3],
    correct_idx: usize,
    message: Option<String>,
    msg_until: Option<f64>,
    wrong_streak: u32,
    hint_active: bool,
    score: u32,
}

/// Приложение раздела «Органы человека»
pub struct OrgansApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    rng: Rng,
    btn_press: [f64; 3],
    last_frame_ms: f64,
    pub score_bump_requested: bool,
    pub menu_requested: bool,
    pub goto_section: Option<usize>,
}

impl OrgansApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            state: State {
                mode: SubMode::Where,
                target_idx: 0,
                card_idxs: [0, 1, 2],
                correct_idx: 0,
                message: None,
                msg_until: None,
                wrong_streak: 0,
                hint_active: false,
                score: 0,
            },
            rng: Rng((js_sys::Date::now() as u32).max(1)),
            btn_press: [0.0; 3],
            last_frame_ms: js_sys::Date::now(),
            score_bump_requested: false,
            menu_requested: false,
            goto_section: None,
        };
        app.new_round();
        Ok(app)
    }

    /// Новый пример: случайный орган + три карточки (правильная + две другие)
    fn new_round(&mut self) {
        self.state.message = None;
        self.state.msg_until = None;
        self.state.hint_active = false;
        let target = self.rng.next_u32() as usize % ORGANS.len();
        self.state.target_idx = target;
        // Три карточки: правильный орган + два других уникальных
        let mut idxs = [target, 0usize, 0usize];
        idxs[1] = (target + 1 + (self.rng.next_u32() as usize) % (ORGANS.len() - 1)) % ORGANS.len();
        loop {
            let c = self.rng.next_u32() as usize % ORGANS.len();
            if c != target && c != idxs[1] {
                idxs[2] = c;
                break;
            }
        }
        // Перемешиваем позиции
        for i in (1..3).rev() {
            let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
            idxs.swap(i, j);
        }
        self.state.card_idxs = idxs;
        self.state.correct_idx = idxs.iter().position(|&c| c == target).unwrap_or(0);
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

    /// Нажатие на орган силуэта (режим «Где находится?»)
    fn tap_organ(&mut self, idx: usize) {
        if idx == self.state.target_idx {
            self.on_success();
        } else {
            self.on_wrong();
        }
    }

    /// Нажатие карточки-названия (режим «Где находится?»)
    fn tap_card(&mut self, card_i: usize) {
        if card_i == self.state.correct_idx {
            self.on_success();
        } else {
            self.on_wrong();
        }
    }

    fn on_success(&mut self) {
        self.state.score += 1;
        self.state.wrong_streak = 0;
        self.state.hint_active = false;
        self.score_bump_requested = true;
        self.set_message("Отлично! ⭐");
    }

    fn on_wrong(&mut self) {
        // Безошибочное обучение: после 2 ошибок — мягкая подсветка
        self.state.wrong_streak += 1;
        if self.state.wrong_streak >= 2 {
            self.state.hint_active = true;
            self.set_message("Подсветка покажет, где он находится!");
        } else {
            self.set_message("Попробуй ещё раз!");
        }
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#dbeefe");
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        ctx.set_fill_style_str("#a5d6a7");
        ctx.fill_rect(0.0, 620.0, CANVAS_W, CANVAS_H - 620.0);

        crate::menu::draw_clouds(shared);

        self.draw_header();
        self.draw_mode_switcher();

        match self.state.mode {
            SubMode::Where => self.draw_where_mode(),
            SubMode::Why => self.draw_why_mode(),
        }

        self.draw_stars_row();
        self.draw_message();

        self.draw_menu_button();
        crate::menu::draw_score_badge(shared);
    }

    fn draw_menu_button(&mut self) {
        let ctx = self.ctx.clone();
        let (bx, by, bw, bh) = menu_button_rect();
        ctx.begin_path();
        round_rect(&ctx, bx, by, bw, bh, 10.0);
        ctx.set_fill_style_str("#eceff1");
        ctx.fill();
        ctx.set_stroke_style_str("#90a4ae");
        ctx.set_line_width(2.0);
        ctx.stroke();
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 13px Arial");
        let label = "🏠 Меню";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
    }

    fn draw_header(&mut self) {
        let ctx = self.ctx.clone();
        // Заголовок чуть левее и компактнее — не наезжает на бейдж со звёздами справа
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 21px Arial");
        let title = "🫀 Органы человека";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0 - 14.0, 118.0);
    }

    /// Переключатель режимов «Где находится?» / «Зачем нужен?»
    fn draw_mode_switcher(&mut self) {
        let ctx = self.ctx.clone();
        let modes = [SubMode::Where, SubMode::Why];
        let bw = 160.0;
        let gap = 14.0;
        let total = bw * 2.0 + gap;
        let start_x = (CANVAS_W - total) / 2.0;
        for (i, m) in modes.iter().enumerate() {
            let bx = start_x + i as f64 * (bw + gap);
            let by = 135.0;
            let bh = 40.0;
            let active = self.state.mode == *m;
            ctx.begin_path();
            round_rect(&ctx, bx, by, bw, bh, 10.0);
            ctx.set_fill_style_str(if active { "#1565c0" } else { "#eceff1" });
            ctx.fill();
            ctx.set_stroke_style_str("#90a4ae");
            ctx.set_line_width(2.0);
            ctx.stroke();
            ctx.set_fill_style_str(if active { "#ffffff" } else { "#37474f" });
            ctx.set_font("bold 14px Arial");
            let tw = text_width(&ctx, m.label());
            let _ = ctx.fill_text(m.label(), bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
        }
    }

    /// Добрый схематичный силуэт человека (голова, туловище, руки, ноги).
    /// Силуэт опущен ниже и компактнее по высоте — голова не перекрывает
    /// переключатель режимов и текст вопроса.
    fn draw_silhouette(&mut self) {
        let ctx = self.ctx.clone();
        // Мягкий тёплый силуэт — «friendly», без деталей анатомии
        let body = "#ffe0b2";
        let outline = "#ffb74d";

        // Голова (центр ниже: 235 вместо 175)
        ctx.begin_path();
        let _ = ctx.arc(210.0, 235.0, 42.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.set_line_width(3.0);
        ctx.stroke();

        // Шея
        ctx.begin_path();
        round_rect(&ctx, 198.0, 274.0, 24.0, 16.0, 5.0);
        ctx.set_fill_style_str(body);
        ctx.fill();

        // Туловище (скруглённый прямоугольник, компактнее по высоте)
        ctx.begin_path();
        round_rect(&ctx, 152.0, 288.0, 116.0, 210.0, 36.0);
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.set_line_width(3.0);
        ctx.stroke();

        // Руки (скруглённые прямоугольники по бокам)
        ctx.begin_path();
        round_rect(&ctx, 122.0, 296.0, 28.0, 150.0, 14.0);
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.stroke();
        ctx.begin_path();
        round_rect(&ctx, 270.0, 296.0, 28.0, 150.0, 14.0);
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.stroke();

        // Ноги (короче)
        ctx.begin_path();
        round_rect(&ctx, 167.0, 492.0, 34.0, 105.0, 17.0);
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.stroke();
        ctx.begin_path();
        round_rect(&ctx, 219.0, 492.0, 34.0, 105.0, 17.0);
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.stroke();

        // Органы: пастельные овалы с векторными иконками внутри
        for (i, organ) in ORGANS.iter().enumerate() {
            let is_target = self.state.mode == SubMode::Where && i == self.state.target_idx;
            let is_hint = self.state.hint_active && is_target;
            if is_hint {
                // Мягкая пульсирующая подсветка нужной зоны
                ctx.save();
                let pulse = 0.85 + 0.15 * ((js_sys::Date::now() / 500.0) % std::f64::consts::PI).sin();
                ctx.set_global_alpha(0.35 * pulse);
                ctx.begin_path();
                let _ = ctx.arc(organ.cx, organ.cy, organ.r + 12.0 * pulse, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#66bb6a");
                ctx.fill();
                ctx.restore();
            }
            // Сам орган — мягкий овал
            ctx.begin_path();
            let _ = ctx.ellipse(organ.cx, organ.cy, organ.r, organ.r * 0.82, 0.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str(organ.color);
            ctx.fill();
            ctx.set_stroke_style_str("#8d6e63");
            ctx.set_line_width(2.0);
            ctx.stroke();
            // Векторная иконка органа внутри (без эмодзи — работает на всех устройствах)
            self.draw_organ_icon(organ.icon, organ.cx, organ.cy);
        }
    }

    /// Векторные иконки органов средствами canvas: одинаково красиво
    /// отображаются на iPhone, Android и ПК (эмодзи 🫁🟤🟥 не поддерживаются)
    fn draw_organ_icon(&self, kind: IconKind, cx: f64, cy: f64) {
        let ctx = self.ctx.clone();
        ctx.save();
        let _ = ctx.translate(cx, cy);
        match kind {
            IconKind::Brain => {
                // Мозг: розоватый «мозговой» овал с извилинами
                ctx.set_stroke_style_str("#ad1457");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                let _ = ctx.arc(-6.0, 0.0, 9.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                ctx.begin_path();
                let _ = ctx.arc(6.0, 0.0, 9.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                // Извилины
                ctx.set_line_width(1.5);
                ctx.begin_path();
                ctx.move_to(-10.0, -3.0);
                ctx.line_to(-6.0, 1.0);
                ctx.line_to(-2.0, -3.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(2.0, -3.0);
                ctx.line_to(6.0, 1.0);
                ctx.line_to(10.0, -3.0);
                ctx.stroke();
            }
            IconKind::Heart => {
                // Сердце: два полукруга + низ треугольником
                ctx.set_fill_style_str("#c62828");
                ctx.begin_path();
                let _ = ctx.arc(-5.0, -3.0, 6.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(5.0, -3.0, 6.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                ctx.move_to(-10.5, -1.0);
                ctx.line_to(0.0, 11.0);
                ctx.line_to(10.5, -1.0);
                ctx.close_path();
                ctx.fill();
            }
            IconKind::Lungs => {
                // Лёгкие: две розовые доли с трахеей
                ctx.set_fill_style_str("#f48fb1");
                ctx.begin_path();
                let _ = ctx.ellipse(-7.0, 2.0, 6.5, 10.0, -0.15, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.ellipse(7.0, 2.0, 6.5, 10.0, 0.15, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Трахея
                ctx.set_stroke_style_str("#ad1457");
                ctx.set_line_width(2.5);
                ctx.begin_path();
                ctx.move_to(0.0, -12.0);
                ctx.line_to(0.0, -4.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(0.0, -4.0);
                ctx.line_to(-5.0, 0.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(0.0, -4.0);
                ctx.line_to(5.0, 0.0);
                ctx.stroke();
            }
            IconKind::Stomach => {
                // Желудок: контур «мешочка» с переходом в пищевод
                ctx.set_stroke_style_str("#e65100");
                ctx.set_line_width(2.5);
                ctx.begin_path();
                ctx.move_to(-4.0, -12.0);
                ctx.bezier_curve_to(-12.0, -8.0, -12.0, 6.0, -4.0, 10.0);
                ctx.bezier_curve_to(4.0, 13.0, 11.0, 8.0, 10.0, 0.0);
                ctx.bezier_curve_to(9.0, -6.0, 4.0, -8.0, 2.0, -12.0);
                ctx.stroke();
            }
            IconKind::Liver => {
                // Печень: контур крупного «клина»
                ctx.set_fill_style_str("#8d6e63");
                ctx.begin_path();
                ctx.move_to(-12.0, -4.0);
                ctx.bezier_curve_to(-6.0, -10.0, 8.0, -10.0, 12.0, -2.0);
                ctx.bezier_curve_to(13.0, 4.0, 6.0, 9.0, -2.0, 8.0);
                ctx.bezier_curve_to(-9.0, 7.0, -13.0, 2.0, -12.0, -4.0);
                ctx.close_path();
                ctx.fill();
            }
            IconKind::Kidneys => {
                // Почки: два боба с мочеточниками
                ctx.set_fill_style_str("#558b2f");
                ctx.begin_path();
                let _ = ctx.ellipse(-7.0, 0.0, 5.0, 9.0, 0.2, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.ellipse(7.0, 0.0, 5.0, 9.0, -0.2, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Впадины (рисуются цветом органа — «бобовая» форма)
                ctx.set_fill_style_str("#a5d6a7");
                ctx.begin_path();
                let _ = ctx.arc(-3.5, 0.0, 2.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(10.5, 0.0, 2.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
        }
        ctx.restore();
    }

    /// Режим «Где находится?»: задание + силуэт + три карточки-названия
    fn draw_where_mode(&mut self) {
        let ctx = self.ctx.clone();
        let target = &ORGANS[self.state.target_idx];

        // Задание: название органа крупно
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 20px Arial");
        let q = format!("Где находится «{}»?", target.name);
        let qw = text_width(&ctx, &q);
        let _ = ctx.fill_text(&q, (CANVAS_W - qw) / 2.0, 205.0);

        self.draw_silhouette();

        // Три карточки-названия внизу
        let bw = 118.0;
        let bh = 52.0;
        let gap = 16.0;
        let total = bw * 3.0 + gap * 2.0;
        let start_x = (CANVAS_W - total) / 2.0;
        let by = 640.0;
        for i in 0..3 {
            let bx = start_x + i as f64 * (bw + gap);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.12;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            ctx.begin_path();
            round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 12.0);
            ctx.set_fill_style_str(if press > 0.3 { "#ffe0b2" } else { "#ffffff" });
            ctx.fill();
            let is_hint = self.state.hint_active && i == self.state.correct_idx;
            if is_hint {
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
            } else {
                ctx.set_stroke_style_str("#90a4ae");
                ctx.set_line_width(2.0);
            }
            ctx.stroke();
            let organ = &ORGANS[self.state.card_idxs[i]];
            ctx.set_fill_style_str("#37474f");
            ctx.set_font("bold 15px Arial");
            let label = organ.name;
            let tw = text_width(&ctx, label);
            let _ = ctx.fill_text(label, -tw / 2.0, 6.0);
            ctx.restore();
        }
    }

    /// Режим «Зачем нужен?»: орган крупно + описание функции
    fn draw_why_mode(&mut self) {
        let ctx = self.ctx.clone();
        let organ = &ORGANS[self.state.target_idx];

        // Крупная векторная иконка органа на мягком круге
        ctx.begin_path();
        let _ = ctx.arc(CANVAS_W / 2.0, 250.0, 62.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str(organ.color);
        ctx.fill();
        ctx.set_stroke_style_str("#8d6e63");
        ctx.set_line_width(3.0);
        ctx.stroke();
        // Иконка в 2.5 раза крупнее обычной
        ctx.save();
        let _ = ctx.translate(CANVAS_W / 2.0, 250.0);
        let _ = ctx.scale(2.5, 2.5);
        self.draw_organ_icon(organ.icon, 0.0, 0.0);
        ctx.restore();

        // Название
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 28px Arial");
        let nw = text_width(&ctx, organ.name);
        let _ = ctx.fill_text(organ.name, (CANVAS_W - nw) / 2.0, 320.0);

        // Плашка с описанием функции (простыми словами)
        let func = organ.func;
        ctx.set_font("bold 19px Arial");
        let fw = text_width(&ctx, func);
        let pad = 24.0;
        let px = (CANVAS_W - fw) / 2.0 - pad;
        let py = 360.0;
        ctx.begin_path();
        round_rect(&ctx, px, py, fw + pad * 2.0, 56.0, 14.0);
        ctx.set_fill_style_str("#e8f5e9");
        ctx.fill();
        ctx.set_stroke_style_str("#66bb6a");
        ctx.set_line_width(2.5);
        ctx.stroke();
        ctx.set_fill_style_str("#1b5e20");
        let _ = ctx.fill_text(func, (CANVAS_W - fw) / 2.0, py + 36.0);

        // Мини-силуэт с подсвеченным органом (для привязки «орган -> место»)
        ctx.save();
        let _ = ctx.translate(0.0, 60.0);
        let _ = ctx.scale(0.55, 0.55);
        self.draw_silhouette();
        ctx.restore();

        // Кнопка «Дальше →» — следующий орган
        let (bx, by, bw, bh) = next_button_rect();
        ctx.begin_path();
        round_rect(&ctx, bx, by, bw, bh, 14.0);
        ctx.set_fill_style_str("#43a047");
        ctx.fill();
        ctx.set_stroke_style_str("#2e7d32");
        ctx.set_line_width(2.5);
        ctx.stroke();
        ctx.set_fill_style_str("#ffffff");
        ctx.set_font("bold 19px Arial");
        let label = "Дальше →";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 7.0);
    }

    fn draw_stars_row(&mut self) {
        let ctx = self.ctx.clone();
        let shown = (self.state.score as usize).min(8);
        if shown == 0 {
            return;
        }
        let start_x = CANVAS_W / 2.0 - (shown as f64 * 28.0) / 2.0 + 14.0;
        for i in 0..shown {
            draw_star(&ctx, start_x + i as f64 * 28.0, 760.0, 9.0);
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
            ctx.set_font("bold 22px Arial");
            let mw = text_width(&ctx, msg);
            let _ = ctx.fill_text(msg, (CANVAS_W - mw) / 2.0, 730.0);
        }
    }

    // ---------- Логика ----------

    pub fn on_mouse_down(&mut self, x: f64, y: f64) {
        // Кнопка «Меню»
        let (mbx, mby, mbw, mbh) = menu_button_rect();
        if point_in_rect(x, y, mbx, mby, mbw, mbh) {
            self.menu_requested = true;
            return;
        }

        // Переключатель режимов
        let modes = [SubMode::Where, SubMode::Why];
        let bw = 160.0;
        let gap = 14.0;
        let total = bw * 2.0 + gap;
        let start_x = (CANVAS_W - total) / 2.0;
        for (i, m) in modes.iter().enumerate() {
            let bx = start_x + i as f64 * (bw + gap);
            if point_in_rect(x, y, bx, 135.0, bw, 40.0) {
                if self.state.mode != *m {
                    self.state.mode = *m;
                    self.state.wrong_streak = 0;
                    self.state.hint_active = false;
                    self.new_round();
                }
                return;
            }
        }

        match self.state.mode {
            SubMode::Where => {
                // Карточки-названия внизу
                let cbw = 118.0;
                let cbh = 52.0;
                let cgap = 16.0;
                let ctotal = cbw * 3.0 + cgap * 2.0;
                let cstart_x = (CANVAS_W - ctotal) / 2.0;
                for i in 0..3 {
                    let bx = cstart_x + i as f64 * (cbw + cgap);
                    if point_in_rect(x, y, bx, 640.0, cbw, cbh) {
                        self.btn_press[i] = 1.0;
                        self.tap_card(i);
                        return;
                    }
                }
                // Орган на силуэте: тап по зоне органа
                for (i, organ) in ORGANS.iter().enumerate() {
                    let dist = ((x - organ.cx).powi(2) + (y - organ.cy).powi(2)).sqrt();
                    if dist <= organ.r + 8.0 {
                        self.tap_organ(i);
                        return;
                    }
                }
            }
            SubMode::Why => {
                // Кнопка «Дальше →» — следующий орган
                let (bx, by, bw2, bh2) = next_button_rect();
                if point_in_rect(x, y, bx, by, bw2, bh2) {
                    self.new_round();
                    return;
                }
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

        if let Some(until) = self.state.msg_until {
            if now_ms >= until {
                self.state.message = None;
                self.state.msg_until = None;
            }
        }

        for press in self.btn_press.iter_mut() {
            if *press > 0.01 {
                *press *= (-8.0 * dt).exp();
            } else {
                *press = 0.0;
            }
        }

        if self.score_bump_requested {
            self.score_bump_requested = false;
            shared.score.bump();
        }

        self.draw_with(shared);
    }

    pub fn debug_info(&self) -> String {
        format!(
            "mode={:?}|target={}|score={}|msg={}",
            self.state.mode,
            self.state.target_idx,
            self.state.score,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    (8.0, 12.0, 76.0, 42.0)
}

/// Кнопка «Дальше →» в режиме «Зачем нужен?»
fn next_button_rect() -> (f64, f64, f64, f64) {
    (135.0, 700.0, 150.0, 52.0)
}