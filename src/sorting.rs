//! Раздел «Сортировка по категориям» (§8 ROADMAP).
//! Ребёнок раскладывает предметы (эмодзи + подпись) по корзинам:
//! перетаскиванием или тапом («тап по карточке → тап по корзине»).
//! Спокойная подача для детей с РАС: без негатива при ошибке, после 2 ошибок
//! подряд нужная корзина мягко подсвечивается зелёным; после верного ответа —
//! «Отлично! ⭐», +1 звезда и автопереход через 1.0 секунду.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Цветные эмодзи-шрифты: Windows — Segoe UI Emoji, macOS/iOS — Apple Color
/// Emoji, Android/Linux — Noto Color Emoji, в конце Arial как запасной.
/// Без них эмодзи рисуются чёрно-белыми контурами.
const EMOJI_FONT: &str = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial";

/// Уровень сложности: 2 или 3 корзины
#[derive(Clone, Copy, PartialEq, Debug)]
enum Level {
    Two,   // «2 корзины»: пары категорий (Фрукты/Овощи и т.д.)
    Three, // «3 корзины»: тройки категорий (Еда/Одежда/Транспорт и т.д.)
}

impl Level {
    fn label(&self) -> &'static str {
        match self {
            Level::Two => "2 корзины",
            Level::Three => "3 корзины",
        }
    }
}

/// Категория-корзина: название, символ-иконка (эмодзи), пастельные цвета
struct Category {
    name: &'static str,
    icon: &'static str,
    bg: &'static str,
    shadow: &'static str,
}

/// Предмет: эмодзи + подпись словом снизу.
/// `cat` — индекс категории ВНУТРИ группы предметов (0..2 или 0..3).
struct Item {
    emoji: &'static str,
    name: &'static str,
    cat: usize,
}

/// Группа сортировки: набор корзин + предметы, принадлежащие ЭТИМ корзинам.
/// Загадываемый предмет всегда берётся из категорий выбранной группы —
/// предмет и корзины никогда не противоречат друг другу (никакого «Молочка»
/// при корзинах «Фрукты/Овощи»).
struct Group {
    cats: &'static [Category],
    items: &'static [Item],
}

/// Группы для режима «2 корзины»: 4 пары категорий.
const GROUPS_2: [Group; 4] = [
    // Фрукты / Овощи — только фрукты и ягоды, только овощи
    Group {
        cats: &[
            Category { name: "Фрукты", icon: "🍎", bg: "#ffebee", shadow: "#ef9a9a" },
            Category { name: "Овощи", icon: "🥕", bg: "#e8f5e9", shadow: "#a5d6a7" },
        ],
        items: &[
            Item { emoji: "🍎", name: "Яблоко", cat: 0 },
            Item { emoji: "🍌", name: "Банан", cat: 0 },
            Item { emoji: "🍊", name: "Апельсин", cat: 0 },
            Item { emoji: "🍓", name: "Клубника", cat: 0 },
            Item { emoji: "🍇", name: "Виноград", cat: 0 },
            Item { emoji: "🥕", name: "Морковка", cat: 1 },
            Item { emoji: "🥒", name: "Огурец", cat: 1 },
            Item { emoji: "🍅", name: "Помидор", cat: 1 },
            Item { emoji: "🥔", name: "Картошка", cat: 1 },
            Item { emoji: "🌽", name: "Кукуруза", cat: 1 },
        ],
    },
    // Животные / Транспорт
    Group {
        cats: &[
            Category { name: "Животные", icon: "🐾", bg: "#fff3e0", shadow: "#ffcc80" },
            Category { name: "Транспорт", icon: "🚗", bg: "#e3f2fd", shadow: "#90caf9" },
        ],
        items: &[
            Item { emoji: "🐶", name: "Собака", cat: 0 },
            Item { emoji: "🐱", name: "Кошка", cat: 0 },
            Item { emoji: "🐰", name: "Зайчик", cat: 0 },
            Item { emoji: "🐻", name: "Медвежонок", cat: 0 },
            Item { emoji: "🦊", name: "Лисичка", cat: 0 },
            Item { emoji: "🚗", name: "Машинка", cat: 1 },
            Item { emoji: "🚌", name: "Автобус", cat: 1 },
            Item { emoji: "✈️", name: "Самолёт", cat: 1 },
            Item { emoji: "🚂", name: "Паровозик", cat: 1 },
            Item { emoji: "🚲", name: "Велосипед", cat: 1 },
        ],
    },
    // Одежда / Еда — «Молочко», «Хлеб», «Суп», «Печенье» строго в «Еде»
    Group {
        cats: &[
            Category { name: "Одежда", icon: "👕", bg: "#fce4ec", shadow: "#f48fb1" },
            Category { name: "Еда", icon: "🍽️", bg: "#fff8e1", shadow: "#ffe082" },
        ],
        items: &[
            Item { emoji: "👕", name: "Футболка", cat: 0 },
            Item { emoji: "🧢", name: "Кепка", cat: 0 },
            Item { emoji: "👟", name: "Ботинки", cat: 0 },
            Item { emoji: "🧤", name: "Варежки", cat: 0 },
            Item { emoji: "🍲", name: "Суп", cat: 1 },
            Item { emoji: "🍞", name: "Хлеб", cat: 1 },
            Item { emoji: "🥛", name: "Молочко", cat: 1 },
            Item { emoji: "🍪", name: "Печенье", cat: 1 },
        ],
    },
    // Игрушки / Посуда
    Group {
        cats: &[
            Category { name: "Игрушки", icon: "🧸", bg: "#ede7f6", shadow: "#b39ddb" },
            Category { name: "Посуда", icon: "🥄", bg: "#e0f2f1", shadow: "#80cbc4" },
        ],
        items: &[
            Item { emoji: "🧸", name: "Мишка", cat: 0 },
            Item { emoji: "⚽", name: "Мячик", cat: 0 },
            Item { emoji: "🪀", name: "Йо-йо", cat: 0 },
            Item { emoji: "🎲", name: "Кубики", cat: 0 },
            Item { emoji: "🥄", name: "Ложечка", cat: 1 },
            Item { emoji: "🍽️", name: "Тарелка", cat: 1 },
            Item { emoji: "🥣", name: "Мисочка", cat: 1 },
            Item { emoji: "🍵", name: "Чашка", cat: 1 },
        ],
    },
];

/// Группы для режима «3 корзины»: 2 тройки категорий.
const GROUPS_3: [Group; 2] = [
    // Еда / Одежда / Транспорт — «Хлеб» и «Сырок» строго в «Еде»
    Group {
        cats: &[
            Category { name: "Еда", icon: "🍎", bg: "#fff8e1", shadow: "#ffe082" },
            Category { name: "Одежда", icon: "👕", bg: "#fce4ec", shadow: "#f48fb1" },
            Category { name: "Транспорт", icon: "🚗", bg: "#e3f2fd", shadow: "#90caf9" },
        ],
        items: &[
            Item { emoji: "🍎", name: "Яблоко", cat: 0 },
            Item { emoji: "🍌", name: "Банан", cat: 0 },
            Item { emoji: "🍞", name: "Хлеб", cat: 0 },
            Item { emoji: "🧀", name: "Сырок", cat: 0 },
            Item { emoji: "👕", name: "Футболка", cat: 1 },
            Item { emoji: "🧣", name: "Шарфик", cat: 1 },
            Item { emoji: "👟", name: "Ботинки", cat: 1 },
            Item { emoji: "🧢", name: "Кепка", cat: 1 },
            Item { emoji: "🚗", name: "Машинка", cat: 2 },
            Item { emoji: "✈️", name: "Самолёт", cat: 2 },
            Item { emoji: "🚲", name: "Велосипед", cat: 2 },
            Item { emoji: "🚀", name: "Ракета", cat: 2 },
        ],
    },
    // Животные / Растения / Игрушки
    Group {
        cats: &[
            Category { name: "Животные", icon: "🐾", bg: "#fff3e0", shadow: "#ffcc80" },
            Category { name: "Растения", icon: "🌿", bg: "#e8f5e9", shadow: "#a5d6a7" },
            Category { name: "Игрушки", icon: "🧸", bg: "#ede7f6", shadow: "#b39ddb" },
        ],
        items: &[
            Item { emoji: "🐶", name: "Собака", cat: 0 },
            Item { emoji: "🐱", name: "Кошка", cat: 0 },
            Item { emoji: "🦁", name: "Львёнок", cat: 0 },
            Item { emoji: "🐢", name: "Черепаха", cat: 0 },
            Item { emoji: "🌲", name: "Ёлочка", cat: 1 },
            Item { emoji: "🌸", name: "Цветочек", cat: 1 },
            Item { emoji: "🍀", name: "Травинка", cat: 1 },
            Item { emoji: "🌵", name: "Кактус", cat: 1 },
            Item { emoji: "🧸", name: "Мишка", cat: 2 },
            Item { emoji: "⚽", name: "Мячик", cat: 2 },
            Item { emoji: "🪁", name: "Воздушный змей", cat: 2 },
            Item { emoji: "🎈", name: "Шарик", cat: 2 },
        ],
    },
];

/// Группы категорий для текущего уровня
fn groups_for(level: Level) -> &'static [Group] {
    match level {
        Level::Two => &GROUPS_2,
        Level::Three => &GROUPS_3,
    }
}

/// Shuffle Bag для индексов групп: колода 0..len перемешивается алгоритмом
/// Фишера-Йетса; верхний элемент не совпадает с прошлой группой — группы
/// чередуются без повторов подряд.
fn draw_group(group_deck: &mut Vec<usize>, rng: &mut Rng, len: usize, last: Option<usize>) -> usize {
    if group_deck.is_empty() {
        *group_deck = (0..len).collect();
        for i in (1..len).rev() {
            let j = (rng.next_u32() % (i as u32 + 1)) as usize;
            group_deck.swap(i, j);
        }
        if len > 1 {
            if let Some(l) = last {
                if *group_deck.last().unwrap() == l {
                    group_deck.swap(0, len - 1);
                }
            }
        }
    }
    group_deck.pop().unwrap_or(0)
}

/// Shuffle Bag для индексов предметов текущей группы: колода 0..len;
/// предмет не совпадает с названием прошлого раунда (иначе добираем следующий
/// из колоды — в каждой группе больше одного предмета, так что выбор всегда
/// есть). Предметы чередуются без повторов подряд.
fn draw_item(items: &[Item], item_deck: &mut Vec<usize>, rng: &mut Rng, last_name: Option<&'static str>) -> usize {
    let len = items.len();
    if item_deck.is_empty() {
        *item_deck = (0..len).collect();
        for i in (1..len).rev() {
            let j = (rng.next_u32() % (i as u32 + 1)) as usize;
            item_deck.swap(i, j);
        }
    }
    // Вытаскиваем верхний элемент; если он относится к чужой группе
    // (индекс >= len) — отбрасываем и берём следующий из колоды.
    let mut idx = item_deck.pop().unwrap_or(0);
    let mut guard = 0;
    while idx >= len && !item_deck.is_empty() && guard < len {
        idx = item_deck.pop().unwrap_or(idx);
        guard += 1;
    }
    if idx >= len {
        // Колода пуста и все элементы чужие — пересобираем для этой группы
        *item_deck = (0..len).collect();
        for i in (1..len).rev() {
            let j = (rng.next_u32() % (i as u32 + 1)) as usize;
            item_deck.swap(i, j);
        }
        idx = item_deck.pop().unwrap_or(0);
    }
    if let Some(name) = last_name {
        let mut guard = 0;
        while items[idx].name == name && !item_deck.is_empty() && guard < len {
            idx = item_deck.pop().unwrap_or(idx);
            guard += 1;
        }
    }
    idx
}

/// Состояние раздела
struct State {
    level: Level,
    /// Индекс активной группы категорий (пары/тройки) в groups_for(level)
    group_idx: usize,
    /// Индекс предмета-задания внутри items выбранной группы
    task_idx: usize,
    message: Option<String>,
    msg_until: Option<f64>,
    wrong_streak: u32,
    hint_active: bool,
    score: u32,
    /// Колода (Shuffle Bag) индексов групп — без повторов подряд
    group_deck: Vec<usize>,
    last_group: Option<usize>,
    /// Колода (Shuffle Bag) индексов предметов текущей группы.
    /// Индексы ВЛОЖЕНЫ в индекс группы (group_idx * 100 + item_idx), поэтому
    /// при смене группы старая колода никогда не выдаст предмет чужой группы.
    item_deck: Vec<usize>,
    /// Название последнего предмета — не повторяется подряд при смене группы
    last_item_name: Option<&'static str>,
}

/// Приложение раздела «Сортировка»
pub struct SortingApp {
    ctx: CanvasRenderingContext2d,
    state: State,
    rng: Rng,
    btn_press: [f64; 3],
    last_frame_ms: f64,
    /// Перетаскиваемая карточка предмета (true — палец/мышца на ней)
    dragging: bool,
    drag_x: f64,
    drag_y: f64,
    /// Карточка, выбранная тапом (сценарий «тап по карточке → тап по корзине»)
    selected: bool,
    /// Пауза показа результата после верного ответа (1.0 сек):
    /// корзина подсвечена зелёным, автопереход к следующему предмету
    next_round_at: Option<f64>,
    pub score_bump_requested: bool,
    pub menu_requested: bool,
    #[allow(dead_code)]
    pub goto_section: Option<usize>,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,
}

impl SortingApp {
    pub fn new(ctx: CanvasRenderingContext2d) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            state: State {
                level: Level::Two,
                group_idx: 0,
                task_idx: 0,
                message: None,
                msg_until: None,
                wrong_streak: 0,
                hint_active: false,
                score: 0,
                group_deck: Vec::new(),
                last_group: None,
                item_deck: Vec::new(),
                last_item_name: None,
            },
            rng: Rng((js_sys::Date::now() as u32).max(1)),
            btn_press: [0.0; 3],
            last_frame_ms: js_sys::Date::now(),
            dragging: false,
            drag_x: 0.0,
            drag_y: 0.0,
            selected: false,
            next_round_at: None,
            score_bump_requested: false,
            menu_requested: false,
            goto_section: None,
            show_help: false,
        };
        app.new_round();
        Ok(app)
    }

    /// Активная группа (её корзины и её предметы) для текущего раунда
    fn cur_group(&self) -> &'static Group {
        &groups_for(self.state.level)[self.state.group_idx]
    }

    /// Новый раунд: сначала выбираем группу категорий (Shuffle Bag, без
    /// повторов подряд), затем предмет ТОЛЬКО из предметов этой группы
    /// (Shuffle Bag + история названий — без повторов подряд).
    fn new_round(&mut self) {
        self.state.message = None;
        self.state.msg_until = None;
        self.state.hint_active = false;
        self.dragging = false;
        self.selected = false;
        self.next_round_at = None;
        let groups = groups_for(self.state.level);
        self.state.group_idx = draw_group(
            &mut self.state.group_deck,
            &mut self.rng,
            groups.len(),
            self.state.last_group,
        );
        self.state.last_group = Some(self.state.group_idx);
        let items = self.cur_group().items;
        // Индекс предмета «вложен» в индекс группы — предмет всегда из активной
        // группы, даже если колода предметов осталась от прошлой группы.
        let raw_idx = draw_item(
            items,
            &mut self.state.item_deck,
            &mut self.rng,
            self.state.last_item_name,
        );
        self.state.task_idx = raw_idx % items.len().max(1);
        self.state.last_item_name = Some(items[self.state.task_idx].name);
        // Озвучка задания: название предмета (один раз на раунд)
        crate::common::speak(
            &format!("Куда положить: {}?", items[self.state.task_idx].name),
            Self::sound_on(),
        );
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Правильная категория текущего предмета (индекс в корзинках группы)
    fn correct_cat(&self) -> usize {
        self.cur_group().items[self.state.task_idx].cat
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
        // Пауза показа результата: корзина подсвечена зелёным 1 секунду,
        // затем новый предмет (карточки заблокированы от повторного нажатия)
        self.next_round_at = Some(js_sys::Date::now() + 1000.0);
    }

    fn on_wrong(&mut self) {
        // Безошибочное обучение: после 2 ошибок — мягкая подсветка корзины
        self.state.wrong_streak += 1;
        if self.state.wrong_streak >= 2 {
            self.state.hint_active = true;
            self.set_message("Смотри на зелёную корзину!");
            crate::common::speak("Смотри на зелёную подсказку", Self::sound_on());
        } else {
            self.set_message("Попробуй ещё раз!");
            crate::common::speak("Попробуй ещё раз", Self::sound_on());
        }
    }

    /// Проверка: предмет отнесён в категорию idx
    fn check_cat(&mut self, idx: usize) {
        if idx == self.correct_cat() {
            self.on_success();
        } else {
            self.on_wrong();
        }
    }

    // ---------- Геометрия ----------

    /// Прямоугольник «стеклянной» карточки предмета (крупный эмодзи + подпись)
    fn task_card_rect() -> (f64, f64, f64, f64) {
        (110.0, 170.0, 200.0, 200.0)
    }

    /// Прямоугольники корзин-плашек внизу (выше линии травы y=620).
    /// 2 корзины: bw=180, gap=28; 3 корзины: bw=116, gap=20.
    fn basket_rect(&self, i: usize) -> (f64, f64, f64, f64) {
        let count = self.cur_group().cats.len();
        let bw = if count == 2 { 180.0 } else { 116.0 };
        let gap = if count == 2 { 28.0 } else { 20.0 };
        let total = bw * count as f64 + gap * (count as f64 - 1.0);
        let start_x = (CANVAS_W - total) / 2.0;
        (start_x + i as f64 * (bw + gap), 500.0, bw, 100.0)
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
        self.draw_level_switcher();
        self.draw_task();
        self.draw_baskets();
        // Жетонная доска «5 шагов до награды» — нижняя полоса экрана
        let ctx = self.ctx.clone();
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
                "Перетаскивай предмет в нужную корзину или нажимай на предмет, а потом на корзину. Если ошибёшься — ничего страшного, правильная корзина подсветится сама. Кнопка «?» напомнит правила.",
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
    /// по центру между кнопкой «🏠» и бейджем звёзд
    fn draw_header(&mut self) {
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 21px Arial");
        let title = "Сортировка";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);
    }

    /// Переключатель уровней — единый сегментированный контрол
    fn draw_level_switcher(&mut self) {
        let ctx = self.ctx.clone();
        let labels = [Level::Two.label(), Level::Three.label()];
        let active = match self.state.level {
            Level::Two => 0,
            Level::Three => 1,
        };
        draw_segmented_control(&ctx, &labels, active);
    }

    /// Задание: крупная «стеклянная» карточка предмета (эмодзи + подпись).
    /// При перетаскивании карточка «в руке» рисуется поверх всего.
    fn draw_task(&mut self) {
        let ctx = self.ctx.clone();
        let item = &self.cur_group().items[self.state.task_idx];

        // Вопрос сверху
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 18px Arial");
        let q = "Куда положить предмет?";
        let qw = text_width(&ctx, q);
        let _ = ctx.fill_text(q, (CANVAS_W - qw) / 2.0, 150.0);

        // На месте карточки рисуем «призрак» (полупрозрачный контур),
        // если предмет сейчас в руке — иначе саму карточку
        let (cx, cy, cw, ch) = Self::task_card_rect();
        if self.dragging {
            ctx.save();
            ctx.set_global_alpha(0.35);
            ctx.begin_path();
            round_rect(&ctx, cx, cy + 4.0, cw, ch, 20.0);
            ctx.set_fill_style_str("rgba(176, 190, 197, 0.45)");
            ctx.fill();
            ctx.begin_path();
            round_rect(&ctx, cx, cy, cw, ch, 20.0);
            ctx.set_fill_style_str("rgba(255, 255, 255, 0.85)");
            ctx.fill();
            ctx.restore();
        } else {
            // «Стеклянная» карточка: мягкая тень +4px и полупрозрачный белый фон
            ctx.begin_path();
            round_rect(&ctx, cx, cy + 4.0, cw, ch, 20.0);
            ctx.set_fill_style_str("rgba(176, 190, 197, 0.45)");
            ctx.fill();
            ctx.begin_path();
            round_rect(&ctx, cx, cy, cw, ch, 20.0);
            ctx.set_fill_style_str(if self.selected { "rgba(255, 249, 196, 0.9)" } else { "rgba(255, 255, 255, 0.85)" });
            ctx.fill();
            ctx.set_stroke_style_str("rgba(255, 255, 255, 0.95)");
            ctx.set_line_width(2.0);
            ctx.stroke();
            // Крупный эмодзи предмета по центру — цветным эмодзи-шрифтом
            ctx.set_font(&format!("84px {}", EMOJI_FONT));
            let tw = text_width(&ctx, item.emoji);
            let _ = ctx.fill_text(item.emoji, cx + (cw - tw) / 2.0, cy + ch / 2.0 + 16.0);
            // Подпись словом снизу
            ctx.set_fill_style_str("#37474f");
            ctx.set_font("bold 18px Arial");
            let nw = text_width(&ctx, item.name);
            let _ = ctx.fill_text(item.name, cx + (cw - nw) / 2.0, cy + ch - 16.0);
        }

        // Перетаскиваемая карточка «в руке» — поверх всего
        if self.dragging {
            ctx.save();
            let _ = ctx.translate(self.drag_x, self.drag_y);
            // Мягкая тень под «рукой»
            ctx.set_global_alpha(0.25);
            ctx.begin_path();
            round_rect(&ctx, -70.0 + 3.0, -70.0 + 5.0, 140.0, 140.0, 18.0);
            ctx.set_fill_style_str("#000000");
            ctx.fill();
            ctx.restore();
            ctx.save();
            let _ = ctx.translate(self.drag_x, self.drag_y);
            ctx.begin_path();
            round_rect(&ctx, -70.0, -70.0, 140.0, 140.0, 18.0);
            ctx.set_fill_style_str("rgba(255, 255, 255, 0.95)");
            ctx.fill();
            ctx.set_stroke_style_str("#66bb6a");
            ctx.set_line_width(3.0);
            ctx.stroke();
            // Эмодзи в руке — цветным эмодзи-шрифтом
            ctx.set_font(&format!("72px {}", EMOJI_FONT));
            let tw = text_width(&ctx, item.emoji);
            let _ = ctx.fill_text(item.emoji, -tw / 2.0, 14.0);
            ctx.restore();
        }
    }

    /// Корзины-плашки внизу (выше линии травы): символ-иконка + название.
    /// Рисуются СТРОГО корзины активной группы — предмет всегда из этих корзин.
    /// Подсветки: hint_active — нужная корзина пульсирует зелёным;
    /// во время паузы после верного ответа — правильная корзина зелёная.
    fn draw_baskets(&mut self) {
        let ctx = self.ctx.clone();
        let cats = self.cur_group().cats;
        let count = cats.len();
        let correct = self.correct_cat();
        for i in 0..count {
            let cat = &cats[i];
            let (bx, by, bw, bh) = self.basket_rect(i);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.08;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            // Тактильная пастельная корзина без серой рамки
            draw_tactile_card(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 16.0, cat.bg, cat.shadow);
            // Зелёная рамка: подсказка после 2 ошибок ИЛИ пауза верного ответа
            let is_hint = self.state.hint_active && i == correct;
            let is_pause_correct = self.next_round_at.is_some() && i == correct;
            if is_hint || is_pause_correct {
                let pulse = if is_hint {
                    0.7 + 0.3 * ((js_sys::Date::now() / 450.0) % std::f64::consts::PI).sin()
                } else {
                    1.0
                };
                ctx.save();
                ctx.set_global_alpha(pulse);
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 16.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.stroke();
                ctx.restore();
            }
            // Символ-иконка категории (крупно, цветной эмодзи-шрифт) + название
            ctx.set_font(&format!("34px {}", EMOJI_FONT));
            let iw = text_width(&ctx, cat.icon);
            let _ = ctx.fill_text(cat.icon, -iw / 2.0, -6.0);
            // Название — умный перенос, не вылезает за корзину
            ctx.set_fill_style_str("#37474f");
            ctx.set_font("bold 15px Arial");
            draw_wrapped_text(&ctx, cat.name, 0.0, bh / 2.0 - 20.0, bw - 16.0, 16.0);
            ctx.restore();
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
                "Перетаскивай предмет в нужную корзину или нажимай на предмет, а потом на корзину. Если ошибёшься — ничего страшного, правильная корзина подсветится сама. Кнопка «?» напомнит правила.",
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

        // Переключатель уровней (единый сегментированный контрол)
        for (i, lv) in [Level::Two, Level::Three].iter().enumerate() {
            let (bx, by, bw, bh) = segmented_rect(i, 2);
            if point_in_rect(x, y, bx, by, bw, bh) {
                if self.state.level != *lv {
                    self.state.level = *lv;
                    self.state.wrong_streak = 0;
                    self.state.hint_active = false;
                    self.dragging = false;
                    self.selected = false;
                    self.next_round_at = None;
                    // Колоды принадлежат предыдущему уровню — очищаем
                    self.state.group_deck.clear();
                    self.state.item_deck.clear();
                    self.new_round();
                }
                return;
            }
        }

        // Пауза показа результата: всё заблокировано от повторного нажатия
        if self.next_round_at.is_some() {
            return;
        }

        // Карточка предмета: начало перетаскивания или выбор тапом
        let (cx, cy, cw, ch) = Self::task_card_rect();
        if point_in_rect(x, y, cx, cy, cw, ch) {
            self.dragging = true;
            self.drag_x = x;
            self.drag_y = y;
            return;
        }

        // Тап по корзине: если карточка выбрана тапом — проверяем категорию
        if self.selected {
            let count = self.cur_group().cats.len();
            for i in 0..count {
                let (bx, by, bw, bh) = self.basket_rect(i);
                if point_in_rect(x, y, bx, by, bw, bh) {
                    self.btn_press[i] = 1.0;
                    self.selected = false;
                    self.check_cat(i);
                    return;
                }
            }
        }
    }

    pub fn on_mouse_move(&mut self, x: f64, y: f64) {
        if self.dragging {
            self.drag_x = x;
            self.drag_y = y;
        }
    }

    pub fn on_mouse_up(&mut self) {
        // Пауза показа результата: перетаскивание заблокировано
        if self.next_round_at.is_some() {
            return;
        }
        if !self.dragging {
            return;
        }
        self.dragging = false;

        let (cx, cy, cw, ch) = Self::task_card_rect();
        // Отпущена на корзине? Проверяем категорию
        let count = self.cur_group().cats.len();
        for i in 0..count {
            let (bx, by, bw, bh) = self.basket_rect(i);
            if point_in_rect(self.drag_x, self.drag_y, bx, by, bw, bh) {
                self.btn_press[i] = 1.0;
                self.check_cat(i);
                return;
            }
        }
        // Отпущена мимо корзины: если это был короткий тап (карточка на месте) —
        // выделяем её для сценария «тап по карточке → тап по корзине»
        if point_in_rect(self.drag_x, self.drag_y, cx, cy, cw, ch) {
            self.selected = true;
        } else {
            self.selected = false;
        }
    }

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

        // Пауза показа результата истекла — новый предмет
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
            "level={:?}|group={}|score={}|task={}|msg={}",
            self.state.level,
            self.state.group_idx,
            self.state.score,
            self.state.task_idx,
            self.state.message.as_deref().unwrap_or("-")
        )
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}