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
    /// (легаси: раньше использовался для овалов-подложек; сейчас рисуются
    /// только чистые SVG-иконки, поле оставлено)
    #[allow(dead_code)]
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
    Organ { name: "Мозг", icon: IconKind::Brain, func: "Помогает думать, учиться и управлять телом", cx: 210.0, cy: 202.0, r: 22.0, color: "#f8bbd0" },
    Organ { name: "Сердце", icon: IconKind::Heart, func: "Качает кровь по всему телу, как моторчик", cx: 244.0, cy: 314.0, r: 19.0, color: "#ef9a9a" },
    Organ { name: "Лёгкие", icon: IconKind::Lungs, func: "Помогают нам дышать свежим воздухом", cx: 210.0, cy: 304.0, r: 40.0, color: "#b3e5fc" },
    Organ { name: "Печень", icon: IconKind::Liver, func: "Очищает организм от всего лишнего", cx: 186.0, cy: 392.0, r: 18.0, color: "#ce93d8" },
    Organ { name: "Желудок", icon: IconKind::Stomach, func: "Переваривает еду, чтобы у нас были силы", cx: 220.0, cy: 356.0, r: 24.0, color: "#ffcc80" },
    Organ { name: "Почки", icon: IconKind::Kidneys, func: "Фильтруют воду и поддерживают баланс в теле", cx: 210.0, cy: 422.0, r: 19.0, color: "#a5d6a7" },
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

    /// Текст подсказки «Как играть?» — соответствует активному подрежиму
    fn help_text(self) -> &'static str {
        match self {
            SubMode::Where => "Перетаскивай карточки с органами на нужные места человечка. Отвечай спокойно — если ошибёшься, правильный орган подсветится сам. Кнопка «?» напомнит правила.",
            SubMode::Why => "Нажимай прямо на органы на силуэте человечка — я расскажу, как они называются и зачем нужны. Кнопка «?» напомнит правила.",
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
    /// Последний выбранный target — чтобы organ не повторялся подряд 2+ раза
    last_target: Option<usize>,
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
    /// Пауза показа результата: правильный орган виден на человечке 1.2с,
    /// затем новый раунд (карточки заблокированы от повторного нажатия)
    next_round_at: Option<f64>,
    pub score_bump_requested: bool,
    pub menu_requested: bool,
    pub goto_section: Option<usize>,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,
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
                last_target: None,
            },
            rng: Rng((js_sys::Date::now() as u32).max(1)),
            btn_press: [0.0; 3],
            last_frame_ms: js_sys::Date::now(),
            drag_card: None,
            drag_x: 0.0,
            drag_y: 0.0,
            selected_card: None,
            next_round_at: None,
            score_bump_requested: false,
            menu_requested: false,
            goto_section: None,
            show_help: false,
        };
        app.new_round();
        Ok(app)
    }

    /// Новый пример: случайный орган + три карточки (правильная + две другие).
    /// target гарантированно отличается от last_target — один и тот же орган
    /// никогда не выпадает 2–4 раза подряд.
    fn new_round(&mut self) {
        self.state.message = None;
        self.state.msg_until = None;
        self.state.hint_active = false;
        self.drag_card = None;
        self.selected_card = None;
        self.next_round_at = None;
        // Выбор target без повтора подряд
        let mut target = self.rng.next_u32() as usize % ORGANS.len();
        if let Some(last) = self.state.last_target {
            let mut guard = 0;
            while target == last && guard < 50 {
                target = self.rng.next_u32() as usize % ORGANS.len();
                guard += 1;
            }
        }
        self.state.last_target = Some(target);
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
        // Озвучка задания: «Найди: <орган>» (один раз на раунд)
        crate::common::speak(
            &format!("Найди: {}", ORGANS[target].name),
            Self::sound_on(),
        );
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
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
        // Пауза показа результата: правильный орган виден на человечке 1.2с,
        // затем новый раунд (карточки заблокированы от повторного нажатия)
        self.next_round_at = Some(js_sys::Date::now() + 1200.0);
    }

    fn on_wrong(&mut self) {
        // Безошибочное обучение: после 2 ошибок — мягкая подсветка
        self.state.wrong_streak += 1;
        if self.state.wrong_streak >= 2 {
            self.state.hint_active = true;
            self.set_message("Подсветка покажет, куда положить!");
            crate::common::speak("Смотри на зелёную подсказку", Self::sound_on());
        } else {
            self.set_message("Попробуй ещё раз!");
            crate::common::speak("Попробуй ещё раз", Self::sound_on());
        }
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();
        // Небо — динамический цвет по погоде; линию травы y=648 и тень под
        // ногами персонажа не трогаем (заземление силуэта)
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        ctx.set_fill_style_str("#a5d6a7");
        ctx.fill_rect(0.0, 648.0, CANVAS_W, CANVAS_H - 648.0);

        crate::menu::draw_clouds(shared);

        self.draw_header();
        self.draw_mode_switcher();

        match self.state.mode {
            SubMode::Where => self.draw_where_mode(shared.assets),
            SubMode::Why => self.draw_why_mode(shared.assets),
        }

        // Жетонная доска «5 шагов до награды» — нижняя полоса экрана
        let ctx = self.ctx.clone();
        draw_token_board(&ctx, self.state.score, CANVAS_W / 2.0, 786.0);
        self.draw_message();

        self.draw_menu_button();
        crate::menu::draw_score_badge(shared);

        // Кнопка подсказки «?» рядом с «🏠» (единый App Bar)
        draw_help_button(&ctx);

        // Модальное окно подсказки — поверх всех элементов экрана
        if self.show_help {
            draw_help_modal(
                &ctx,
                "Как играть?",
                self.state.mode.help_text(),
            );
        }
    }

    fn draw_menu_button(&mut self) {
        let ctx = self.ctx.clone();
        let (bx, by, bw, bh) = menu_button_rect();
        // Тактильная кнопка без серой рамки: мягкий бортик-тень снизу
        draw_tactile_card(&ctx, bx, by, bw, bh, 12.0, "#ffffff", "#cfd8dc");
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 20px Arial");
        let label = "🏠";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 7.0);
    }

    fn draw_header(&mut self) {
        let ctx = self.ctx.clone();
        // Заголовок в единой верхней панели App Bar (y=16..60): по центру экрана,
        // между кнопкой «🏠» слева и бейджем звёзд справа.
        // 18px — чтобы длинный заголовок не касался кнопки «?» слева.
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 18px Arial");
        let title = "Органы человека";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Переключатель режимов «Где находится?» / «Зачем нужен?» —
    /// единый сегментированный контрол (общая подложка-капсула + активная
    /// вкладка #1976d2 с белым текстом, неактивные — тёмно-серый текст)
    fn draw_mode_switcher(&mut self) {
        let ctx = self.ctx.clone();
        let labels = [SubMode::Where.label(), SubMode::Why.label()];
        let active = match self.state.mode {
            SubMode::Where => 0,
            SubMode::Why => 1,
        };
        draw_segmented_control(&ctx, &labels, active);
    }

    /// Добрый схематичный силуэт ребёнка: пропорциональный и живой —
    /// плавные округлые плечи, естественная ширина грудной клетки и талии
    /// (чуть шире в груди, чтобы все органы свободно помещались), руки с
    /// закруглёнными кистями, ноги со ступнями. Мягкий светло-персиковый
    /// цвет тела (#fde8d7) с контуром (#e8b98a). Голова строго ниже строки
    /// вопроса (y=195).
    fn draw_silhouette(&mut self, assets: &Assets) {
        let ctx = self.ctx.clone();
        // Мягкая овальная тень под ступнями на траве — персонаж «заземлён»
        ctx.set_fill_style_str("rgba(46, 125, 50, 0.22)");
        ctx.begin_path();
        let _ = ctx.ellipse(210.0, 648.0, 68.0, 10.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.fill();
        // Мультяшный персонаж (docs/assets/body.svg, viewBox 280×460):
        // рисуем крупнее — x=60.0, y=158.0, 300×490, чтобы ступни встали
        // ровно на линию травы y=648.0.
        match assets.get("body") {
            Some(img) => {
                let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(img, 60.0, 158.0, 300.0, 490.0);
            }
            None => {
                // Заглушка пока SVG грузится: мягкий персиковый овал-туловище
                ctx.set_fill_style_str("#fdd7be");
                ctx.begin_path();
                let _ = ctx.arc(210.0, 250.0, 45.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.set_stroke_style_str("#e5b598");
                ctx.set_line_width(2.5);
                ctx.stroke();
            }
        }
    }

    /// Слоты органов на теле персонажа (режим «Где находится?»).
    /// ЧИСТЫЙ силуэт: остальные 5 органов и белые круги-слоты НЕ рисуются.
    /// Правильный орган появляется на теле только после верного ответа
    /// (next_round_at) и остаётся видимым 1.2 секунды; во время паузы
    /// целевое место мягко подсвечено зелёным. После 2 ошибок подряд
    /// (hint_active) целевое место пульсирует зелёным свечением.
    fn draw_slots(&mut self, assets: &Assets) {
        let ctx = self.ctx.clone();
        let target_idx = self.state.target_idx;
        let organ = &ORGANS[target_idx];

        // Пауза показа результата: правильный орган виден на человечке
        if self.next_round_at.is_some() {
            ctx.save();
            ctx.set_global_alpha(0.92);
            if organ.icon == IconKind::Kidneys {
                // Две почки на пояснице (±26), правая зеркальная
                self.draw_organ_icon(assets, IconKind::Kidneys, organ.cx - 26.0, organ.cy, 26.0, false);
                self.draw_organ_icon(assets, IconKind::Kidneys, organ.cx + 26.0, organ.cy, 26.0, true);
            } else {
                let size = match organ.icon {
                    IconKind::Brain => 36.0,
                    IconKind::Heart => 32.0,
                    IconKind::Lungs => 78.0,
                    IconKind::Liver => 28.0,
                    IconKind::Stomach => 52.0,
                    IconKind::Kidneys => 26.0,
                };
                self.draw_organ_icon(assets, organ.icon, organ.cx, organ.cy, size, false);
            }
            ctx.restore();
        }

        // Мягкая зелёная подсветка целевого места:
        // - после 2 ошибок подряд (hint_active) — пульсирующее свечение;
        // - во время паузы показа результата — спокойная подсветка.
        // Для почек — ДВА аккуратных ореола радиусом 19px вокруг каждой почки.
        let hint = self.state.hint_active || self.next_round_at.is_some();
        if hint {
            let pulse = 0.7 + 0.3 * ((js_sys::Date::now() / 450.0) % std::f64::consts::PI).sin();
            ctx.save();
            ctx.set_global_alpha(0.35 * pulse);
            if organ.icon == IconKind::Kidneys {
                for side in [-26.0, 26.0] {
                    ctx.begin_path();
                    let _ = ctx.arc(organ.cx + side, organ.cy, 19.0, 0.0, std::f64::consts::PI * 2.0);
                    ctx.set_fill_style_str("#66bb6a");
                    ctx.fill();
                }
            } else {
                let pocket_r = organ.r + 6.0;
                ctx.begin_path();
                let _ = ctx.arc(organ.cx, organ.cy, pocket_r + 10.0 * pulse, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#66bb6a");
                ctx.fill();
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

        // Чёткое задание сверху (строка задания на y=140)
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 19px Arial");
        let q = format!("Перетащи на место: {}", target.name);
        let qw = text_width(&ctx, &q);
        let _ = ctx.fill_text(&q, (CANVAS_W - qw) / 2.0, 140.0);

        self.draw_silhouette(assets);
        self.draw_slots(assets);

        // Зелёная док-панель с тремя крупными карточками органов внизу
        let (px, py, pw, ph) = cards_panel_rect();
        draw_tactile_card(&ctx, px, py, pw, ph, 16.0, "#c8e6c9", "#a5d6a7");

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
            // Тактильная белая карточка без серой рамки: мягкий бортик-тень снизу
            draw_tactile_card(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 12.0,
                if press > 0.3 || self.selected_card == Some(i) { "#fff9c4" } else { "#ffffff" },
                "#cfd8dc");
            let is_hint = self.state.hint_active && i == self.state.correct_idx;
            if is_hint {
                // Мягкая зелёная рамка только при подсказке после 2 ошибок
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 12.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(3.5);
                ctx.stroke();
            }
            // Компактная горизонтальная плашка: иконка слева + название справа
            let organ = &ORGANS[self.state.card_idxs[i]];
            if organ.icon == IconKind::Kidneys {
                // На карточке — пара почек рядом (левая и зеркальная правая)
                self.draw_organ_icon(assets, IconKind::Kidneys, -bw / 2.0 + 20.0, 0.0, 26.0, false);
                self.draw_organ_icon(assets, IconKind::Kidneys, -bw / 2.0 + 38.0, 0.0, 26.0, true);
            } else {
                self.draw_organ_icon(assets, organ.icon, -bw / 2.0 + 29.0, 0.0, 30.0, false);
            }
            ctx.set_fill_style_str("#37474f");
            ctx.set_font("bold 13px Arial");
            let _ = ctx.fill_text(organ.name, -bw / 2.0 + 52.0, 5.0);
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

        // Подсказка сверху (строка задания на y=140)
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 17px Arial");
        let hint = "Нажми на любой орган!";
        let hw = text_width(&ctx, hint);
        let _ = ctx.fill_text(hint, (CANVAS_W - hw) / 2.0, 140.0);

        self.draw_silhouette(assets);

        // Все органы на своих местах в плотной атлас-компоновке;
        // выбранный мягко подсвечен. Порядок слоёв: Лёгкие -> Сердце ->
        // Желудок -> Печень -> Почки -> Мозг.
        let layer_order = [IconKind::Lungs, IconKind::Heart, IconKind::Stomach, IconKind::Liver, IconKind::Kidneys, IconKind::Brain];
        for kind in layer_order {
            let idx = ORGANS.iter().position(|o| o.icon == kind).unwrap_or(0);
            let organ = &ORGANS[idx];
            let selected = self.state.selected_organ == Some(idx);
            if selected {
                // Выбранный орган мягко подсвечен. Для почек — ДВА аккуратных
                // ореола радиусом 19px вокруг каждой почки (а не один большой
                // круг посередине).
                ctx.save();
                let pulse = 0.8 + 0.2 * ((js_sys::Date::now() / 450.0) % std::f64::consts::PI).sin();
                ctx.set_global_alpha(0.35 * pulse);
                if organ.icon == IconKind::Kidneys {
                    for side in [-26.0, 26.0] {
                        ctx.begin_path();
                        let _ = ctx.arc(organ.cx + side, organ.cy, 19.0, 0.0, std::f64::consts::PI * 2.0);
                        ctx.set_fill_style_str("#ffd54f");
                        ctx.fill();
                    }
                } else {
                    ctx.begin_path();
                    let _ = ctx.arc(organ.cx, organ.cy, organ.r + 10.0, 0.0, std::f64::consts::PI * 2.0);
                    ctx.set_fill_style_str("#ffd54f");
                    ctx.fill();
                }
                ctx.restore();
            }
            if organ.icon == IconKind::Kidneys {
                // Почки: две отдельные иконки kidney.svg на пояснице (±26),
                // правая — зеркально отражённая (scale(-1, 1))
                self.draw_organ_icon(assets, IconKind::Kidneys, organ.cx - 26.0, organ.cy, 26.0, false);
                self.draw_organ_icon(assets, IconKind::Kidneys, organ.cx + 26.0, organ.cy, 26.0, true);
            } else {
                // Чистая SVG-иконка прямо на теле (без серых овальных подложек)
                let size = match organ.icon {
                    IconKind::Brain => 36.0,
                    IconKind::Heart => 32.0,
                    IconKind::Lungs => 78.0,
                    IconKind::Liver => 28.0,
                    IconKind::Stomach => 52.0,
                    IconKind::Kidneys => 26.0,
                };
                self.draw_organ_icon(assets, organ.icon, organ.cx, organ.cy, size, false);
            }
        }

        // Большая спокойная плашка с описанием выбранного органа
        let (px, py, pw, ph) = info_panel_rect();
        draw_tactile_card(&ctx, px, py, pw, ph, 16.0, "#ffffff", "#cfd8dc");

        match self.state.selected_organ {
            None => {
                // Пустое состояние: приглашение нажать на орган
                ctx.set_fill_style_str("#78909c");
                ctx.set_font("bold 15px Arial");
                let t1 = "Нажми на любой орган на человечке,";
                let t2 = "и узнаешь, зачем он нужен!";
                let tw1 = text_width(&ctx, t1);
                let tw2 = text_width(&ctx, t2);
                let _ = ctx.fill_text(t1, px + (pw - tw1) / 2.0, py + ph / 2.0 - 4.0);
                let _ = ctx.fill_text(t2, px + (pw - tw2) / 2.0, py + ph / 2.0 + 18.0);
            }
            Some(idx) => {
                let organ = &ORGANS[idx];
                // Компактная SVG-иконка слева
                ctx.save();
                let _ = ctx.translate(px + 40.0, py + ph / 2.0);
                self.draw_organ_icon(assets, organ.icon, 0.0, 0.0, 52.0, false);
                ctx.restore();
                // Название
                ctx.set_fill_style_str("#37474f");
                ctx.set_font("bold 18px Arial");
                let _ = ctx.fill_text(organ.name, px + 78.0, py + 26.0);
                // Объяснение простыми словами (с переносом на две строки)
                ctx.set_fill_style_str("#1b5e20");
                ctx.set_font("bold 13px Arial");
                let func = organ.func;
                // Делим описание пополам по словам для аккуратного переноса
                let words: Vec<&str> = func.split(' ').collect();
                if text_width(&ctx, func) > pw - 95.0 {
                    // Ищем точку переноса примерно посередине
                    let mut split = words.len() / 2;
                    for i in 1..words.len() {
                        if text_width(&ctx, &words[..i].join(" ")) > (pw - 100.0) / 2.0 {
                            split = i;
                            break;
                        }
                    }
                    let line1 = words[..split].join(" ");
                    let line2 = words[split..].join(" ");
                    let _ = ctx.fill_text(&line1, px + 78.0, py + 48.0);
                    let _ = ctx.fill_text(&line2, px + 78.0, py + 66.0);
                } else {
                    let _ = ctx.fill_text(func, px + 78.0, py + 52.0);
                }
            }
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
            let _ = ctx.fill_text(msg, (CANVAS_W - mw) / 2.0, 758.0);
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
            // Озвучиваем правила модального окна «Как играть?» (текст активного подрежима)
            crate::common::speak(self.state.mode.help_text(), Self::sound_on());
            return;
        }

        // Кнопка «Меню»
        let (mbx, mby, mbw, mbh) = menu_button_rect();
        if point_in_rect(x, y, mbx, mby, mbw, mbh) {
            self.menu_requested = true;
            return;
        }

        // Переключатель режимов (единый сегментированный контрол)
        let modes = [SubMode::Where, SubMode::Why];
        for (i, m) in modes.iter().enumerate() {
            let (bx, by, bw, bh) = segmented_rect(i, 2);
            if point_in_rect(x, y, bx, by, bw, bh) {
                if self.state.mode != *m {
                    self.state.mode = *m;
                    self.state.wrong_streak = 0;
                    self.state.hint_active = false;
                    self.drag_card = None;
                    self.selected_card = None;
                    self.next_round_at = None;
                    self.new_round();
                }
                return;
            }
        }

        match self.state.mode {
            SubMode::Where => {
                // Пауза показа результата: карточки заблокированы от повторного нажатия
                if self.next_round_at.is_some() {
                    return;
                }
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
                // Тап по силуэту: если карточка выбрана тапом — проверяем organ.
                // Ищем БЛИЖАЙШИЙ орган к точке касания (радиус 40px):
                // для почек расстояние считается до обеих почек отдельно
                // (левая cx-26 и правая cx+26) — берётся минимум из двух.
                if let Some(card) = self.selected_card {
                    if let Some(i) = Self::nearest_organ(x, y) {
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
            SubMode::Why => {
                // Нажатие на орган силуэта — показать информацию о нём.
                // Ближайший орган в радиусе 40px (почки — до обеих отдельно).
                if let Some(i) = Self::nearest_organ(x, y) {
                    self.state.selected_organ = Some(i);
                    // Озвучка: название органа и зачем он нужен
                    crate::common::speak(
                        &format!("{}: {}", ORGANS[i].name, ORGANS[i].func),
                        Self::sound_on(),
                    );
                    return;
                }
            }
        }
    }

    /// Ближайший орган к точке касания в радиусе 40px.
    /// Для Почек расстояние считается до обеих почек отдельно (левая cx-26,
    /// правая cx+26) и берётся минимум — нажатие на любую почку срабатывает
    /// точно, а лёгкие не перехватываются сердцем.
    fn nearest_organ(x: f64, y: f64) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (i, organ) in ORGANS.iter().enumerate() {
            let d = if organ.icon == IconKind::Kidneys {
                // Минимум из расстояний до левой и правой почки
                let dl = ((x - (organ.cx - 26.0)).powi(2) + (y - organ.cy).powi(2)).sqrt();
                let dr = ((x - (organ.cx + 26.0)).powi(2) + (y - organ.cy).powi(2)).sqrt();
                dl.min(dr)
            } else {
                ((x - organ.cx).powi(2) + (y - organ.cy).powi(2)).sqrt()
            };
            if d <= 40.0 && best.map_or(true, |(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        best.map(|(i, _)| i)
    }

    pub fn on_mouse_move(&mut self, x: f64, y: f64) {
        if self.drag_card.is_some() {
            self.drag_x = x;
            self.drag_y = y;
        }
    }

    pub fn on_mouse_up(&mut self) {
        // Пауза показа результата: перетаскивание заблокировано
        if self.next_round_at.is_some() {
            return;
        }
        if let Some(card) = self.drag_card {
            let organ_idx = self.state.card_idxs[card];
            // Проверка: отпущен рядом с правильным слотом? Радиус 40px,
            // для почек — минимум до левой/правой почки.
            let target = &ORGANS[self.state.target_idx];
            let dist = if target.icon == IconKind::Kidneys {
                let dl = ((self.drag_x - (target.cx - 26.0)).powi(2) + (self.drag_y - target.cy).powi(2)).sqrt();
                let dr = ((self.drag_x - (target.cx + 26.0)).powi(2) + (self.drag_y - target.cy).powi(2)).sqrt();
                dl.min(dr)
            } else {
                ((self.drag_x - target.cx).powi(2) + (self.drag_y - target.cy).powi(2)).sqrt()
            };
            if organ_idx == self.state.target_idx && dist < 40.0 {
                // Орган мягко встаёт на место — успех; новый раунд
                // запустится автоматически через 1.2с (next_round_at)
                self.on_success();
            } else if dist < 40.0 {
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

        // Пауза показа результата истекла — новый раунд со следующим органом
        if let Some(at) = self.next_round_at {
            if now_ms >= at {
                self.new_round();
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
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}

/// Зелёная док-панель с карточками органов внизу (режим «Где находится?»).
/// Единая сетка: отступы 16px по краям (x=16, w=388), y=668..736.
fn cards_panel_rect() -> (f64, f64, f64, f64) {
    (16.0, 668.0, 388.0, 68.0)
}

/// Прямоугольник карточки органа i на панели (компактная горизонтальная плашка:
/// иконка слева + название справа). Тактильные белые карточки без серых рамок.
fn card_rect(i: usize) -> (f64, f64, f64, f64) {
    let bw = 116.0;
    let bh = 52.0;
    let gap = 12.0;
    let total = bw * 3.0 + gap * 2.0;
    let start_x = (CANVAS_W - total) / 2.0;
    (start_x + i as f64 * (bw + gap), 676.0, bw, bh)
}

/// Плашка с описанием органа в режиме «Зачем нужен?» (компактная аккуратная,
/// тактильная белая карточка без серой рамки)
fn info_panel_rect() -> (f64, f64, f64, f64) {
    (16.0, 668.0, 388.0, 78.0)
}