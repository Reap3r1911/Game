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
    Organ { name: "Сердце", icon: IconKind::Heart, func: "Качает кровь по всему телу, как моторчик", cx: 210.0, cy: 316.0, r: 20.0, color: "#ef9a9a" },
    Organ { name: "Лёгкие", icon: IconKind::Lungs, func: "Помогают нам дышать свежим воздухом", cx: 210.0, cy: 364.0, r: 40.0, color: "#b3e5fc" },
    Organ { name: "Печень", icon: IconKind::Liver, func: "Очищает организм от всего лишнего", cx: 182.0, cy: 416.0, r: 23.0, color: "#ce93d8" },
    Organ { name: "Желудок", icon: IconKind::Stomach, func: "Переваривает еду, чтобы у нас были силы", cx: 238.0, cy: 416.0, r: 24.0, color: "#ffcc80" },
    Organ { name: "Почки", icon: IconKind::Kidneys, func: "Фильтруют воду и поддерживают баланс в теле", cx: 210.0, cy: 466.0, r: 24.0, color: "#a5d6a7" },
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
            SubMode::Where => self.draw_where_mode(shared.assets),
            SubMode::Why => self.draw_why_mode(shared.assets),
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
        let _ = ctx.arc(210.0, 244.0, 34.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.set_line_width(3.0);
        ctx.stroke();

        // Простой ровный детский силуэт в стиле плоской иллюстрации:
        // шея -> широкие скруглённые плечи -> просторный торс (x=138..282),
        // две опущенные вдоль тела ручки с округлыми кистями,
        // две ровные параллельные ножки со скруглённым низом.
        ctx.begin_path();
        // Старт: левый край шеи
        ctx.move_to(198.0, 276.0);
        // Шея -> левое плечо (скругление)
        ctx.bezier_curve_to(190.0, 280.0, 174.0, 283.0, 162.0, 290.0);
        // Плечо -> верх левой руки
        ctx.bezier_curve_to(152.0, 296.0, 146.0, 306.0, 144.0, 318.0);
        // Внешняя линия левой руки (ровная, вниз)
        ctx.line_to(138.0, 420.0);
        // Округлая кисть левой руки
        ctx.bezier_curve_to(136.0, 436.0, 142.0, 446.0, 151.0, 446.0);
        ctx.bezier_curve_to(160.0, 446.0, 165.0, 436.0, 164.0, 420.0);
        // Внутренняя линия левой руки (вверх к подмышке)
        ctx.line_to(163.0, 330.0);
        // Подмышка -> плавный левый бок туловища (широкий, x~142)
        ctx.bezier_curve_to(140.0, 360.0, 138.0, 400.0, 140.0, 440.0);
        ctx.bezier_curve_to(141.0, 470.0, 143.0, 490.0, 146.0, 505.0);
        // Внешняя линия левой ноги (ровная параллельная)
        ctx.line_to(156.0, 560.0);
        // Скруглённый низ левой ножки
        ctx.bezier_curve_to(155.0, 578.0, 164.0, 588.0, 176.0, 588.0);
        ctx.bezier_curve_to(188.0, 588.0, 196.0, 578.0, 195.0, 560.0);
        // Внутренняя линия левой ноги (вверх к центру)
        ctx.line_to(194.0, 512.0);
        // Низ живота (centre)
        ctx.line_to(226.0, 512.0);
        // Внутренняя линия правой ноги (вниз)
        ctx.line_to(225.0, 560.0);
        // Скруглённый низ правой ножки
        ctx.bezier_curve_to(224.0, 578.0, 232.0, 588.0, 244.0, 588.0);
        ctx.bezier_curve_to(256.0, 588.0, 265.0, 578.0, 264.0, 560.0);
        // Внешняя линия правой ноги (вверх)
        ctx.line_to(274.0, 505.0);
        // Правый бок туловища (симметрично левому, x~282)
        ctx.bezier_curve_to(277.0, 490.0, 279.0, 470.0, 280.0, 440.0);
        ctx.bezier_curve_to(282.0, 400.0, 280.0, 360.0, 257.0, 330.0);
        // Подмышка -> внутренняя линия правой руки (вниз)
        ctx.line_to(256.0, 420.0);
        // Округлая кисть правой руки
        ctx.bezier_curve_to(255.0, 436.0, 260.0, 446.0, 269.0, 446.0);
        ctx.bezier_curve_to(278.0, 446.0, 284.0, 436.0, 282.0, 420.0);
        // Внешняя линия правой руки (вверх)
        ctx.line_to(276.0, 318.0);
        // Плечо -> шея (скругление)
        ctx.bezier_curve_to(274.0, 306.0, 268.0, 296.0, 258.0, 290.0);
        ctx.bezier_curve_to(246.0, 283.0, 230.0, 280.0, 222.0, 276.0);
        // Замыкаем контур по линии шеи
        ctx.close_path();
        ctx.set_fill_style_str(body);
        ctx.fill();
        ctx.set_stroke_style_str(outline);
        ctx.set_line_width(3.0);
        ctx.stroke();
    }

    /// Пунктирные слоты-контуры органов на силуэте (режим «Где находится?»).
    /// Целевой слот подсвечивается при перетаскивании рядом или после 2 ошибок.
    fn draw_slots(&mut self, assets: &Assets) {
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
                // Почки: два слота по бокам поясницы (±28), в каждом — ОДНА почка
                ctx.begin_path();
                let _ = ctx.ellipse(-28.0, 0.0, 18.0, 24.0, 0.15, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                ctx.begin_path();
                let _ = ctx.ellipse(28.0, 0.0, 18.0, 24.0, -0.15, 0.0, std::f64::consts::PI * 2.0);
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
                // В каждом боковом слоте — ровно ОДНА почка (правая зеркальная)
                self.draw_organ_icon(assets, IconKind::Kidneys, -28.0, 0.0, 34.0, false);
                self.draw_organ_icon(assets, IconKind::Kidneys, 28.0, 0.0, 34.0, true);
            } else {
                self.draw_organ_icon(assets, organ.icon, 0.0, 0.0, organ.r * 1.7, false);
            }
            ctx.restore();
        }
    }

    /// Пара лёгких: две симметричные розовые доли (#f48fb1) с Y-образной
    /// трахеей сверху — как в детских атласах и эмодзи 🫁
    /// (легаси-фоллбэк: сейчас рисуются SVG lungs.svg, метод оставлен)
    #[allow(dead_code)]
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
    /// (легаси-фоллбэк: сейчас рисуются SVG kidney.svg, метод оставлен)
    #[allow(dead_code)]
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

    /// Ключ SVG-ассета для органа (файлы в docs/assets/, см. ASSETS в common.rs)
    fn organ_asset_key(kind: IconKind) -> &'static str {
        match kind {
            IconKind::Brain => "brain",
            IconKind::Heart => "heart",
            IconKind::Lungs => "lungs",
            IconKind::Stomach => "stomach",
            IconKind::Liver => "liver",
            IconKind::Kidneys => "kidney",
        }
    }

    /// Иконка органа: настоящий SVG-ассет (OpenMoji), пока не загрузился —
    /// аккуратный цветной кружок-заглушка. flip=true — зеркальное отражение
    /// (для правой почки на силуэте).
    fn draw_organ_icon(&self, assets: &Assets, kind: IconKind, cx: f64, cy: f64, size: f64, flip: bool) {
        let ctx = self.ctx.clone();
        ctx.save();
        let _ = ctx.translate(cx, cy);
        if flip {
            let _ = ctx.scale(-1.0, 1.0);
        }
        match assets.get(Self::organ_asset_key(kind)) {
            Some(img) => {
                let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(img, -size / 2.0, -size / 2.0, size, size);
            }
            None => {
                // Заглушка: мягкий цветной кружок цвета органа
                let color = match kind {
                    IconKind::Brain => "#f48fb1",
                    IconKind::Heart => "#e53935",
                    IconKind::Lungs => "#f48fb1",
                    IconKind::Stomach => "#ff8a65",
                    IconKind::Liver => "#a15c48",
                    IconKind::Kidneys => "#a15c48",
                };
                ctx.set_fill_style_str(color);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size / 2.0 * 0.8, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
        }
        ctx.restore();
    }

    /// Режим «Где находится?»: задание + силуэт со слотами + панель с карточками
    fn draw_where_mode(&mut self, assets: &Assets) {
        let ctx = self.ctx.clone();
        let target = &ORGANS[self.state.target_idx];

        // Чёткое задание сверху
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 19px Arial");
        let q = format!("Перетащи на место: {}", target.name);
        let qw = text_width(&ctx, &q);
        let _ = ctx.fill_text(&q, (CANVAS_W - qw) / 2.0, 195.0);

        self.draw_silhouette();
        self.draw_slots(assets);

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
            // SVG-иконка органа + название под ней
            let organ = &ORGANS[self.state.card_idxs[i]];
            if organ.icon == IconKind::Kidneys {
                // На карточке — пара почек рядом (левая и зеркальная правая)
                self.draw_organ_icon(assets, IconKind::Kidneys, -14.0, -8.0, 34.0, false);
                self.draw_organ_icon(assets, IconKind::Kidneys, 14.0, -8.0, 34.0, true);
            } else {
                self.draw_organ_icon(assets, organ.icon, 0.0, -8.0, 42.0, false);
            }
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
            if organ.icon == IconKind::Kidneys {
                // В руке — пара почек
                self.draw_organ_icon(assets, IconKind::Kidneys, self.drag_x - 12.0, self.drag_y, 34.0, false);
                self.draw_organ_icon(assets, IconKind::Kidneys, self.drag_x + 12.0, self.drag_y, 34.0, true);
            } else {
                self.draw_organ_icon(assets, organ.icon, self.drag_x, self.drag_y, 46.0, false);
            }
        }
    }

    /// Режим «Зачем нужен?»: интерактивная энциклопедия.
    /// На силуэте все 6 органов; нажатие показывает название, иконку и объяснение.
    fn draw_why_mode(&mut self, assets: &Assets) {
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
            if organ.icon == IconKind::Kidneys {
                // Почки: две отдельные иконки kidney.svg на пояснице (±28),
                // правая — зеркально отражённая (scale(-1, 1))
                self.draw_organ_icon(assets, IconKind::Kidneys, organ.cx - 28.0, organ.cy, 38.0, false);
                self.draw_organ_icon(assets, IconKind::Kidneys, organ.cx + 28.0, organ.cy, 38.0, true);
            } else {
                // Остальные органы: мягкий овал-подложка цвета органа + SVG сверху
                ctx.begin_path();
                let _ = ctx.ellipse(organ.cx, organ.cy, organ.r, organ.r * 0.82, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(organ.color);
                ctx.fill();
                ctx.set_stroke_style_str(if selected { "#f9a825" } else { "#8d6e63" });
                ctx.set_line_width(if selected { 3.0 } else { 2.0 });
                ctx.stroke();
                self.draw_organ_icon(assets, organ.icon, organ.cx, organ.cy, organ.r * 1.7, false);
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
                // Крупная SVG-иконка слева
                ctx.save();
                let _ = ctx.translate(px + 52.0, py + ph / 2.0);
                self.draw_organ_icon(assets, organ.icon, 0.0, 0.0, 64.0, false);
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