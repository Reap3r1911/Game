//! Раздел «Карточки просьб» — упрощённый PECS (Picture Exchange Communication
//! System) для неговорящих и малоговорящих детей с РАС.
//! 60 крупных тактильных карточек в 5 категориях («Базовые», «Еда», «Занятия»,
//! «Люди и места», «Гигиена»): нажатие добавляет карточку в верхнюю полосу
//! фразы «Я хочу...» (до 3 карточек) и ВСЕГДА озвучивается голосом
//! (независимо от настройки звука в играх — это коммуникатор, а не тренажёр).

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты (Windows/macOS/Android)
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

/// Категория карточек просьб
#[derive(Clone, Copy, PartialEq, Debug)]
enum Category {
    /// «Базовые»: базовые потребности и ответы (12 карточек)
    Basic,
    /// «Еда»: напитки и блюда (12 карточек)
    Food,
    /// «Занятия»: игрушки и активности (12 карточек)
    Activities,
    /// «Люди и места»: люди и локации (12 карточек)
    PeoplePlaces,
    /// «Гигиена»: туалет, мытьё рук, зубы, душ (12 карточек)
    Hygiene,
}

impl Category {
    /// Название категории для сегментированного переключателя
    #[allow(dead_code)]
    fn label(&self) -> &'static str {
        match self {
            Category::Basic => "Базовые",
            Category::Food => "Еда",
            Category::Activities => "Занятия",
            Category::PeoplePlaces => "Люди и места",
            Category::Hygiene => "Гигиена",
        }
    }
}

/// Карточка просьбы: эмодзи + подпись + фраза для озвучки
#[derive(Clone, Copy)]
struct PecCard {
    emoji: &'static str,
    name: &'static str,
    /// Текст для озвучки при нажатии (например «Хочу пить»)
    speak_text: &'static str,
}

/// Карточки категории «Базовые» (сетка 3×4)
const BASIC_CARDS: [PecCard; 12] = [
    PecCard { emoji: "💧", name: "Хочу пить", speak_text: "Хочу пить" },
    PecCard { emoji: "🍲", name: "Хочу кушать", speak_text: "Хочу кушать" },
    PecCard { emoji: "🚽", name: "В туалет", speak_text: "В туалет" },
    PecCard { emoji: "🩹", name: "Болит", speak_text: "Болит" },
    PecCard { emoji: "🛋️", name: "Перерыв", speak_text: "Перерыв" },
    PecCard { emoji: "🙏", name: "Помоги", speak_text: "Помоги" },
    PecCard { emoji: "✅", name: "Да", speak_text: "Да" },
    PecCard { emoji: "❌", name: "Нет", speak_text: "Нет" },
    PecCard { emoji: "✋", name: "Стоп", speak_text: "Стоп" },
    PecCard { emoji: "➕", name: "Ещё", speak_text: "Ещё" },
    PecCard { emoji: "😴", name: "Спать", speak_text: "Спать" },
    PecCard { emoji: "🧣", name: "Холодно", speak_text: "Холодно" },
];

/// Карточки категории «Еда» (сетка 3×4)
const FOOD_CARDS: [PecCard; 12] = [
    PecCard { emoji: "🥛", name: "Вода", speak_text: "Вода" },
    PecCard { emoji: "🧃", name: "Сок", speak_text: "Сок" },
    PecCard { emoji: "🫖", name: "Чай", speak_text: "Чай" },
    PecCard { emoji: "🍼", name: "Молоко", speak_text: "Молоко" },
    PecCard { emoji: "🥣", name: "Суп", speak_text: "Суп" },
    PecCard { emoji: "🍚", name: "Каша", speak_text: "Каша" },
    PecCard { emoji: "🍞", name: "Хлеб", speak_text: "Хлеб" },
    PecCard { emoji: "🍎", name: "Яблоко", speak_text: "Яблоко" },
    PecCard { emoji: "🍌", name: "Банан", speak_text: "Банан" },
    PecCard { emoji: "🍪", name: "Печенье", speak_text: "Печенье" },
    PecCard { emoji: "🧀", name: "Сыр", speak_text: "Сыр" },
    PecCard { emoji: "🍨", name: "Йогурт", speak_text: "Йогурт" },
];

/// Карточки категории «Занятия» (сетка 3×4)
const ACTIVITIES_CARDS: [PecCard; 12] = [
    PecCard { emoji: "🧸", name: "Игрушка", speak_text: "Игрушка" },
    PecCard { emoji: "⚽", name: "Мяч", speak_text: "Мяч" },
    PecCard { emoji: "🧩", name: "Пазл", speak_text: "Пазл" },
    PecCard { emoji: "🚗", name: "Машинка", speak_text: "Машинка" },
    PecCard { emoji: "📚", name: "Книжка", speak_text: "Книжка" },
    PecCard { emoji: "🎨", name: "Рисовать", speak_text: "Рисовать" },
    PecCard { emoji: "🧱", name: "Кубики", speak_text: "Кубики" },
    PecCard { emoji: "🎵", name: "Музыка", speak_text: "Музыка" },
    PecCard { emoji: "📺", name: "Мультик", speak_text: "Мультик" },
    PecCard { emoji: "🌳", name: "Гулять", speak_text: "Гулять" },
    PecCard { emoji: "🛝", name: "Площадка", speak_text: "Площадка" },
    PecCard { emoji: "🛁", name: "Купаться", speak_text: "Купаться" },
];

/// Карточки категории «Люди и места» (сетка 3×4)
const PEOPLE_PLACES_CARDS: [PecCard; 12] = [
    PecCard { emoji: "👩", name: "Мама", speak_text: "Мама" },
    PecCard { emoji: "👨", name: "Папа", speak_text: "Папа" },
    PecCard { emoji: "👵", name: "Бабушка", speak_text: "Бабушка" },
    PecCard { emoji: "👴", name: "Дедушка", speak_text: "Дедушка" },
    PecCard { emoji: "👩‍🏫", name: "Учитель", speak_text: "Учитель" },
    PecCard { emoji: "🩺", name: "Врач", speak_text: "Врач" },
    PecCard { emoji: "🏠", name: "Дома", speak_text: "Дома" },
    PecCard { emoji: "🏫", name: "В школу", speak_text: "В школу" },
    PecCard { emoji: "🛒", name: "В магазин", speak_text: "В магазин" },
    PecCard { emoji: "🚙", name: "В машину", speak_text: "В машину" },
    PecCard { emoji: "🚿", name: "В ванную", speak_text: "В ванную" },
    PecCard { emoji: "🛏️", name: "В кровать", speak_text: "В кровать" },
];

/// Карточки категории «Гигиена» (сетка 3×4): туалет, мытьё рук, зубы, душ
const HYGIENE_CARDS: [PecCard; 12] = [
    PecCard { emoji: "🚽", name: "На горшок", speak_text: "На горшок" },
    PecCard { emoji: "🧻", name: "Бумага", speak_text: "Бумага" },
    PecCard { emoji: "🚰", name: "Открыть кран", speak_text: "Открыть кран" },
    PecCard { emoji: "🧼", name: "Мыло", speak_text: "Мыло" },
    PecCard { emoji: "🫧", name: "Мыть руки", speak_text: "Мыть руки" },
    PecCard { emoji: "🧻", name: "Полотенце", speak_text: "Полотенце" },
    PecCard { emoji: "🪥", name: "Зубная щётка", speak_text: "Зубная щётка" },
    PecCard { emoji: "🧴", name: "Зубная паста", speak_text: "Зубная паста" },
    PecCard { emoji: "😁", name: "Чистить зубы", speak_text: "Чистить зубы" },
    PecCard { emoji: "🚿", name: "Душ", speak_text: "Душ" },
    PecCard { emoji: "🛁", name: "Ванна", speak_text: "Ванна" },
    PecCard { emoji: "🪮", name: "Расчёска", speak_text: "Расчёска" },
];

/// Состояние раздела
struct State {
    category: Category,
    /// Полоса фразы «Я хочу...»: индексы карточек текущей категории (до 3)
    phrase: Vec<usize>,
    /// Индекс карточки, подсвеченной зелёным контуром (момент нажатия)
    highlight: Option<(usize, f64)>,
    /// Идёт ли озвучка фразы/карточки (кнопка 🔊 становится ⏹ Стоп:
    /// повторное нажатие мгновенно глушит чтение длинной фразы)
    phrase_speaking: bool,
}

/// Приложение раздела «Карточки просьб»
pub struct PecsApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    /// Сжатие карточек при клике (12 карточек + 2 служебные кнопки 🔊/🧹)
    btn_press: [f64; 14],
    last_frame_ms: f64,

    /// Запрос возврата в меню / +1 к счёту (обрабатывает внешний App)
    pub menu_requested: bool,
    pub score_bump_requested: bool,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,
}

impl PecsApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        Ok(Self {
            ctx,
            state: State {
                category: Category::Basic,
                phrase: Vec::new(),
                highlight: None,
                phrase_speaking: false,
            },
            btn_press: [0.0; 14],
            last_frame_ms: js_sys::Date::now(),
            menu_requested: false,
            score_bump_requested: false,
            show_help: false,
        })
    }

    /// Карточки текущей категории (12 штук)
    fn cards(&self) -> &'static [PecCard; 12] {
        match self.state.category {
            Category::Basic => &BASIC_CARDS,
            Category::Food => &FOOD_CARDS,
            Category::Activities => &ACTIVITIES_CARDS,
            Category::PeoplePlaces => &PEOPLE_PLACES_CARDS,
            Category::Hygiene => &HYGIENE_CARDS,
        }
    }

    // ---------- Геометрия ----------

    /// Сетка карточек 3 колонки × 4 ряда под полосой фразы (y=194..678):
    /// bw=122, bh=112, отступ 11px; x=16/149/282, y=194/315/436/557 —
    /// строго выше холмов травы и жетонной доски (y=786).
    fn card_rect(i: usize) -> (f64, f64, f64, f64) {
        let col = i % 3;
        let row = i / 3;
        let x = 16.0 + col as f64 * 133.0;
        let y = 194.0 + row as f64 * 121.0;
        (x, y, 122.0, 112.0)
    }

    /// Полоса фразы «Я хочу...» сверху (y=126..182, x=16..404)
    fn phrase_bar_rect() -> (f64, f64, f64, f64) {
        (16.0, 126.0, 388.0, 56.0)
    }

    /// Кнопка озвучки всей фразы 🔊 (справа в полосе фразы)
    fn speak_btn_rect() -> (f64, f64, f64, f64) {
        (330.0, 132.0, 34.0, 44.0)
    }

    /// Кнопка очистки фразы 🧹 (справа от 🔊)
    fn clear_btn_rect() -> (f64, f64, f64, f64) {
        (370.0, 132.0, 34.0, 44.0)
    }

    // ---------- Логика ----------

    pub fn on_mouse_down(&mut self, x: f64, y: f64) {
        // Модальное окно подсказки открыто — любое нажатие закрывает его
        if self.show_help {
            self.show_help = false;
            crate::common::stop_speech();
            return;
        }

        // Кнопка «?» — открыть подсказку
        let (hbx, hby, hbw, hbh) = help_button_rect();
        if point_in_rect(x, y, hbx, hby, hbw, hbh) {
            self.show_help = true;
            // Озвучиваем правила модального окна «Как играть?»
            crate::common::speak(
                "Это карточки просьб. Нажимай на карточку — она добавится в фразу «Я хочу...» и озвучится голосом. Кнопка 🔊 повторит всю фразу, кнопка 🧹 очистит её. Это коммуникатор для тех, кому трудно говорить.",
                true,
            );
            return;
        }

        // Кнопка «Меню»
        let (mbx, mby, mbw, mbh) = menu_button_rect();
        if point_in_rect(x, y, mbx, mby, mbw, mbh) {
            self.menu_requested = true;
            return;
        }

        // Сегментированный переключатель категорий (5 вкладок)
        for (i, cat) in [
            Category::Basic,
            Category::Food,
            Category::Activities,
            Category::PeoplePlaces,
            Category::Hygiene,
        ]
        .iter()
        .enumerate()
        {
            let (bx, by, bw, bh) = segmented_rect(i, 5);
            if point_in_rect(x, y, bx, by, bw, bh) {
                if self.state.category != *cat {
                    self.state.category = *cat;
                    // Полоса фразы очищается при смене категории
                    self.state.phrase.clear();
                    self.state.phrase_speaking = false;
                    self.state.highlight = None;
                }
                return;
            }
        }

        // Кнопка озвучки всей фразы 🔊 — тумблер: если фраза уже читается,
        // повторное нажатие мгновенно останавливает её (stop_speech)
        let (sx, sy, sw, sh) = Self::speak_btn_rect();
        if point_in_rect(x, y, sx, sy, sw, sh) {
            self.btn_press[12] = 1.0;
            if self.state.phrase_speaking {
                crate::common::stop_speech();
                self.state.phrase_speaking = false;
            } else {
                self.speak_phrase();
            }
            return;
        }

        // Кнопка очистки фразы 🧹
        let (cx2, cy2, cw2, ch2) = Self::clear_btn_rect();
        if point_in_rect(x, y, cx2, cy2, cw2, ch2) {
            self.btn_press[13] = 1.0;
            self.state.phrase.clear();
            self.state.phrase_speaking = false;
            self.state.highlight = None;
            return;
        }

        // Карточки просьб: нажатие добавляет в полосу фразы и озвучивается
        for i in 0..12 {
            let (bx, by, bw, bh) = Self::card_rect(i);
            if point_in_rect(x, y, bx, by, bw, bh) {
                self.btn_press[i] = 1.0;
                self.press_card(i);
                return;
            }
        }
    }

    /// Нажатие карточки: зелёная подсветка, добавление в полосу фразы
    /// (до 3 последних) и ВСЕГДА озвучка голосом (коммуникатор — независимо
    /// от настройки звука в играх).
    fn press_card(&mut self, idx: usize) {
        let card = self.cards()[idx];
        // Подсветка зелёным контуром на 0.8 сек
        self.state.highlight = Some((idx, js_sys::Date::now()));
        // Добавляем в полосу фразы: до 3 последних (старые вытесняются)
        self.state.phrase.push(idx);
        if self.state.phrase.len() > 3 {
            self.state.phrase.remove(0);
        }
        // Коммуникатор: озвучка ВСЕГДА, независимо от настройки звука
        crate::common::speak(card.speak_text, true);
        self.state.phrase_speaking = true;
    }

    /// Озвучка всей фразы «Я хочу ...» (кнопка 🔊) — всегда озвучивает.
    /// Флаг phrase_speaking: повторное нажатие по кнопке глушит фразу.
    fn speak_phrase(&mut self) {
        if self.state.phrase.is_empty() {
            crate::common::speak("Нажми на карточку", true);
            self.state.phrase_speaking = true;
            return;
        }
        let cards = self.cards();
        let mut text = String::from("Я хочу ");
        for (i, &idx) in self.state.phrase.iter().enumerate() {
            if i > 0 {
                text.push_str(", ");
            }
            text.push_str(cards[idx].speak_text);
        }
        crate::common::speak(&text, true);
        self.state.phrase_speaking = true;
    }

    pub fn on_mouse_move(&mut self, _x: f64, _y: f64) {}
    pub fn on_mouse_up(&mut self) {}

    /// Кадр: анимации + отрисовка
    pub fn tick_with(&mut self, shared: &mut crate::SharedRef) {
        let now_ms = js_sys::Date::now();
        let dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);
        self.last_frame_ms = now_ms;

        // Сжатие кнопок
        for press in self.btn_press.iter_mut() {
            if *press > 0.01 {
                *press *= (-8.0 * dt).exp();
            } else {
                *press = 0.0;
            }
        }

        // Зелёная подсветка карточки гаснет через 0.8 сек
        if let Some((_, t0)) = self.state.highlight {
            if now_ms - t0 >= 800.0 {
                self.state.highlight = None;
            }
        }

        self.draw_with(shared);
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();
        // Фон — динамический цвет неба по погоде + мягкие холмы травы
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        crate::common::draw_grass_hills(&ctx);

        // Верхний UI: App Bar + сегментированный переключатель категорий
        self.draw_top_ui();

        // Полоса фразы «Я хочу...»
        self.draw_phrase_bar();

        // Сетка карточек 3×4
        self.draw_cards();

        // Бейдж общего счёта звёзд
        crate::menu::draw_score_badge(shared);

        // Кнопка подсказки «?» рядом с «🏠» (единый App Bar)
        draw_help_button(&ctx);

        // Модальное окно подсказки — поверх всех элементов экрана
        if self.show_help {
            draw_help_modal(
                &ctx,
                "Как играть?",
                "Это карточки просьб. Нажимай на карточку — она добавится в фразу «Я хочу...» и озвучится голосом. Кнопка 🔊 повторит всю фразу, кнопка 🧹 очистит её. Это коммуникатор для тех, кому трудно говорить.",
            );
        }
    }

    /// Верхний UI: кнопка «🏠», заголовок и сегментированный переключатель
    /// категорий просьб (единый контрол на линии y=74..116)
    fn draw_top_ui(&mut self) {
        let ctx = self.ctx.clone();

        // Кнопка «🏠» — единый App Bar (тактильная, без серой рамки)
        let (bx, by, bw, bh) = menu_button_rect();
        draw_tactile_card(&ctx, bx, by, bw, bh, 12.0, "#ffffff", "#cfd8dc");
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 20px Arial");
        let label = "🏠";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 7.0);

        // Заголовок раздела, центрированный в области x=68..304 App Bar
        draw_app_bar_title(&ctx, "Карточки просьб");

        // Сегментированный переключатель категорий (5 вкладок)
        {
            let labels = ["Базовые", "Еда", "Занятия", "Люди и места", "Гигиена"];
            let active = match self.state.category {
                Category::Basic => 0,
                Category::Food => 1,
                Category::Activities => 2,
                Category::PeoplePlaces => 3,
                Category::Hygiene => 4,
            };
            draw_segmented_control(&ctx, &labels, active);
        }
    }

    /// Полоса фразы «Я хочу...» (y=126..182): тактильная карточка-строка с
    /// добавленными карточками (до 3), кнопка озвучки 🔊 и очистки 🧹
    fn draw_phrase_bar(&mut self) {
        let ctx = self.ctx.clone();
        let (bx, by, bw, bh) = Self::phrase_bar_rect();
        draw_tactile_card(&ctx, bx, by, bw, bh, 14.0, "#ffffff", "#cfd8dc");

        // Подпись «Я хочу...» слева
        ctx.set_fill_style_str("#546e7a");
        ctx.set_font("bold 15px Arial");
        let _ = ctx.fill_text("Я хочу...", bx + 12.0, by + bh / 2.0 + 6.0);

        // Добавленные карточки: эмодзи + подпись в мини-чипах после подписи
        let cards = self.cards();
        let mut chip_x = bx + 92.0;
        for &idx in self.state.phrase.iter() {
            let card = cards[idx];
            // Чип: эмодзи + текст
            ctx.set_font(&format!("16px {}", EMOJI_FONT));
            let ew = text_width(&ctx, card.emoji);
            ctx.set_fill_style_str("#263238");
            ctx.set_font("bold 14px Arial");
            let nw = text_width(&ctx, card.name);
            let chip_w = ew + nw + 18.0;
            if chip_x + chip_w > bx + bw - 76.0 {
                break; // не влезает — пропускаем (кнопки справа)
            }
            ctx.begin_path();
            round_rect(&ctx, chip_x, by + 12.0, chip_w, bh - 24.0, 10.0);
            ctx.set_fill_style_str("#e8f5e9");
            ctx.fill();
            ctx.set_stroke_style_str("#66bb6a");
            ctx.set_line_width(2.0);
            ctx.stroke();
            ctx.set_font(&format!("16px {}", EMOJI_FONT));
            let _ = ctx.fill_text(card.emoji, chip_x + 8.0, by + bh / 2.0 + 6.0);
            ctx.set_fill_style_str("#2e7d32");
            ctx.set_font("bold 14px Arial");
            let _ = ctx.fill_text(card.name, chip_x + ew + 12.0, by + bh / 2.0 + 5.0);
            chip_x += chip_w + 8.0;
        }

        // Кнопка озвучки 🔊 (справа в полосе)
        let (sx, sy, sw, sh) = Self::speak_btn_rect();
        let press = self.btn_press[12];
        ctx.save();
        let _ = ctx.translate(sx + sw / 2.0, sy + sh / 2.0);
        let _ = ctx.scale(1.0 - press * 0.12, 1.0 - press * 0.12);
        ctx.begin_path();
        round_rect(&ctx, -sw / 2.0, -sh / 2.0, sw, sh, 10.0);
        ctx.set_fill_style_str("#e3f2fd");
        ctx.fill();
        ctx.set_stroke_style_str("#1976d2");
        ctx.set_line_width(2.0);
        ctx.stroke();
        ctx.set_font(&format!("18px {}", EMOJI_FONT));
        let _ = ctx.fill_text(if self.state.phrase_speaking { "⏹" } else { "🔊" }, -10.0, 7.0);
        ctx.restore();

        // Кнопка очистки 🧹
        let (cx2, cy2, cw2, ch2) = Self::clear_btn_rect();
        let press = self.btn_press[13];
        ctx.save();
        let _ = ctx.translate(cx2 + cw2 / 2.0, cy2 + ch2 / 2.0);
        let _ = ctx.scale(1.0 - press * 0.12, 1.0 - press * 0.12);
        ctx.begin_path();
        round_rect(&ctx, -cw2 / 2.0, -ch2 / 2.0, cw2, ch2, 10.0);
        ctx.set_fill_style_str("#fce4ec");
        ctx.fill();
        ctx.set_stroke_style_str("#c2185b");
        ctx.set_line_width(2.0);
        ctx.stroke();
        ctx.set_font(&format!("18px {}", EMOJI_FONT));
        let _ = ctx.fill_text("🧹", -10.0, 7.0);
        ctx.restore();
    }

    /// Сетка карточек просьб 3×4: крупные тактильные карточки с цветным
    /// эмодзи сверху и подписью через draw_wrapped_text; нажатая/подсвеченная
    /// — зелёный контур
    fn draw_cards(&mut self) {
        let ctx = self.ctx.clone();
        let cards = self.cards();
        for i in 0..12 {
            let (bx, by, bw, bh) = Self::card_rect(i);
            let card = cards[i];
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.08;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            // Тактильная карточка (мягкий бортик-тень)
            draw_tactile_card(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0, "#ffffff", "#cfd8dc");
            // Зелёный контур: нажатая карточка или подсветка момента нажатия
            let is_highlight = self.state.highlight.map(|(h, _)| h == i).unwrap_or(false);
            if is_highlight || press > 0.3 {
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0);
                ctx.set_stroke_style_str("#43a047");
                ctx.set_line_width(3.5);
                ctx.stroke();
            }
            // Цветной эмодзи сверху крупно (34px), отрисовка по центру карточки
            ctx.set_font(&format!("34px {}", EMOJI_FONT));
            let ew = text_width(&ctx, card.emoji);
            let _ = ctx.fill_text(card.emoji, -ew / 2.0, -bh / 2.0 + 46.0);
            // Подпись через draw_wrapped_text (bold 12px Arial) — длинные
            // подписи («Хочу кушать», «Люди и места») переносятся аккуратно
            ctx.set_fill_style_str("#263238");
            ctx.set_font("bold 12px Arial");
            draw_wrapped_text(&ctx, card.name, 0.0, -bh / 2.0 + 74.0, bw - 16.0, 15.0);
            ctx.restore();
        }
    }

    /// Отладочная информация для автотестов
    pub fn debug_info(&self) -> String {
        format!(
            "category={:?}|phrase={:?}|highlight={}",
            self.state.category,
            self.state.phrase,
            self.state.highlight.map(|(h, _)| h).unwrap_or(255)
        )
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}