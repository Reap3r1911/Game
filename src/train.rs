//! Мини-игра «Весёлый паровозик»: обучение сложению и вычитанию (до 5 и до 10).
//! Поезд с пассажирским вагоном-окошками (ten-frame): зверьки садятся/выходят,
//! ребёнок выбирает ответ из трёх кнопок. Безошибочная подача: правильная кнопка
//! мягко подсвечена, при верном ответе — пара, колёса, поезд уезжает, новый состав.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

/// Режим игры: сложение («Посадка») или вычитание («Высадка»)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrainMode {
    Add, // A + B = ? (A в вагоне 1..4, B на перроне 1..4, A+B <= 5)
    Sub, // A - B = ? (A в вагоне 2..5, B выходит на перрон)
    /// Сравнение чисел: два вагончика с пассажирами, выбрать знак >, = или <
    Compare,
}

/// Один зверёк-пассажир: какой вид и где сейчас (В вагоне / На перроне / Прыгает)
#[derive(Clone, Copy)]
struct Passenger {
    pet: Pet,
    /// 0..4 — индекс окошки в вагоне (для зверьков в вагоне)
    window: u8,
    /// true = сидит в вагоне, false = ждёт на перроне
    in_car: bool,
    /// Время старта анимации прыжка/выхода (мс), None = стоит спокойно
    move_start: Option<f64>,
    /// Куда прыгает: целевая окошка (для сложения) или с какой ушёл (для высадки)
    from_window: u8,
}

/// Паровозик: состояние мини-игры
pub struct TrainApp {
    ctx: CanvasRenderingContext2d,
    mode: TrainMode,
    /// Зверьки в вагоне (индексы окошек 0..4 или 0..9)
    passengers: Vec<Passenger>,
    /// Правильный ответ текущего раунда
    answer: u8,
    /// Варианты на кнопках (3 штуки)
    options: [u8; 3],
    /// Сжатие кнопок при клике
    btn_press: [f64; 3],
    /// Время старта отъезда поезда (мс). Отъезд длится 1200 мс, независимо от FPS
    depart_start: Option<f64>,
    /// Время верного ответа (мс): прыжки 0.8с + пауза 1.0с, затем отъезд
    win_start: Option<f64>,
    /// Индекс нажатой правильной кнопки (яркая зелёная подсветка)
    correct_btn: Option<usize>,
    /// Индекс нажатой неправильной кнопки + время (оранжевая подсветка 1.2с)
    wrong_btn: Option<(usize, f64)>,
    /// Режим «Сравнение»: индекс правильного знака (0 =>, 1 =, 2 <)
    correct_sign: u8,
    /// Режим «Сравнение»: серия ошибок подряд (подсветка после 2)
    wrong_streak: u32,
    /// Режим «Сравнение»: активна ли зелёная подсказка правильного знака
    hint_active: bool,
    /// Пример текущего раунда (для отладки и проверки неповторов)
    cur_a: u8,
    cur_b: u8,
    /// Предыдущий пример (режим, A, B) — чтобы не повторять подряд
    last_example: Option<(TrainMode, u8, u8)>,
    /// Предыдущий ответ (a+b или a-b) — чтобы одно и то же число не выпадало
    /// подряд 2+ раза (например, 2+3=5, затем 1+4=5)
    last_answer: Option<u8>,
    /// Угол вращения колёс (накопленный, крутится при отъезде)
    wheel_angle: f64,
    /// Частицы пара из трубы
    steam: Vec<SteamPuff>,
    /// Сообщение («Отлично!» и т.п.) + автоскрытие
    message: Option<String>,
    msg_until: Option<f64>,
    /// Запрос возврата в меню / +1 к счёту (обрабатывает внешний App)
    pub menu_requested: bool,
    pub score_bump_requested: bool,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,

    /// Время предыдущего кадра (для dt)
    last_frame_ms: f64,
    /// Локальный ГПСЧ для генерации примеров (устойчив к повторам)
    rng: Rng,
    /// Уровень: 5 (один ряд окошек) или 10 (ten-frame, два ряда по 5)
    max_total: usize,
}

/// Облачко пара из трубы
#[derive(Clone)]
struct SteamPuff {
    x: f64,
    y: f64,
    r: f64,
    life: f64, // 1..0
    vx: f64,
    vy: f64,
}

// ---------- Геометрия ----------

/// Число прописью для озвучки сравнения (1..=20)
fn num_to_word(n: u8) -> &'static str {
    match n {
        1 => "один",
        2 => "два",
        3 => "три",
        4 => "четыре",
        5 => "пять",
        6 => "шесть",
        7 => "семь",
        8 => "восемь",
        9 => "девять",
        10 => "десять",
        11 => "одиннадцать",
        12 => "двенадцать",
        13 => "тринадцать",
        14 => "четырнадцать",
        15 => "пятнадцать",
        16 => "шестнадцать",
        17 => "семнадцать",
        18 => "восемнадцать",
        19 => "девятнадцать",
        _ => "двадцать",
    }
}

/// Прямоугольник кнопки «🏠» в игре — единый App Bar (левый верхний угол,
/// тактильная кнопка только с иконкой домика)
fn menu_button_rect() -> (f64, f64, f64, f64) {
    (16.0, 16.0, 48.0, 44.0)
}

/// Вкладки режимов «Посадка (+)» / «Высадка (-)» / «Сравнение» — единый
/// сегментированный переключатель на линии y=74..116 (общая подложка-капсула
/// + активная вкладка)
fn mode_tab_rect(i: usize) -> (f64, f64, f64, f64) {
    segmented_rect(i, 3)
}

/// Кнопка переключения уровня сложности «До 5» / «До 10» — под сегментом
fn level_btn_rect() -> (f64, f64, f64, f64) {
    (130.0, 124.0, 160.0, 36.0)
}

/// Окошки вагона: всегда 5 колонок в ряд, количество рядов
/// `rows = (max_total + 4) / 5` (1..4 ряда для уровней 5/10/15/20).
/// Возвращает центр i-го окошка. x учитывает смещение поезда (depart offset).
///
/// Адаптивная сетка:
/// - 1 ряд (до 5):   окошки 34×34, шаг Y — один ряд на 430;
/// - 2 ряда (до 10): окошки 32×32, шаг Y 48 (ряды 392 и 440);
/// - 3 ряда (до 15): окошки 26×26, шаг Y 32;
/// - 4 ряда (до 20): окошки 22×22, шаг Y 26.
fn window_center(i: usize, train_x: f64, rows: usize) -> (f64, f64) {
    let car_left = 175.0 + train_x;
    let col = i % 5;
    let row = i / 5;
    let wx = car_left + 26.0 + col as f64 * 44.0;
    // Первый ряд и шаг по Y зависят от количества рядов
    let (first_y, step_y) = match rows {
        1 => (430.0, 0.0),
        2 => (392.0, 48.0),
        3 => (376.0, 32.0),
        _ => (360.0, 26.0), // 4 ряда
    };
    let wy = first_y + row as f64 * step_y;
    (wx, wy)
}

/// Размер окошка и масштаб зверька по количеству рядов вагона
fn window_size(rows: usize) -> (f64, f64) {
    match rows {
        1 => (34.0, 1.0),
        2 => (32.0, 0.85),
        3 => (26.0, 0.68),
        _ => (22.0, 0.56), // 4 ряда
    }
}

/// Кнопки ответа внизу (как в часах)
fn train_answer_rect(i: usize) -> (f64, f64, f64, f64) {
    let bw = 105.0;
    let gap = 28.0;
    let total = bw * 3.0 + gap * 2.0;
    let start_x = (CANVAS_W - total) / 2.0;
    (start_x + i as f64 * (bw + gap), 700.0, bw, 58.0)
}

/// Режим «Сравнение»: три крупные тактильные кнопки выбора знака
/// (`>` Больше, `=` Поровну, `<` Меньше) — ниже двух вагончиков-сравнений
fn compare_sign_rect(i: usize) -> (f64, f64, f64, f64) {
    let bw = 105.0;
    let gap = 28.0;
    let total = bw * 3.0 + gap * 2.0;
    let start_x = (CANVAS_W - total) / 2.0;
    (start_x + i as f64 * (bw + gap), 620.0, bw, 74.0)
}

/// Режим «Сравнение»: рамка-вагончик с пассажирами-зверятами.
/// Возвращает (x, y, w, h) рамки; внутри — крупная цифра числа сверху
/// и сетка зверьков (ten-frame при уровне 10).
fn compare_frame_rect(side: usize) -> (f64, f64, f64, f64) {
    let fw = 150.0;
    let fh = 210.0;
    let gap = 30.0;
    let total = fw * 2.0 + gap;
    let start_x = (CANVAS_W - total) / 2.0;
    (start_x + side as f64 * (fw + gap), 330.0, fw, fh)
}

/// Позиция зверька на перроне (ожидает посадку / вышел из вагона).
/// До 8 пассажиров — один ряд; если пассажиров БОЛЬШЕ 8 — два ряда
/// (верхний y=546, нижний y=574), чтобы даже 19 зверьков в примере 1+19
/// аккуратно стояли и не слипались.
fn platform_pos(slot: usize, total: usize) -> (f64, f64) {
    let count = total.max(1);
    if count > 8 {
        // Два ряда по ceil(count/2) зверьков
        let per_row = (count + 1) / 2;
        let row = slot % 2;
        let col = slot / 2;
        let step = (185.0 / per_row as f64).min(30.0);
        let used = step * per_row as f64;
        let start_x = 20.0 + (185.0 - used) / 2.0 + step / 2.0;
        let px = start_x + col as f64 * step;
        let py = if row == 0 { 546.0 } else { 574.0 };
        (px, py)
    } else {
        // Один ряд: слоты равномерно по ширине плашки (20..205)
        let step = (185.0 / count as f64).min(38.0);
        let used = step * count as f64;
        let start_x = 20.0 + (185.0 - used) / 2.0 + step / 2.0;
        let px = start_x + slot as f64 * step;
        (px, 560.0)
    }
}

/// Масштаб отрисовки зверьков на перроне: при >8 пассажирах два ряда —
/// масштаб 0.62; при 6..8 — 0.75; иначе 1.0.
fn platform_pet_scale(total: usize) -> f64 {
    if total > 8 { 0.62 } else if total > 5 { 0.75 } else { 1.0 }
}

impl TrainApp {
    pub fn new(ctx: CanvasRenderingContext2d, score_total: u32) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            mode: TrainMode::Add,
            passengers: Vec::new(),
            answer: 0,
            options: [0; 3],
            btn_press: [0.0; 3],
            depart_start: None,
            win_start: None,
            correct_btn: None,
            wrong_btn: None,
            correct_sign: 0,
            wrong_streak: 0,
            hint_active: false,
            cur_a: 0,
            cur_b: 0,
            last_example: None,
            last_answer: None,
            wheel_angle: 0.0,
            steam: Vec::new(),
            message: None,
            msg_until: None,
            menu_requested: false,
            score_bump_requested: false,
            show_help: false,
            last_frame_ms: js_sys::Date::now(),
            rng: Rng((js_sys::Date::now() as u32) ^ 0x5eed),
            // Уровень «до 10» включается при общем счёте >= 10 звёзд
            max_total: if score_total >= 10 { 10usize } else { 5usize },
        };
        app.new_round();
        Ok(app)
    }

    /// Новый раунд: генерирует пример и расставляет зверьков
    fn new_round(&mut self) {
        self.passengers.clear();
        self.depart_start = None;
        self.win_start = None;
        self.correct_btn = None;
        self.wrong_btn = None;
        self.message = None;
        self.hint_active = false;

        // Режим «Сравнение»: два числа A и B (1..=max_total), знак выбирает
        // ребёнок. Вариативность: с вероятностью ~25% выпадает равенство
        // (a == b), в остальных случаях сбалансированно a > b или a < b —
        // чтобы на уровне «до 20» знак «=» встречался так же регулярно,
        // как «>» и «<». Защита от повторов: пара не повторяется подряд.
        if self.mode == TrainMode::Compare {
            let max = self.max_total as u8;
            // ~25% равенств: бросок 0..3, при 0 — a == b
            let equal_roll = self.rng.next_u32() % 4 == 0;
            let (a, mut b) = if equal_roll {
                let v = 1 + (self.rng.next_u32() % max as u32) as u8;
                (v, v)
            } else {
                // Сбалансированно: 50% a > b, 50% a < b
                let gt = self.rng.next_u32() % 2 == 0;
                let x = 1 + (self.rng.next_u32() % max as u32) as u8;
                let y = 1 + (self.rng.next_u32() % max as u32) as u8;
                if gt { (x.max(y), x.min(y)) } else { (x.min(y), x.max(y)) }
            };
            // Защита от повтора пары подряд: при совпадении с прошлой парой
            // меняем b на другое число (не равное a, чтобы знак не сбивался)
            if self.last_example == Some((self.mode, a, b)) {
                let mut guard = 0;
                loop {
                    let cand = 1 + (self.rng.next_u32() % max as u32) as u8;
                    if cand != b && (cand != a || equal_roll) {
                        b = cand;
                        break;
                    }
                    guard += 1;
                    if guard > 50 {
                        // Фолбэк: сдвигаем b на 1 в пределах диапазона
                        b = if b + 1 <= max { b + 1 } else { b - 1 };
                        break;
                    }
                }
            }
            self.last_example = Some((self.mode, a, b));
            self.cur_a = a;
            self.cur_b = b;
            // Правильный знак: 0 => (A>B), 1 = (A==B), 2 < (A<B)
            self.correct_sign = if a > b { 0 } else if a == b { 1 } else { 2 };
            self.wrong_streak = 0;
            // Озвучка задания: «Сравни числа: два и четыре»
            crate::common::speak(
                &format!("Сравни числа: {} и {}", num_to_word(a), num_to_word(b)),
                Self::sound_on(),
            );
            return;
        }

        // Уровень уже выбран в new() по общему счёту (5 или 10 окошек)

        // Генерация примера без повтора подряд: полный перебор всех пар,
        // перемешивание Фишера-Йетса и выбор первой пары, отличной от прошлой.
        let mut pairs: Vec<(u8, u8)> = Vec::new();
        match self.mode {
            TrainMode::Add => {
                for a in 1..=(self.max_total as u8 - 1) {
                    for b in 1..=(self.max_total as u8).saturating_sub(a) {
                        pairs.push((a, b));
                    }
                }
            }
            TrainMode::Sub => {
                for a in 2..=self.max_total as u8 {
                    for b in 1..a {
                        pairs.push((a, b));
                    }
                }
            }
            // Compare обрабатывается выше (ранний return) — сюда не доходим
            TrainMode::Compare => {}
        }
        let n = pairs.len();
        for i in (1..n).rev() {
            let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
            pairs.swap(i, j);
        }
        // Выбор пары: не только сама пара (a, b) не повторяется подряд,
        // но и её ответ (a+b или a-b) отличается от last_answer — чтобы
        // не выпадало подряд 2+3=5, 1+4=5, 4+1=5.
        let mut a = pairs[0].0;
        let mut b = pairs[0].1;
        for &(pa, pb) in pairs.iter() {
            if self.last_example == Some((self.mode, pa, pb)) {
                continue;
            }
            let ans = match self.mode {
                TrainMode::Add => pa + pb,
                TrainMode::Sub => pa - pb,
                // Compare обрабатывается выше (ранний return)
                TrainMode::Compare => 0,
            };
            if self.last_answer != Some(ans) {
                a = pa;
                b = pb;
                break;
            }
        }
        self.last_example = Some((self.mode, a, b));
        self.cur_a = a;
        self.cur_b = b;

        match self.mode {
            TrainMode::Add => {
                self.answer = a + b;
                for i in 0..a {
                    self.passengers.push(Passenger { pet: Pet::ALL[(i as usize) % 5], window: i, in_car: true, move_start: None, from_window: i });
                }
                for j in 0..b {
                    let pet = Pet::ALL[((a + j) as usize) % 5];
                    self.passengers.push(Passenger { pet, window: 255, in_car: false, move_start: None, from_window: 255 });
                }
            }
            TrainMode::Sub => {
                self.answer = a - b;
                // Все a зверьков спокойно сидят в вагоне; выход из вагона
                // произойдёт только после верного ответа (в check_answer)
                for i in 0..a {
                    self.passengers.push(Passenger { pet: Pet::ALL[(i as usize) % 5], window: i, in_car: true, move_start: None, from_window: i });
                }
            }
            // Compare обрабатывается выше (ранний return)
            TrainMode::Compare => {}
        }
        // Запоминаем ответ — следующий раунд не будет с тем же числом
        self.last_answer = Some(self.answer);

        // Озвучка задания: спокойный русский текст примера (один раз на раунд)
        let op_word = if self.mode == TrainMode::Add { "плюс" } else { "минус" };
        crate::common::speak(
            &format!("Сколько будет {} {} {}?", self.cur_a, op_word, self.cur_b),
            Self::sound_on(),
        );

        self.gen_options();
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Тихий режим («Сенсорное спокойствие») — частицы пара не спавнятся
    fn quiet_mode() -> bool {
        crate::app_settings().0
    }

    /// Спокойная похвала при верном ответе: серия из 5 шагов завершена —
    /// «Ура! Пять звёзд! Отлично!», иначе — «Отлично!»
    fn praise(&self) {
        let total = crate::shared_score_total();
        if total > 0 && total % 5 == 0 {
            crate::common::speak("Ура! Пять звёзд! Отлично!", Self::sound_on());
        } else {
            crate::common::speak("Отлично!", Self::sound_on());
        }
    }

    /// Варианты ответа: correct_answer + два уникальных числа 0..=(max_total+1)
    /// (не равные ответу и друг другу), затем перемешивание
    fn gen_options(&mut self) {
        let span = self.max_total as u32 + 2; // уровень 5: 0..=6, уровень 10: 0..=11
        let mut opts = [self.answer, 0u8, 0u8];
        let mut d1 = (self.rng.next_u32() % span) as u8;
        let mut guard = 0;
        while d1 == self.answer && guard < 50 {
            d1 = (self.rng.next_u32() % span) as u8;
            guard += 1;
        }
        opts[1] = d1;
        let mut d2 = (self.rng.next_u32() % span) as u8;
        guard = 0;
        while (d2 == self.answer || d2 == d1) && guard < 50 {
            d2 = (self.rng.next_u32() % span) as u8;
            guard += 1;
        }
        opts[2] = d2;
        // Перемешивание Фишера-Йетса
        for i in (1..3).rev() {
            let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
            opts.swap(i, j);
        }
        self.options = opts;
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
                "Считай вместе с весёлым паровозиком! Посмотри на табло: сколько зверьков в вагоне и сколько пришло. Нажимай на кнопку с правильным ответом. Кнопка «?» напомнит правила в любой момент.",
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

        // Вкладки режимов
        for i in 0..3 {
            let (bx, by, bw, bh) = mode_tab_rect(i);
            if point_in_rect(x, y, bx, by, bw, bh) {
                let new_mode = match i {
                    0 => TrainMode::Add,
                    1 => TrainMode::Sub,
                    _ => TrainMode::Compare,
                };
                if self.mode != new_mode {
                    self.mode = new_mode;
                    self.new_round();
                }
                return;
            }
        }

        // Кнопка переключения уровня «До 5» / «До 10» / «До 15» / «До 20»:
        // цикл 5 -> 10 -> 15 -> 20 -> 5. Вагон и пример перестраиваются
        // мгновенно (ручной выбор имеет приоритет)
        let (lbx, lby, lbw, lbh) = level_btn_rect();
        if point_in_rect(x, y, lbx, lby, lbw, lbh) {
            self.max_total = match self.max_total {
                5 => 10,
                10 => 15,
                15 => 20,
                _ => 5,
            };
            self.new_round();
            return;
        }

        // Кнопки ответа (только когда поезд на месте и раунд не выигран)
        if self.depart_start.is_some() || self.win_start.is_some() {
            return;
        }
        // Режим «Сравнение»: кнопки выбора знака >, =, <
        if self.mode == TrainMode::Compare {
            for i in 0..3 {
                let (bx, by, bw, bh) = compare_sign_rect(i);
                if point_in_rect(x, y, bx, by, bw, bh) {
                    self.btn_press[i] = 1.0;
                    self.check_compare(i);
                    return;
                }
            }
            return;
        }
        for i in 0..3 {
            let (bx, by, bw, bh) = train_answer_rect(i);
            if point_in_rect(x, y, bx, by, bw, bh) {
                self.btn_press[i] = 1.0;
                self.check_answer(i);
                return;
            }
        }
    }

    pub fn on_mouse_move(&mut self, _x: f64, _y: f64) {}

    pub fn on_mouse_up(&mut self) {}

    /// Проверка ответа по индексу кнопки:
    /// верный — зелёная подсветка, плашка «Правильно! ⭐ +1», прыжки 0.8с,
    /// пауза 1.0с, отъезд 1.2с; неверный — оранжевая подсветка и мягкое сообщение
    fn check_answer(&mut self, idx: usize) {
        // Если поезд уезжает или раунд уже выигран — игнорируем нажатия
        if self.depart_start.is_some() || self.win_start.is_some() {
            return;
        }
        let num = self.options[idx];
        if num == self.answer {
            self.score_bump_requested = true;
            self.correct_btn = Some(idx);
            self.set_message("Правильно! ⭐ +1", None);
            self.praise();
            // Действие происходит ПОСЛЕ верного ответа ребёнка.
            // «Посадка»: зверьки с перрона прыгают в вагон — целевая окошка
            // назначается сразу (иначе window_center(255) даёт координаты за экраном).
            // «Высадка»: последние b зверьков выпрыгивают из вагона на перрон.
            let now = js_sys::Date::now();
            if self.mode == TrainMode::Add {
                // Сначала собираем индексы прыгающих зверьков (иначе конфликт
                // мутабельного借用 self.passengers при итерации и чтения внутри)
                let jump_idx: Vec<usize> = self
                    .passengers
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| !p.in_car && p.move_start.is_none())
                    .map(|(i, _)| i)
                    .collect();
                for &i in &jump_idx {
                    // Свободная окошка 0..max_total: не занята ни сидящими
                    // в вагоне, ни уже распределёнными прыгающими зверьками
                    let mut free = None;
                    for w in 0..self.max_total as u8 {
                        let taken = self.passengers.iter().any(|q| {
                            q.window == w && (q.in_car || q.move_start.is_some())
                        });
                        if !taken {
                            free = Some(w);
                            break;
                        }
                    }
                    if let Some(w) = free {
                        self.passengers[i].window = w;
                    }
                    self.passengers[i].move_start = Some(now);
                }
            } else if self.mode == TrainMode::Sub {
                // Последние b зверьков в вагоне (окна a-b .. a-1) выходят на перрон
                let first_out = self.cur_a.saturating_sub(self.cur_b);
                for p in self.passengers.iter_mut() {
                    if p.in_car && p.window >= first_out {
                        p.in_car = false;
                        p.from_window = p.window;
                        p.move_start = Some(now);
                    }
                }
            }
            // Отъезд запустится в tick через 0.8с прыжки + 1.0с пауза
            self.win_start = Some(js_sys::Date::now());
        } else {
            // Мягкий фидбек: раунд не сбрасывается
            self.wrong_btn = Some((idx, js_sys::Date::now()));
            self.set_message("Попробуй ещё раз!", Some(1200.0));
            crate::common::speak("Попробуй ещё раз", Self::sound_on());
        }
    }

    fn set_message(&mut self, msg: &str, duration_ms: Option<f64>) {
        self.message = Some(msg.to_string());
        self.msg_until = duration_ms.map(|d| js_sys::Date::now() + d);
    }

    /// Проверка знака в режиме «Сравнение»: верный — зелёная подсветка,
    /// поощрение «Отлично! ⭐» и новый раунд через паузу; неверный — мягкий
    /// фидбек, после 2 ошибок подряд — зелёная подсветка правильного знака.
    fn check_compare(&mut self, idx: usize) {
        if idx as u8 == self.correct_sign {
            self.score_bump_requested = true;
            self.correct_btn = Some(idx);
            self.wrong_streak = 0;
            self.hint_active = false;
            self.set_message("Отлично! ⭐", None);
            self.praise();
            // Пауза показа результата: правильный знак подсвечен зелёным 1 сек,
            // затем новый раунд
            self.win_start = Some(js_sys::Date::now());
        } else {
            self.wrong_streak += 1;
            if self.wrong_streak >= 2 {
                self.hint_active = true;
                self.set_message("Попробуй другой знак", Some(1500.0));
                crate::common::speak("Попробуй другой знак", Self::sound_on());
            } else {
                self.wrong_btn = Some((idx, js_sys::Date::now()));
                self.set_message("Попробуй ещё раз!", Some(1200.0));
                crate::common::speak("Попробуй ещё раз", Self::sound_on());
            }
        }
    }

    /// Взрыв облачков пара из трубы: пышный и разнонаправленный
    /// (случайные радиус и скорости через self.rng, а не Date::now).
    /// В тихом режиме («Сенсорное спокойствие») клубы пара не спавнятся.
    fn spawn_steam_burst(&mut self) {
        if Self::quiet_mode() {
            return;
        }
        for _ in 0..8 {
            let r = 5.0 + (self.rng.next_u32() % 9) as f64; // 5..13
            let vx = -25.0 + (self.rng.next_u32() % 51) as f64; // -25..25
            let vy = -35.0 - (self.rng.next_u32() % 35) as f64; // -35..-70
            self.steam.push(SteamPuff {
                x: 96.0 + (self.rng.next_u32() % 9) as f64 - 4.0, // лёгкий разброс у трубы
                y: 356.0,
                r,
                life: 1.0,
                vx,
                vy,
            });
        }
    }

    /// Кадр: физика + отрисовка
    pub fn tick_with(&mut self, shared: &mut crate::SharedRef) {
        let now_ms = js_sys::Date::now();
        let dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);
        self.last_frame_ms = now_ms;

        // Автоскрытие сообщения
        if let Some(until) = self.msg_until {
            if now_ms >= until {
                self.message = None;
                self.msg_until = None;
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

        // Анимации пассажиров (прыжок в вагон / выход из вагона): время-базированные
        for i in 0..self.passengers.len() {
            let done = match self.passengers[i].move_start {
                Some(start) => now_ms - start >= 800.0,
                None => false,
            };
            if done {
                self.passengers[i].move_start = None;
                // Прыжок в вагон завершён (режим «Посадка»): целевая окошка
                // уже назначена в check_answer — просто сажаем зверька в вагон,
                // window НЕ перезаписываем. В режиме «Высадка» зверёк остаётся
                // на перроне (иначе табло показывало бы A - 0).
                if self.mode == TrainMode::Add && !self.passengers[i].in_car {
                    self.passengers[i].in_car = true;
                }
            }
        }

        // Оранжевая подсветка неверной кнопки гаснет через 1.2с
        if let Some((_, t0)) = self.wrong_btn {
            if now_ms - t0 >= 1200.0 {
                self.wrong_btn = None;
            }
        }

        // Фаза победы: прыжки (0.8с) + пауза (1.0с) -> запуск отъезда.
        // В режиме «Сравнение» поезда нет — после паузы просто новый раунд.
        if let Some(win) = self.win_start {
            if self.mode == TrainMode::Compare {
                if now_ms - win >= 1000.0 {
                    self.win_start = None;
                    self.correct_btn = None;
                    self.new_round();
                }
            } else if self.depart_start.is_none() && now_ms - win >= 1800.0 {
                self.spawn_steam_burst();
                self.depart_start = Some(now_ms);
            }
        }

        // Отъезд поезда: время-базированный (не зависит от FPS)
        let mut departed = false;
        if let Some(start) = self.depart_start {
            let elapsed = now_ms - start;
            self.wheel_angle += dt * 720.0; // колёса крутятся
            if elapsed >= 1200.0 {
                departed = true;
            }
        }
        if departed {
            // Поезд уехал — новый состав слева. Уровень НЕ трогаем: ручной
            // переключатель «До 5» / «До 10» имеет приоритет над автовключением
            // по счёту (автоматика срабатывает только в TrainApp::new).
            self.depart_start = None;
            self.win_start = None;
            self.correct_btn = None;
            self.wheel_angle = 0.0;
            self.new_round();
        }

        // Частицы пара
        let mut i = 0;
        while i < self.steam.len() {
            let s = &mut self.steam[i];
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.vy -= 10.0 * dt; // пар поднимается
            s.r += 12.0 * dt;  // expands
            s.life -= dt * 0.8;
            if s.life <= 0.0 {
                self.steam.remove(i);
            } else {
                i += 1;
            }
        }

        self.draw_with(shared);
    }

    // ---------- Отрисовка ----------

    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        let ctx = self.ctx.clone();

        // Небо — динамический цвет по погоде; земля — мягкие двухслойные холмы
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        crate::common::draw_grass_hills(&ctx);

        // Облака
        crate::menu::draw_clouds(shared);

        // Смещение поезда при отъезде: паровоз носом влево, уезжает вперёд —
        // влево за экран (время-базированное, 1200 мс)
        let train_x = match self.depart_start {
            Some(start) => {
                let t = ((js_sys::Date::now() - start) / 1200.0).clamp(0.0, 1.0);
                let e = t * t; // ускорение к концу
                -e * (CANVAS_W + 200.0)
            }
            None => 0.0,
        };

        // Ассеты передаём безопасной ковариацией &mut Assets -> &Assets
        // при передаче аргумента (по аналогии с organs.rs), без unsafe
        if self.mode == TrainMode::Compare {
            // Режим «Сравнение»: два вагончика-рамки со зверятами и знак ?
            self.draw_compare(shared.assets);
        } else {
            self.draw_platform(train_x, shared.assets);
            self.draw_train(train_x, shared.assets);
        }
        self.draw_top_ui();
        if self.mode == TrainMode::Compare {
            self.draw_compare_signs();
        } else {
            self.draw_board();
            self.draw_answers();
        }

        // Сообщение: плашка по центру над жетонной доской (единая позиция y=786).
        // Кнопки ответа заканчиваются на y=758 — плашка рисуется в зазоре 758..786.
        if let Some(msg) = &self.message {
            let good = msg.contains("Правильно");
            ctx.set_font("bold 18px Arial");
            let mw = text_width(&ctx, msg);
            let px = (CANVAS_W - mw) / 2.0 - 16.0;
            let py = 759.0;
            ctx.begin_path();
            round_rect(&ctx, px, py, mw + 32.0, 26.0, 8.0);
            ctx.set_fill_style_str(if good { "#e8f5e9" } else { "#fff3e0" });
            ctx.fill();
            ctx.set_stroke_style_str(if good { "#66bb6a" } else { "#fb8c00" });
            ctx.set_line_width(2.5);
            ctx.stroke();
            ctx.set_fill_style_str(if good { "#2e7d32" } else { "#e65100" });
            let _ = ctx.fill_text(msg, px + 16.0, py + 19.0);
        }

        // Бейдж общего счёта звёзд
        crate::menu::draw_score_badge(shared);

        // Жетонная доска «5 шагов до награды» — свободная нижняя зона под кнопками
        let ctx = self.ctx.clone();
        draw_token_board(&ctx, shared.score.total, CANVAS_W / 2.0, 786.0);

        // Кнопка подсказки «?» рядом с «🏠» (единый App Bar)
        draw_help_button(&ctx);
        draw_stop_button(&ctx, crate::app_settings().1);

        // Модальное окно подсказки — поверх всех элементов экрана
        if self.show_help {
            draw_help_modal(
                &ctx,
                "Как играть?",
                "Считай вместе с весёлым паровозиком! Посмотри на табло: сколько зверьков в вагоне и сколько пришло. Нажимай на кнопку с правильным ответом. Кнопка «?» напомнит правила в любой момент.",
            );
        }
    }

    /// Верхний UI: кнопка «🏠», сегментированный переключатель режимов,
    /// кнопка уровня и заголовок раздела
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

        // Заголовок раздела в единой верхней панели App Bar (по центру).
        // 18px — чтобы длинный заголовок не касался кнопки «?» слева и бейджа звёзд справа
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 18px Arial");
        let title = "Весёлый паровозик";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 44.0);

        // Единый сегментированный переключатель режимов
        {
            let labels = ["Посадка +", "Высадка −", "Сравнение"];
            let active = match self.mode {
                TrainMode::Add => 0,
                TrainMode::Sub => 1,
                TrainMode::Compare => 2,
            };
            draw_segmented_control(&ctx, &labels, active);
        }

        // Кнопка переключения уровня «До 5» / «До 10» / «До 15» / «До 20»
        let (bx, by, bw, bh) = level_btn_rect();
        draw_tactile_card(&ctx, bx, by, bw, bh, 12.0, "#fff8e1", "#f9a825");
        ctx.set_fill_style_str("#e65100");
        ctx.set_font("bold 13px Arial");
        let label = match self.max_total {
            5 => "Уровень: до 5",
            10 => "Уровень: до 10",
            15 => "Уровень: до 15",
            _ => "Уровень: до 20",
        };
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
    }

    /// Табло с примером (крупно, цветная кодировка: A синий, B зелёный)
    fn draw_board(&mut self) {
        let ctx = self.ctx.clone();
        // A и B берём из текущего раунда (стабильно; пересчёт по пассажирам
        // давал сбой: после анимации высадки перрон пустел и табло показывало «A - 0»)
        let (a, b, op) = match self.mode {
            TrainMode::Add => (self.cur_a, self.cur_b, "+"),
            TrainMode::Sub => (self.cur_a, self.cur_b, "-"),
            // Табло рисуется только в режимах Add/Sub; Compare — свои рамки
            TrainMode::Compare => (self.cur_a, self.cur_b, "?"),
        };

        // Подложка табло — под новой верхней строкой (сегмент y=74..116,
        // уровень y=124..160), чтобы не наезжала
        let (tx, ty, tw_, th) = (60.0, 172.0, 300.0, 70.0);
        draw_tactile_card(&ctx, tx, ty, tw_, th, 16.0, "#ffffff", "#cfd8dc");

        // Числа: A (синее) op B (зелёное) = ?
        ctx.set_font("bold 40px Arial");
        let a_s = format!("{}", a);
        let b_s = format!("{}", b);
        let total_w = text_width(&ctx, &a_s) + 24.0 + text_width(&ctx, op) + 24.0 + text_width(&ctx, &b_s) + 24.0 + text_width(&ctx, "= ?");
        let mut x = tx + (tw_ - total_w) / 2.0;
        let y = ty + th / 2.0 + 14.0;

        ctx.set_fill_style_str("#1565c0"); // A — синий
        let _ = ctx.fill_text(&a_s, x, y);
        x += text_width(&ctx, &a_s) + 12.0;

        ctx.set_fill_style_str("#37474f"); // оператор
        let _ = ctx.fill_text(op, x, y);
        x += text_width(&ctx, op) + 12.0;

        ctx.set_fill_style_str("#2e7d32"); // B — зелёный
        let _ = ctx.fill_text(&b_s, x, y);
        x += text_width(&ctx, &b_s) + 12.0;

        ctx.set_fill_style_str("#e65100"); // = ?
        let _ = ctx.fill_text("= ?", x, y);
    }

    /// Перрон: площадка слева, где ждут зверьки
    fn draw_platform(&mut self, train_x: f64, assets: &Assets) {
        let ctx = self.ctx.clone();
        // Площадка перрона (расширена: зверьки с шагом 38px не налезают)
        ctx.begin_path();
        round_rect(&ctx, 20.0 + train_x * 0.0, 528.0, 185.0, 64.0, 10.0);
        ctx.set_fill_style_str("#8d6e63");
        ctx.fill();
        ctx.set_stroke_style_str("#5d4037");
        ctx.set_line_width(2.0);
        ctx.stroke();

        // Зверьки на перроне: слоты равномерно по ширине плашки.
        // Анимируемые (move_start.is_some()) здесь НЕ рисуем — их рисует
        // блок «Прыгающие зверьки» в draw_train поверх вагона (иначе дублирование).
        let total_on_platform = self.passengers.iter().filter(|p| !p.in_car).count();
        let pet_scale = platform_pet_scale(total_on_platform);
        let mut slot = 0;
        for p in self.passengers.iter() {
            if p.in_car || p.move_start.is_some() {
                continue;
            }
            let (px, py) = platform_pos(slot, total_on_platform);
            if pet_scale < 1.0 {
                ctx.save();
                let _ = ctx.translate(px, py);
                let _ = ctx.scale(pet_scale, pet_scale);
                draw_pet_image(&ctx, assets, 0.0, 0.0, 0.0, p.pet);
                ctx.restore();
            } else {
                draw_pet_image(&ctx, assets, px, py, 0.0, p.pet);
            }
            slot += 1;
        }
    }

    /// Поезд: паровозик с трубой + вагон с окошками
    fn draw_train(&mut self, train_x: f64, assets: &Assets) {
        let ctx = self.ctx.clone();
        let base_y = 470.0; // низ вагона/колёс

        // === Паровозик ===
        let loco_x = 60.0 + train_x;
        // Корпус паровоза
        ctx.begin_path();
        round_rect(&ctx, loco_x, base_y - 70.0, 90.0, 70.0, 12.0);
        ctx.set_fill_style_str("#c62828");
        ctx.fill();
        ctx.set_stroke_style_str("#8e0000");
        ctx.set_line_width(3.0);
        ctx.stroke();
        // Кабина
        ctx.begin_path();
        round_rect(&ctx, loco_x + 55.0, base_y - 105.0, 45.0, 40.0, 8.0);
        ctx.set_fill_style_str("#d84315");
        ctx.fill();
        ctx.set_stroke_style_str("#8e0000");
        ctx.stroke();
        // Труба
        ctx.begin_path();
        round_rect(&ctx, loco_x + 8.0, base_y - 100.0, 16.0, 32.0, 4.0);
        ctx.set_fill_style_str("#37474f");
        ctx.fill();
        // Окно кабины
        ctx.begin_path();
        round_rect(&ctx, loco_x + 63.0, base_y - 98.0, 28.0, 22.0, 5.0);
        ctx.set_fill_style_str("#b3e5fc");
        ctx.fill();

        // Колёса паровоза (крутятся при отъезде)
        self.draw_wheel(loco_x + 22.0, base_y, 16.0);
        self.draw_wheel(loco_x + 68.0, base_y, 16.0);

        // === Вагон ===
        let car_x = 165.0 + train_x;
        let car_w = 235.0;
        // Адаптивный вагон: всегда 5 колонок, рядов (max_total+4)/5 (1..4).
        // 4 ряда (до 20): вагон начинается чуть выше (car_y = base_y - 138),
        // чтобы все 4 ряда свободно помещались внутри синего корпуса.
        let rows = (self.max_total + 4) / 5;
        let car_h = match rows {
            1 => 110.0,
            2 => 136.0,
            3 => 150.0,
            _ => 178.0, // 4 ряда: base_y - 178 = 292 (чуть выше прежнего 334)
        };
        let car_y = base_y - car_h;
        ctx.begin_path();
        round_rect(&ctx, car_x, car_y, car_w, car_h, 14.0);
        ctx.set_fill_style_str("#1565c0");
        ctx.fill();
        ctx.set_stroke_style_str("#0d47a1");
        ctx.set_line_width(3.0);
        ctx.stroke();

        // Окошки: 5 колонок × rows рядов (ten-frame для уровней 10/15/20)
        let windows = self.max_total;
        let (win_size, pet_scale) = window_size(rows);
        let half = win_size / 2.0;
        for i in 0..windows {
            let (wx, wy) = window_center(i, train_x, rows);
            // Окошко: светлое стекло (размер зависит от количества рядов)
            ctx.begin_path();
            round_rect(&ctx, wx - half, wy - half, half * 2.0, half * 2.0, 8.0);
            ctx.set_fill_style_str("#e1f5fe");
            ctx.fill();
            ctx.set_stroke_style_str("#0d47a1");
            ctx.set_line_width(2.0);
            ctx.stroke();

            // Подсветка освобождённых окошек (высадка): мягкая зелёная рамка
            if self.mode == TrainMode::Sub && !self.passengers.iter().any(|p| p.in_car && p.window as usize == i) {
                ctx.save();
                ctx.set_global_alpha(0.5);
                ctx.begin_path();
                round_rect(&ctx, wx - half - 2.0, wy - half - 2.0, half * 2.0 + 4.0, half * 2.0 + 4.0, 9.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(3.0);
                ctx.stroke();
                ctx.restore();
            }

            // Зверёк в окошке: мордочка видна (масштаб зависит от рядов)
            if let Some(p) = self.passengers.iter().find(|p| p.in_car && p.window as usize == i && p.move_start.is_none()) {
                ctx.save();
                let _ = ctx.translate(wx, wy + 3.0);
                let _ = ctx.scale(pet_scale, pet_scale);
                draw_pet_image(&ctx, assets, 0.0, 0.0, 0.0, p.pet);
                ctx.restore();
            }
        }

        // Прыгающие зверьки (анимация перемещения)
        let now_draw = js_sys::Date::now();
        let total_on_platform = self.passengers.iter().filter(|p| !p.in_car).count();
        for p in self.passengers.iter() {
            if let Some(start) = p.move_start {
                let t = ((now_draw - start) / 800.0).clamp(0.0, 1.0);
                let e = ease_out_back(t);
                // Номер слота на перроне: порядок зверьков вне вагона
                let mut slot_idx = 0usize;
                for q in self.passengers.iter() {
                    if !q.in_car && std::ptr::eq(q, p) {
                        break;
                    }
                    if !q.in_car {
                        slot_idx += 1;
                    }
                }
                // Направление определяется режимом, а не p.in_car: при «Посадке»
                // во время полёта in_car ещё false (становится true только после
                // приземления), иначе анимация проигрывалась бы задом наперёд.
                let (fx, fy) = if self.mode == TrainMode::Add {
                    // прыжок с перрона в вагон
                    let (px, py) = platform_pos(slot_idx, total_on_platform);
                    let target = window_center(p.window as usize, train_x, rows);
                    (px + (target.0 - px) * e, py + (target.1 - py) * e - (t * std::f64::consts::PI).sin() * 40.0)
                } else {
                    // выход из вагона на перрон
                    let from = window_center(p.from_window as usize, train_x, rows);
                    let (px, py) = platform_pos(slot_idx, total_on_platform);
                    (from.0 + (px - from.0) * e, from.1 + (py - from.1) * e - (t * std::f64::consts::PI).sin() * 30.0)
                };
                draw_pet_image(&ctx, assets, fx, fy, 0.0, p.pet);
            }
        }

        // Колёса вагона
        self.draw_wheel(car_x + 45.0, base_y, 14.0);
        self.draw_wheel(car_x + car_w - 45.0, base_y, 14.0);

        // Рельсы
        ctx.set_stroke_style_str("#5d4037");
        ctx.set_line_width(4.0);
        ctx.begin_path();
        ctx.move_to(0.0, base_y + 16.0);
        ctx.line_to(CANVAS_W, base_y + 16.0);
        ctx.stroke();
        ctx.begin_path();
        ctx.move_to(0.0, base_y + 24.0);
        ctx.line_to(CANVAS_W, base_y + 24.0);
        ctx.stroke();

        // Частицы пара (поверх поезда)
        for s in self.steam.iter() {
            ctx.save();
            ctx.set_global_alpha(s.life * 0.8);
            ctx.begin_path();
            let _ = ctx.arc(s.x + train_x, s.y, s.r, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#ffffff");
            ctx.fill();
            ctx.restore();
        }
    }

    /// Режим «Сравнение»: два наглядных вагончика-рамки с пассажирами-
    /// зверятами (слева число A, справа число B — крупная цифра над рамкой
    /// и сетка зверьков внутри), по центру — пустая тактильная карточка со
    /// знаком «?».
    fn draw_compare(&mut self, assets: &Assets) {
        let ctx = self.ctx.clone();
        let a = self.cur_a;
        let b = self.cur_b;

        for side in 0..2usize {
            let num = if side == 0 { a } else { b };
            let (fx, fy, fw, fh) = compare_frame_rect(side);
            // Рамка-вагончик: светлая тактильная карточка
            draw_tactile_card(&ctx, fx, fy, fw, fh, 14.0, "#ffffff", "#cfd8dc");
            // Крупная цифра числа НАД рамкой (ребёнок видит и цифру, и количество)
            ctx.set_fill_style_str(if side == 0 { "#1565c0" } else { "#2e7d32" });
            ctx.set_font("bold 44px Arial");
            let s = format!("{}", num);
            let nw = text_width(&ctx, &s);
            let _ = ctx.fill_text(&s, fx + (fw - nw) / 2.0, fy - 12.0);

            // Сетка зверьков внутри рамки: всегда 5 колонок, рядов
            // (max_total+4)/5 (1..4 для уровней 5/10/15/20), чтобы ребёнок
            // видел реальное количество. Ячейка и масштаб адаптируются:
            // при 3+ рядах — компактнее, чтобы 15 и 20 зверьков помещались.
            let cols = 5usize;
            let rows = (self.max_total + 4) / 5;
            let cell = if rows >= 3 { 24.0 } else { 26.0 };
            let pet_scale = if rows >= 3 { 0.48 } else { 0.55 };
            let grid_w = cols as f64 * cell;
            let grid_h = rows as f64 * cell;
            let gx = fx + (fw - grid_w) / 2.0;
            let gy = fy + (fh - grid_h) / 2.0 + 10.0;
            for i in 0..num as usize {
                let col = i % cols;
                let row = i / cols;
                let px = gx + col as f64 * cell + cell / 2.0;
                let py = gy + row as f64 * cell + cell / 2.0;
                // Зверёк в рамке: компактный масштаб, чтобы сетка помещалась
                ctx.save();
                let _ = ctx.translate(px, py);
                let _ = ctx.scale(pet_scale, pet_scale);
                draw_pet_image(&ctx, assets, 0.0, 0.0, 0.0, Pet::ALL[i % 5]);
                ctx.restore();
            }
        }

        // По центру между рамками — пустая тактильная карточка со знаком «?»
        let (fx0, fy0, fw0, fh0) = compare_frame_rect(0);
        let (fx1, _, _, _) = compare_frame_rect(1);
        let mid_x = (fx0 + fw0 + fx1) / 2.0;
        let card_w = 56.0;
        let card_h = 56.0;
        let card_y = fy0 + fh0 / 2.0 - card_h / 2.0;
        draw_tactile_card(&ctx, mid_x - card_w / 2.0, card_y, card_w, card_h, 14.0, "#fff8e1", "#f9a825");
        ctx.set_fill_style_str("#e65100");
        ctx.set_font("bold 34px Arial");
        let _ = ctx.fill_text("?", mid_x - 10.0, card_y + card_h / 2.0 + 12.0);
    }

    /// Режим «Сравнение»: три крупные тактильные кнопки выбора знака:
    /// `>` (Больше), `=` (Поровну), `<` (Меньше). Подсветка: зелёная —
    /// верный выбор или подсказка после 2 ошибок; оранжевая — неверный.
    fn draw_compare_signs(&mut self) {
        let ctx = self.ctx.clone();
        let signs = [">", "=", "<"];
        let labels = ["Больше", "Поровну", "Меньше"];
        for i in 0..3usize {
            let (bx, by, bw, bh) = compare_sign_rect(i);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.12;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            ctx.begin_path();
            round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 12.0);
            // Подсветка: верный знак (зелёная) или подсказка после 2 ошибок
            let is_correct_btn = self.correct_btn == Some(i);
            let is_hint = self.hint_active && i as u8 == self.correct_sign;
            let is_wrong_btn = self.wrong_btn.map(|(w, _)| w == i).unwrap_or(false);
            if is_correct_btn || is_hint {
                ctx.set_fill_style_str("#c8e6c9");
            } else if is_wrong_btn {
                ctx.set_fill_style_str("#ffccbc");
            } else if press > 0.3 {
                ctx.set_fill_style_str("#ffe0b2");
            } else {
                ctx.set_fill_style_str("#fff3e0");
            }
            ctx.fill();
            if is_correct_btn || is_hint {
                ctx.set_stroke_style_str("#43a047");
                ctx.set_line_width(4.0);
            } else if is_wrong_btn {
                ctx.set_stroke_style_str("#e64a19");
                ctx.set_line_width(3.5);
            } else {
                ctx.set_stroke_style_str("#fb8c00");
                ctx.set_line_width(2.0);
            }
            ctx.stroke();
            // Крупный знак
            ctx.set_fill_style_str("#e65100");
            ctx.set_font("bold 34px Arial");
            let sw = text_width(&ctx, signs[i]);
            let _ = ctx.fill_text(signs[i], -sw / 2.0, -2.0);
            // Подпись под знаком
            ctx.set_fill_style_str("#6d4c41");
            ctx.set_font("bold 12px Arial");
            let lw = text_width(&ctx, labels[i]);
            let _ = ctx.fill_text(labels[i], -lw / 2.0, 26.0);
            ctx.restore();
        }
    }

    /// Колесо со спицами (вращается при отъезде)
    fn draw_wheel(&mut self, cx: f64, cy: f64, r: f64) {
        let ctx = self.ctx.clone();
        ctx.begin_path();
        let _ = ctx.arc(cx, cy, r, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#37474f");
        ctx.fill();
        ctx.set_stroke_style_str("#263238");
        ctx.set_line_width(2.0);
        ctx.stroke();
        // Спицы
        ctx.set_stroke_style_str("#90a4ae");
        ctx.set_line_width(2.0);
        for i in 0..4 {
            let a = self.wheel_angle.to_radians() + i as f64 * std::f64::consts::FRAC_PI_2;
            ctx.begin_path();
            ctx.move_to(cx, cy);
            ctx.line_to(cx + a.cos() * (r - 3.0), cy + a.sin() * (r - 3.0));
            ctx.stroke();
        }
        // Ступица
        ctx.begin_path();
        let _ = ctx.arc(cx, cy, 3.5, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#cfd8dc");
        ctx.fill();
    }

    /// Кнопки ответа внизу
    fn draw_answers(&mut self) {
        let ctx = self.ctx.clone();
        for i in 0..3 {
            let (bx, by, bw, bh) = train_answer_rect(i);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.12;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            ctx.begin_path();
            round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 12.0);
            // Подсветка нажатой кнопки: зелёная (верно) или оранжевая (неверно)
            let is_correct_btn = self.correct_btn == Some(i);
            let is_wrong_btn = self.wrong_btn.map(|(w, _)| w == i).unwrap_or(false);
            if is_correct_btn {
                ctx.set_fill_style_str("#c8e6c9");
            } else if is_wrong_btn {
                ctx.set_fill_style_str("#ffccbc");
            } else if press > 0.3 {
                ctx.set_fill_style_str("#ffe0b2");
            } else {
                ctx.set_fill_style_str("#fff3e0");
            }
            ctx.fill();
            if is_correct_btn {
                ctx.set_stroke_style_str("#43a047");
                ctx.set_line_width(4.0);
            } else if is_wrong_btn {
                ctx.set_stroke_style_str("#e64a19");
                ctx.set_line_width(3.5);
            } else {
                ctx.set_stroke_style_str("#fb8c00");
                ctx.set_line_width(2.0);
            }
            ctx.stroke();
            ctx.set_fill_style_str("#e65100");
            ctx.set_font("bold 32px Arial");
            let s = format!("{}", self.options[i]);
            let nw = text_width(&ctx, &s);
            let _ = ctx.fill_text(&s, -nw / 2.0, 12.0);
            ctx.restore();
        }
    }

    /// Отладочная информация для автотестов
    pub fn debug_info(&self) -> String {
        let in_car = self.passengers.iter().filter(|p| p.in_car).count();
        let on_platform = self.passengers.len() - in_car;
        format!(
            "mode={:?}|a={}|b={}|answer={}|options={:?}|in_car={}|platform={}|depart={}|last={:?}",
            self.mode,
            self.cur_a,
            self.cur_b,
            self.answer,
            self.options,
            in_car,
            on_platform,
            self.depart_start.map(|s| format!("{:.0}ms", js_sys::Date::now() - s)).unwrap_or_else(|| "-".into())
,
            self.last_example
        )
    }
}
