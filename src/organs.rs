//! Раздел «Органы человека»: добрый схематичный силуэт и изучение органов.
//! Режим 1 «Где находится?» — перетаскивание органа на слот силуэта (или тап).
//! Режим 2 «Зачем нужен?» — интерактивная энциклопедия: нажатие на орган
//! показывает название, крупную иконку и простое объяснение.
//! Спокойная подача для детей с РАС: после 2 ошибок подряд — мягкая подсветка.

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
    /// Центр органа/слота на силуэте (координаты канваса 420x810)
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
    Organ { name: "Мозг", icon: IconKind::Brain, func: "Помогает думать, учиться и управлять телом", cx: 210.0, cy: 244.0, r: 28.0, color: "#f8bbd0" },
    Organ { name: "Лёгкие", icon: IconKind::Lungs, func: "Помогают нам дышать свежим воздухом", cx: 210.0, cy: 332.0, r: 44.0, color: "#b3e5fc" },
    Organ { name: "Сердце", icon: IconKind::Heart, func: "Качает кровь по всему телу, как моторчик", cx: 226.0, cy: 368.0, r: 20.0, color: "#ef9a9a" },
    Organ { name: "Печень", icon: IconKind::Liver, func: "Очищает организм от всего лишнего", cx: 180.0, cy: 418.0, r: 23.0, color: "#ce93d8" },
    Organ { name: "Желудок", icon: IconKind::Stomach, func: "Переваривает еду, чтобы у нас были силы", cx: 236.0, cy: 420.0, r: 24.0, color: "#ffcc80" },
    Organ { name: "Почки", icon: IconKind::Kidneys, func: "Фильтруют воду и поддерживают баланс в теле", cx: 210.0, cy: 468.0, r: 24.0, color: "#a5d6a7" },
];

/// Режим внутри раздела
#[derive(Clone, Copy, PartialEq, Debug)]
enum SubMode {
    Where,   // «Где находится?» — перетащи орган на слот силуэта
    Why,     // «Зачем нужен?» — интерактивная энциклопедия по нажатию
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
    /// Индекс текущего органа-задания в ORGANS (режим Where)
    target_idx: usize,
    /// Режим Where: три карточки органов внизу (индексы), правильный — correct_idx
    card_idxs: [usize; 3],
    correct_idx: usize,
    /// Выбранный орган в режиме Why (энциклопедия); None — ничего не выбрано
    selected_organ: Option<usize>,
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
    /// Перетаскиваемая карточка (индекс в card_idxs), если палец/мышца на ней
    drag_card: Option<usize>,
    /// Позиция перетаскиваемого органа
    drag_x: f64,
    drag_y: f64,
    /// Карточка, выбранная тапом (для сценария «тап по карточке -> тап по человечку»)
    selected_card: Option<usize>,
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
                selected_organ: None,
                message: None,
                msg_until: None,
                wrong_streak: 0,
                hint_active: false,
                score: 0,
            },
            rng: Rng((js_sys::Date::now() as u32).max(1)),
            btn_press: [0.0; 3],
            last_frame_ms: js_sys::Date::now(),
            drag_card: None,
            drag_x: 0.0,
            drag_y: 0.0,
            selected_card: None,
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
        self.drag_card = None;
        self.selected_card = None;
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
            self.set_message("Подсветка покажет, куда положить!");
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
        // Заголовок без эмодзи 🫀 (не поддерживается шрифтами — пустой квадратик).
        // Чуть левее и компактнее — не наезжает на бейдж со звёздами справа.
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 21px Arial");
        let title = "♥ Органы человека";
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

    /// Добрый схематичный силуэт ребёнка: пропорциональный и живой —
    /// плавные округлые плечи, естественная ширина грудной клетки и талии
    /// (чуть шире в груди, чтобы все органы свободно помещались), руки с
    /// закруглёнными кистями, ноги со ступнями. Мягкий светло-персиковый
    /// цвет тела (#fde8d7) с контуром (#e8b98a). Голова строго ниже строки
    /// вопроса (y=195).
    fn draw_silhouette(&mut self) {
        let ctx = self.ctx.clone();
        // Мягкий персиково-бежевый силуэт (отличается от цветов органов)
        let body = "#fde8d7";
        let outline = "#e8b98a";

        // Голова (центр 244 — строго ниже вопроса y=195 и переключателя y=135..175)
        ctx.begin_path();
        let _ = ctx.arc(210.0, 244.0, 38.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.set_line_width(3.0);
        ctx.stroke();

        // Единый слитный контур: шея -> плечо -> рука -> кисть -> подмышка ->
        // бок туловища -> нога -> ступня -> центр -> вторая нога -> второй бок ->
        // вторая рука -> шея. Один непрерывный путь, fill + stroke.
        ctx.begin_path();
        // Старт: левый край шеи
        ctx.move_to(198.0, 278.0);
        // Левое плечо (плавная дуга вниз-наружу)
        ctx.bezier_curve_to(186.0, 282.0, 172.0, 288.0, 164.0, 298.0);
        // Внешняя линия левой руки (вниз)
        ctx.bezier_curve_to(156.0, 310.0, 152.0, 330.0, 150.0, 360.0);
        ctx.bezier_curve_to(148.0, 395.0, 147.0, 420.0, 148.0, 438.0);
        // Закруглённая кисть левой руки
        ctx.bezier_curve_to(148.0, 452.0, 156.0, 458.0, 164.0, 452.0);
        ctx.bezier_curve_to(170.0, 447.0, 172.0, 438.0, 171.0, 428.0);
        // Внутренняя линия левой руки (вверх к подмышке)
        ctx.bezier_curve_to(170.0, 400.0, 171.0, 370.0, 173.0, 345.0);
        // Плавный левый бок туловища (грудь чуть шире, талия уже)
        ctx.bezier_curve_to(175.0, 380.0, 172.0, 420.0, 176.0, 455.0);
        ctx.bezier_curve_to(178.0, 475.0, 180.0, 490.0, 182.0, 500.0);
        // Внешняя линия левой ноги (вниз)
        ctx.bezier_curve_to(183.0, 525.0, 183.0, 555.0, 182.0, 578.0);
        // Закруглённая ступня левой ноги
        ctx.bezier_curve_to(181.0, 590.0, 172.0, 594.0, 164.0, 592.0);
        ctx.bezier_curve_to(158.0, 590.0, 158.0, 582.0, 164.0, 578.0);
        // Внутренняя линия левой ноги (вверх к центру)
        ctx.bezier_curve_to(172.0, 574.0, 186.0, 570.0, 196.0, 566.0);
        ctx.bezier_curve_to(202.0, 563.0, 206.0, 558.0, 208.0, 552.0);
        // Центр: низ живота
        ctx.line_to(212.0, 552.0);
        // Внутренняя линия правой ноги (вниз)
        ctx.bezier_curve_to(214.0, 558.0, 218.0, 563.0, 224.0, 566.0);
        ctx.bezier_curve_to(234.0, 570.0, 248.0, 574.0, 256.0, 578.0);
        // Закруглённая ступня правой ноги
        ctx.bezier_curve_to(262.0, 582.0, 262.0, 590.0, 256.0, 592.0);
        ctx.bezier_curve_to(248.0, 594.0, 239.0, 590.0, 238.0, 578.0);
        // Внешняя линия правой ноги (вверх)
        ctx.bezier_curve_to(237.0, 555.0, 237.0, 525.0, 238.0, 500.0);
        // Правый бок туловища (симметрично левому)
        ctx.bezier_curve_to(240.0, 490.0, 242.0, 475.0, 244.0, 455.0);
        ctx.bezier_curve_to(248.0, 420.0, 245.0, 380.0, 247.0, 345.0);
        // Внутренняя линия правой руки (вниз к кисти)
        ctx.bezier_curve_to(249.0, 370.0, 250.0, 400.0, 249.0, 428.0);
        // Закруглённая кисть правой руки
        ctx.bezier_curve_to(248.0, 438.0, 250.0, 447.0, 256.0, 452.0);
        ctx.bezier_curve_to(264.0, 458.0, 272.0, 452.0, 272.0, 438.0);
        // Внешняя линия правой руки (вверх)
        ctx.bezier_curve_to(273.0, 420.0, 272.0, 395.0, 270.0, 360.0);
        ctx.bezier_curve_to(268.0, 330.0, 264.0, 310.0, 256.0, 298.0);
        // Правое плечо (плавная дуга к шее)
        ctx.bezier_curve_to(248.0, 288.0, 234.0, 282.0, 222.0, 278.0);
        // Линия шеи (замыкаем контур)
        ctx.close_path();
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.set_line_width(3.0);
        ctx.stroke();
    }

    /// Пунктирные слоты-контуры органов на силуэте (режим «Где находится?»).
    /// Целевой слот подсвечивается при перетаскивании рядом или после 2 ошибок.
    fn draw_slots(&mut self) {
        let ctx = self.ctx.clone();
        let pulse = 0.7 + 0.3 * ((js_sys::Date::now() / 450.0) % std::f64::consts::PI).sin();
        for (i, organ) in ORGANS.iter().enumerate() {
            let is_target = i == self.state.target_idx;
            // Подсветка правильного слота: при перетаскивании рядом или подсказка
            let near = if let Some(card) = self.drag_card {
                let dist = ((self.drag_x - organ.cx).powi(2) + (self.drag_y - organ.cy).powi(2)).sqrt();
                is_target && self.state.card_idxs[card] == self.state.target_idx && dist < 42.0
            } else {
                false
            };
            let hint = self.state.hint_active && is_target;

            ctx.save();
            if near || hint {
                // Мягкая пульсирующая зелёная подсветка правильного слота
                ctx.set_global_alpha(0.4 * pulse);
                ctx.begin_path();
                let _ = ctx.arc(organ.cx, organ.cy, organ.r + 10.0 * pulse, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#66bb6a");
                ctx.fill();
                ctx.restore();
            } else {
                ctx.restore();
            }

            // Пунктирный контур-слот
            ctx.save();
            let _ = ctx.translate(organ.cx, organ.cy);
            ctx.set_stroke_style_str(if near || hint { "#43a047" } else { "#bcaaa4" });
            ctx.set_line_width(2.5);
            // Пунктирный контур слота
            let dash = js_sys::Array::new();
            dash.push(&JsValue::from_f64(6.0));
            dash.push(&JsValue::from_f64(5.0));
            let _ = ctx.set_line_dash(&dash);
            if organ.icon == IconKind::Kidneys {
                // Почки: два слота по бокам поясницы, в каждом — ОДНА фасолина
                ctx.begin_path();
                let _ = ctx.ellipse(-26.0, 0.0, 18.0, 24.0, 0.15, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                ctx.begin_path();
                let _ = ctx.ellipse(26.0, 0.0, 18.0, 24.0, -0.15, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
            } else if organ.icon == IconKind::Lungs {
                // Лёгкие: один общий широкий горизонтальный овал в грудной клетке
                ctx.begin_path();
                let _ = ctx.ellipse(0.0, 0.0, 44.0, 24.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
            } else {
                ctx.begin_path();
                let _ = ctx.ellipse(0.0, 0.0, organ.r, organ.r * 0.82, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
            }
            // Полупрозрачная «призрак-иконка» — намёк, что сюда класть орган
            ctx.set_global_alpha(0.35);
            if organ.icon == IconKind::Kidneys {
                // В каждом боковом слоте — ровно ОДНА фасолина
                self.draw_kidney_bean(-26.0, 0.0, 0.15);
                self.draw_kidney_bean(26.0, 0.0, -0.15);
            } else if organ.icon == IconKind::Lungs {
                // Две доли с трахеей внутри общего овала
                self.draw_lung_pair(0.0, 0.0);
            } else {
                self.draw_organ_icon(organ.icon, 0.0, 0.0);
            }
            ctx.restore();
        }
    }

    /// Пара лёгких: две симметричные розовые доли (#f48fb1) с Y-образной
    /// трахеей сверху — как в детских атласах и эмодзи 🫁
    fn draw_lung_pair(&self, cx: f64, cy: f64) {
        let ctx = self.ctx.clone();
        ctx.save();
        let _ = ctx.translate(cx, cy);
        // Левая доля
        ctx.set_fill_style_str("#f48fb1");
        ctx.begin_path();
        let _ = ctx.ellipse(-13.0, 2.0, 11.0, 16.0, -0.12, 0.0, std::f64::consts::PI * 2.0);
        ctx.fill();
        // Правая доля
        ctx.begin_path();
        let _ = ctx.ellipse(13.0, 2.0, 11.0, 16.0, 0.12, 0.0, std::f64::consts::PI * 2.0);
        ctx.fill();
        // Y-образная трахея сверху
        ctx.set_stroke_style_str("#ad1457");
        ctx.set_line_width(2.5);
        ctx.begin_path();
        ctx.move_to(0.0, -18.0);
        ctx.line_to(0.0, -8.0);
        ctx.stroke();
        ctx.begin_path();
        ctx.move_to(0.0, -8.0);
        ctx.line_to(-9.0, -2.0);
        ctx.stroke();
        ctx.begin_path();
        ctx.move_to(0.0, -8.0);
        ctx.line_to(9.0, -2.0);
        ctx.stroke();
        ctx.restore();
    }

    /// Одна фасолина почки: красно-коричневый боб с выемкой внутрь.
    /// На карточке рисуется пара, на силуэте — по одной слева и справа.
    fn draw_kidney_bean(&self, cx: f64, cy: f64, tilt: f64) {
        let ctx = self.ctx.clone();
        ctx.save();
        let _ = ctx.translate(cx, cy);
        // Фасолина — овал с выемкой (рискуем овалом + «выемка» цветом тела)
        ctx.set_fill_style_str("#a15c48");
        ctx.begin_path();
        let _ = ctx.ellipse(0.0, 0.0, 9.0, 14.0, tilt, 0.0, std::f64::consts::PI * 2.0);
        ctx.fill();
        // Выемка внутрь (полукруглым вырезом со стороны центра тела)
        ctx.set_fill_style_str("#fde8d7");
        let notch_x = if tilt >= 0.0 { -7.0 } else { 7.0 };
        ctx.begin_path();
        let _ = ctx.arc(notch_x, 0.0, 4.5, 0.0, std::f64::consts::PI * 2.0);
        ctx.fill();
        ctx.restore();
    }

    fn draw_organ_icon(&self, kind: IconKind, cx: f64, cy: f64) {
        let ctx = self.ctx.clone();
        ctx.save();
        let _ = ctx.translate(cx, cy);
        match kind {
            IconKind::Brain => {
                // Мозг: розовый скруглённый овал с волнистым краем и линией
                // посередине — узнаваемый силуэт мозга (как 🧠)
                ctx.set_fill_style_str("#f48fb1");
                ctx.begin_path();
                let _ = ctx.ellipse(0.0, 0.0, 15.0, 12.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Волнистый край (извилины по контуру)
                ctx.set_stroke_style_str("#ad1457");
                ctx.set_line_width(1.8);
                ctx.begin_path();
                ctx.move_to(-13.0, -4.0);
                ctx.bezier_curve_to(-10.0, -9.0, -6.0, -9.0, -4.0, -5.0);
                ctx.bezier_curve_to(-2.0, -10.0, 2.0, -10.0, 4.0, -5.0);
                ctx.bezier_curve_to(6.0, -9.0, 10.0, -9.0, 13.0, -4.0);
                ctx.stroke();
                // Линия посередине (межполушарная борозда)
                ctx.begin_path();
                ctx.move_to(0.0, -11.0);
                ctx.line_to(0.0, 11.0);
                ctx.stroke();
                // Пара извилинок внутри
                ctx.set_line_width(1.5);
                ctx.begin_path();
                ctx.move_to(-9.0, 2.0);
                ctx.bezier_curve_to(-7.0, 5.0, -5.0, 5.0, -3.0, 2.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(3.0, 2.0);
                ctx.bezier_curve_to(5.0, 5.0, 7.0, 5.0, 9.0, 2.0);
                ctx.stroke();
            }
            IconKind::Heart => {
                // Сердце: классическое яркое красное сердце (#e53935)
                ctx.set_fill_style_str("#e53935");
                ctx.begin_path();
                let _ = ctx.arc(-6.0, -4.0, 7.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(6.0, -4.0, 7.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                ctx.move_to(-13.0, -1.5);
                ctx.line_to(0.0, 13.0);
                ctx.line_to(13.0, -1.5);
                ctx.close_path();
                ctx.fill();
            }
            IconKind::Lungs => {
                // Лёгкие: две симметричные розовые доли с Y-образной трахеей
                self.draw_lung_pair(0.0, 0.0);
            }
            IconKind::Stomach => {
                // Желудок: узнаваемый заполненный оранжевый «мешочек»
                // (буква J / фасоль) с входной и выходной трубочкой
                ctx.set_fill_style_str("#ff8a65");
                ctx.begin_path();
                ctx.move_to(-6.0, -12.0);
                ctx.bezier_curve_to(-14.0, -8.0, -15.0, 4.0, -8.0, 10.0);
                ctx.bezier_curve_to(-2.0, 15.0, 8.0, 13.0, 11.0, 6.0);
                ctx.bezier_curve_to(13.0, 1.0, 10.0, -4.0, 5.0, -5.0);
                ctx.bezier_curve_to(2.0, -6.0, 0.0, -9.0, 0.0, -12.0);
                ctx.close_path();
                ctx.fill();
                // Контур
                ctx.set_stroke_style_str("#d84315");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                ctx.move_to(-6.0, -12.0);
                ctx.bezier_curve_to(-14.0, -8.0, -15.0, 4.0, -8.0, 10.0);
                ctx.bezier_curve_to(-2.0, 15.0, 8.0, 13.0, 11.0, 6.0);
                ctx.bezier_curve_to(13.0, 1.0, 10.0, -4.0, 5.0, -5.0);
                ctx.bezier_curve_to(2.0, -6.0, 0.0, -9.0, 0.0, -12.0);
                ctx.stroke();
                // Входная трубочка (пищевод) сверху
                ctx.set_line_width(2.5);
                ctx.begin_path();
                ctx.move_to(-3.0, -12.0);
                ctx.line_to(-3.0, -17.0);
                ctx.stroke();
                // Выходная трубочка снизу
                ctx.begin_path();
                ctx.move_to(9.0, 8.0);
                ctx.line_to(13.0, 12.0);
                ctx.stroke();
            }
            IconKind::Liver => {
                // Печень: гладкий красно-коричневый клин со скруглёнными углами
                ctx.set_fill_style_str("#a15c48");
                ctx.begin_path();
                ctx.move_to(-13.0, -5.0);
                ctx.bezier_curve_to(-8.0, -11.0, 6.0, -12.0, 12.0, -6.0);
                ctx.bezier_curve_to(15.0, -2.0, 14.0, 4.0, 9.0, 8.0);
                ctx.bezier_curve_to(3.0, 12.0, -6.0, 11.0, -11.0, 6.0);
                ctx.bezier_curve_to(-14.0, 2.0, -15.0, -1.0, -13.0, -5.0);
                ctx.close_path();
                ctx.fill();
            }
            IconKind::Kidneys => {
                // Почки: пара аккуратных красно-коричневых фасолинок
                // с выемкой внутрь (на силуэте рисуется по одной)
                self.draw_kidney_bean(-8.0, 0.0, 0.2);
                self.draw_kidney_bean(8.0, 0.0, -0.2);
            }
        }
        ctx.restore();
    }

    /// Режим «Где находится?»: задание + силуэт со слотами + панель с карточками
    fn draw_where_mode(&mut self) {
        let ctx = self.ctx.clone();
        let target = &ORGANS[self.state.target_idx];

        // Чёткое задание сверху
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 19px Arial");
        let q = format!("Перетащи на место: {}", target.name);
        let qw = text_width(&ctx, &q);
        let _ = ctx.fill_text(&q, (CANVAS_W - qw) / 2.0, 195.0);

        self.draw_silhouette();
        self.draw_slots();

        // Зелёная панель с тремя крупными карточками органов внизу
        let (px, py, pw, ph) = cards_panel_rect();
        ctx.begin_path();
        round_rect(&ctx, px, py, pw, ph, 16.0);
        ctx.set_fill_style_str("#c8e6c9");
        ctx.fill();
        ctx.set_stroke_style_str("#66bb6a");
        ctx.set_line_width(2.5);
        ctx.stroke();

        for i in 0..3 {
            let (bx, by, bw, bh) = card_rect(i);
            // Перетаскиваемую карточку не рисуем на месте — она «в руке»
            if self.drag_card == Some(i) {
                continue;
            }
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.1;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            ctx.begin_path();
            round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0);
            ctx.set_fill_style_str(if press > 0.3 || self.selected_card == Some(i) { "#fff9c4" } else { "#ffffff" });
            ctx.fill();
            let is_hint = self.state.hint_active && i == self.state.correct_idx;
            if is_hint || self.selected_card == Some(i) {
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
            } else {
                ctx.set_stroke_style_str("#90a4ae");
                ctx.set_line_width(2.0);
            }
            ctx.stroke();
            // Векторная иконка органа + название под ней
            let organ = &ORGANS[self.state.card_idxs[i]];
            self.draw_organ_icon(organ.icon, 0.0, -8.0);
            ctx.set_fill_style_str("#37474f");
            ctx.set_font("bold 13px Arial");
            let tw = text_width(&ctx, organ.name);
            let _ = ctx.fill_text(organ.name, -tw / 2.0, bh / 2.0 - 8.0);
            ctx.restore();
        }

        // Перетаскиваемый орган рисуется поверх всего — «в руке» ребёнка
        if let Some(card) = self.drag_card {
            let organ = &ORGANS[self.state.card_idxs[card]];
            ctx.save();
            let _ = ctx.translate(self.drag_x, self.drag_y);
            // Мягкая тень под «рукой»
            ctx.set_global_alpha(0.25);
            ctx.begin_path();
            let _ = ctx.arc(3.0, 5.0, organ.r + 6.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#000000");
            ctx.fill();
            ctx.restore();
            ctx.begin_path();
            let _ = ctx.arc(self.drag_x, self.drag_y, organ.r + 4.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#ffffff");
            ctx.fill();
            ctx.set_stroke_style_str("#66bb6a");
            ctx.set_line_width(3.0);
            ctx.stroke();
            self.draw_organ_icon(organ.icon, self.drag_x, self.drag_y);
        }
    }

    /// Режим «Зачем нужен?»: интерактивная энциклопедия.
    /// На силуэте все 6 органов; нажатие показывает название, иконку и объяснение.
    fn draw_why_mode(&mut self) {
        let ctx = self.ctx.clone();

        // Подсказка сверху
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 17px Arial");
        let hint = "Нажми на любой орган!";
        let hw = text_width(&ctx, hint);
        let _ = ctx.fill_text(hint, (CANVAS_W - hw) / 2.0, 195.0);

        self.draw_silhouette();

        // Все органы на своих местах; выбранный мягко подсвечен
        for (i, organ) in ORGANS.iter().enumerate() {
            let selected = self.state.selected_organ == Some(i);
            if selected {
                ctx.save();
                let pulse = 0.8 + 0.2 * ((js_sys::Date::now() / 450.0) % std::f64::consts::PI).sin();
                ctx.set_global_alpha(0.35 * pulse);
                ctx.begin_path();
                let _ = ctx.arc(organ.cx, organ.cy, organ.r + 10.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#ffd54f");
                ctx.fill();
                ctx.restore();
            }
            // Мягкий овал органа (почки — два боковых слота, лёгкие — общий овал)
            if organ.icon == IconKind::Kidneys {
                ctx.begin_path();
                let _ = ctx.ellipse(organ.cx - 26.0, organ.cy, 18.0, 24.0, 0.15, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(organ.color);
                ctx.fill();
                ctx.set_stroke_style_str(if selected { "#f9a825" } else { "#8d6e63" });
                ctx.set_line_width(if selected { 3.0 } else { 2.0 });
                ctx.stroke();
                ctx.begin_path();
                let _ = ctx.ellipse(organ.cx + 26.0, organ.cy, 18.0, 24.0, -0.15, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(organ.color);
                ctx.fill();
                ctx.set_stroke_style_str(if selected { "#f9a825" } else { "#8d6e63" });
                ctx.set_line_width(if selected { 3.0 } else { 2.0 });
                ctx.stroke();
                // В каждом боковом овале — ровно ОДНА фасолина (не пара!)
                self.draw_kidney_bean(organ.cx - 26.0, organ.cy, 0.15);
                self.draw_kidney_bean(organ.cx + 26.0, organ.cy, -0.15);
            } else if organ.icon == IconKind::Lungs {
                // Лёгкие: один общий широкий горизонтальный овал в грудной клетке
                ctx.begin_path();
                let _ = ctx.ellipse(organ.cx, organ.cy, 44.0, 24.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(organ.color);
                ctx.fill();
                ctx.set_stroke_style_str(if selected { "#f9a825" } else { "#8d6e63" });
                ctx.set_line_width(if selected { 3.0 } else { 2.0 });
                ctx.stroke();
                // Две доли с Y-образной трахеей внутри общего овала
                self.draw_lung_pair(organ.cx, organ.cy);
            } else {
                ctx.begin_path();
                let _ = ctx.ellipse(organ.cx, organ.cy, organ.r, organ.r * 0.82, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(organ.color);
                ctx.fill();
                ctx.set_stroke_style_str(if selected { "#f9a825" } else { "#8d6e63" });
                ctx.set_line_width(if selected { 3.0 } else { 2.0 });
                ctx.stroke();
                self.draw_organ_icon(organ.icon, organ.cx, organ.cy);
            }
        }

        // Большая спокойная плашка с описанием выбранного органа
        let (px, py, pw, ph) = info_panel_rect();
        ctx.begin_path();
        round_rect(&ctx, px, py, pw, ph, 16.0);
        ctx.set_fill_style_str("#ffffff");
        ctx.fill();
        ctx.set_stroke_style_str(if self.state.selected_organ.is_some() { "#66bb6a" } else { "#b0bec5" });
        ctx.set_line_width(2.5);
        ctx.stroke();

        match self.state.selected_organ {
            None => {
                // Пустое состояние: приглашение нажать на орган
                ctx.set_fill_style_str("#78909c");
                ctx.set_font("bold 16px Arial");
                let t1 = "Нажми на любой орган на человечке,";
                let t2 = "и узнаешь, зачем он нужен!";
                let tw1 = text_width(&ctx, t1);
                let tw2 = text_width(&ctx, t2);
                let _ = ctx.fill_text(t1, px + (pw - tw1) / 2.0, py + ph / 2.0 - 6.0);
                let _ = ctx.fill_text(t2, px + (pw - tw2) / 2.0, py + ph / 2.0 + 20.0);
            }
            Some(idx) => {
                let organ = &ORGANS[idx];
                // Крупная векторная иконка слева
                ctx.save();
                let _ = ctx.translate(px + 52.0, py + ph / 2.0);
                let _ = ctx.scale(1.8, 1.8);
                self.draw_organ_icon(organ.icon, 0.0, 0.0);
                ctx.restore();
                // Название
                ctx.set_fill_style_str("#37474f");
                ctx.set_font("bold 20px Arial");
                let _ = ctx.fill_text(organ.name, px + 105.0, py + 34.0);
                // Объяснение простыми словами (с переносом на две строки)
                ctx.set_fill_style_str("#1b5e20");
                ctx.set_font("bold 14px Arial");
                let func = organ.func;
                // Делим описание пополам по словам для аккуратного переноса
                let words: Vec<&str> = func.split(' ').collect();
                if text_width(&ctx, func) > pw - 120.0 {
                    // Ищем точку переноса примерно посередине
                    let mut split = words.len() / 2;
                    for i in 1..words.len() {
                        if text_width(&ctx, &words[..i].join(" ")) > (pw - 130.0) / 2.0 {
                            split = i;
                            break;
                        }
                    }
                    let line1 = words[..split].join(" ");
                    let line2 = words[split..].join(" ");
                    let _ = ctx.fill_text(&line1, px + 105.0, py + 62.0);
                    let _ = ctx.fill_text(&line2, px + 105.0, py + 84.0);
                } else {
                    let _ = ctx.fill_text(func, px + 105.0, py + 66.0);
                }
            }
        }
    }

    fn draw_stars_row(&mut self) {
        let ctx = self.ctx.clone();
        let shown = (self.state.score as usize).min(8);
        if shown == 0 {
            return;
        }
        let start_x = CANVAS_W / 2.0 - (shown as f64 * 28.0) / 2.0 + 14.0;
        for i in 0..shown {
            draw_star(&ctx, start_x + i as f64 * 28.0, 795.0, 9.0);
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
            ctx.set_font("bold 20px Arial");
            let mw = text_width(&ctx, msg);
            let _ = ctx.fill_text(msg, (CANVAS_W - mw) / 2.0, 775.0);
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
                    self.drag_card = None;
                    self.selected_card = None;
                    self.new_round();
                }
                return;
            }
        }

        match self.state.mode {
            SubMode::Where => {
                // Карточки на зелёной панели: начало перетаскивания или выбор тапом
                for i in 0..3 {
                    let (bx, by, bw2, bh2) = card_rect(i);
                    if point_in_rect(x, y, bx, by, bw2, bh2) {
                        self.btn_press[i] = 1.0;
                        self.drag_card = Some(i);
                        self.drag_x = x;
                        self.drag_y = y;
                        return;
                    }
                }
                // Тап по силуэту: если карточка выбрана тапом — проверяем organ
                if let Some(card) = self.selected_card {
                    for (i, organ) in ORGANS.iter().enumerate() {
                        let dist = ((x - organ.cx).powi(2) + (y - organ.cy).powi(2)).sqrt();
                        if dist <= 42.0 {
                            if i == self.state.target_idx && self.state.card_idxs[card] == self.state.target_idx {
                                self.on_success();
                            } else {
                                self.on_wrong();
                            }
                            self.selected_card = None;
                            return;
                        }
                    }
                }
            }
            SubMode::Why => {
                // Нажатие на орган силуэта — показать информацию о нём
                for (i, organ) in ORGANS.iter().enumerate() {
                    let dist = ((x - organ.cx).powi(2) + (y - organ.cy).powi(2)).sqrt();
                    if dist <= 42.0 {
                        self.state.selected_organ = Some(i);
                        return;
                    }
                }
            }
        }
    }

    pub fn on_mouse_move(&mut self, x: f64, y: f64) {
        if self.drag_card.is_some() {
            self.drag_x = x;
            self.drag_y = y;
        }
    }

    pub fn on_mouse_up(&mut self) {
        if let Some(card) = self.drag_card {
            let organ_idx = self.state.card_idxs[card];
            // Проверка: отпущен рядом с правильным слотом?
            let target = &ORGANS[self.state.target_idx];
            let dist = ((self.drag_x - target.cx).powi(2) + (self.drag_y - target.cy).powi(2)).sqrt();
            if organ_idx == self.state.target_idx && dist < 42.0 {
                // Орган мягко встаёт на место — успех
                self.on_success();
                self.new_round();
            } else if dist < 42.0 {
                // Отпущен рядом с неправильным слотом
                self.on_wrong();
            } else {
                // Отпущен мимо силуэта: если это был короткий тап — выбираем карточку
                let (bx, by, bw, bh) = card_rect(card);
                if self.drag_x >= bx && self.drag_x <= bx + bw && self.drag_y >= by && self.drag_y <= by + bh {
                    // Тап по карточке: выделяем её для сценария «тап по человечку»
                    self.selected_card = Some(card);
                } else {
                    self.selected_card = None;
                }
            }
            self.drag_card = None;
        }
    }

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

/// Зелёная панель с карточками органов внизу (режим «Где находится?»)
fn cards_panel_rect() -> (f64, f64, f64, f64) {
    (14.0, 630.0, 392.0, 120.0)
}

/// Прямоугольник карточки органа i на панели
fn card_rect(i: usize) -> (f64, f64, f64, f64) {
    let bw = 116.0;
    let bh = 96.0;
    let gap = 18.0;
    let total = bw * 3.0 + gap * 2.0;
    let start_x = (CANVAS_W - total) / 2.0;
    (start_x + i as f64 * (bw + gap), 642.0, bw, bh)
}

/// Плашка с описанием органа в режиме «Зачем нужен?»
fn info_panel_rect() -> (f64, f64, f64, f64) {
    (18.0, 630.0, 384.0, 110.0)
}