//! Игра «Мои часы»: башня с циферблатом, режимы времени и обучалка.

use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

use crate::common::*;

// ---------- Режимы игры ----------
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    SetTime,   // установи время стрелками
    WhatHour,  // который час? выбери число
    Sandbox,   // свободный режим «Покрутить» — без заданий и проверок
    Tutorial,  // пошаговая обучалка: 4 шага, без ошибок и стресса
    Elapsed,   // сколько времени прошло? (§2 ROADMAP): интервал на циферблате + 4 варианта ответа
}

impl Mode {
    /// Текст подсказки «Как играть?» — соответствует активному режиму
    fn help_text(self) -> &'static str {
        match self {
            Mode::SetTime => "Посмотри на башню с часами. Поверни стрелки так, чтобы они показывали нужное время из задания сверху. Нажимай на кнопку «?» в любой момент — я напомню, что делать.",
            Mode::WhatHour => "Посмотри на стрелки на башне с часами и выбери, который сейчас час, на кнопке внизу. Если ошибёшься — ничего страшного: попробуй ещё раз.",
            Mode::Sandbox => "Это свободная игра! Крути стрелки мышкой, как угодно — заданий нет, ошибок не бывает. Смотри, как меняётся время суток на небе и цифры под башней.",
            Mode::Tutorial => "Давай поиграем и научимся читать часы! Я покажу тебе сначала короткую стрелку, потом длинную, а в конце ты сам выберешь правильный ответ. Правильная кнопка всегда подсвечена зелёным.",
            Mode::Elapsed => "Посмотри на карточку задания сверху: было одно время, стало другое. Сколько времени прошло между ними? Выбери ответ на карточке внизу. Если ошибёшься — ничего страшного: после двух попыток нужная карточка подсветится зелёным.",
        }
    }
}

/// Уровень сложности режима «Сколько прошло?» (3 ступени для детей с РАС):
/// Лёгкий — целые часы (+1/+2/+3), Средний — получасы и целые часы,
/// Сложный — интервалы с переходом через 12 часов, шаг 15/30 минут.
#[derive(Clone, Copy, PartialEq, Debug)]
enum ElapsedLevel {
    Easy,
    Medium,
    Hard,
}

impl ElapsedLevel {
    /// Короткая подпись для кнопки-переключателя (единый стиль «Шаг: ...»)
    fn label(&self) -> &'static str {
        match self {
            ElapsedLevel::Easy => "Лёгкий",
            ElapsedLevel::Medium => "Средний",
            ElapsedLevel::Hard => "Сложный",
        }
    }

    fn next(&self) -> Self {
        match self {
            ElapsedLevel::Easy => ElapsedLevel::Medium,
            ElapsedLevel::Medium => ElapsedLevel::Hard,
            ElapsedLevel::Hard => ElapsedLevel::Easy,
        }
    }
}

/// Уровень сложности режима «Время»: какие минуты встречаются в заданиях
#[derive(Clone, Copy, PartialEq, Debug)]
enum Difficulty {
    OnTheHour, // только ровные часы (:00)
    Halves,    // часы и половина (:00, :30)
    Quarters,  // четверти (:00, :15, :30, :45)
    FiveMin,   // шаг в 5 минут
}

impl Difficulty {
    /// Допустимые значения минут (индексы 0..11, умножаем на 5)
    fn minute_options(&self) -> &'static [u8] {
        match self {
            Difficulty::OnTheHour => &[0],
            Difficulty::Halves => &[0, 6],
            Difficulty::Quarters => &[0, 3, 6, 9],
            Difficulty::FiveMin => &[
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11,
            ],
        }
    }

    /// Короткая подпись для кнопки-переключателя
    fn label(&self) -> &'static str {
        match self {
            Difficulty::OnTheHour => "Шаг: 1 час",
            Difficulty::Halves => "Шаг: 30 мин",
            Difficulty::Quarters => "Шаг: 15 мин",
            Difficulty::FiveMin => "Шаг: 5 мин",
        }
    }

    fn next(&self) -> Self {
        match self {
            Difficulty::OnTheHour => Difficulty::Halves,
            Difficulty::Halves => Difficulty::Quarters,
            Difficulty::Quarters => Difficulty::FiveMin,
            Difficulty::FiveMin => Difficulty::OnTheHour,
        }
    }
}

/// Шаг обучалки: 1=часы, 2=минуты, 3=вместе, 4=мини-проверка
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
enum TutorialStep {
    Hours = 1,
    Minutes = 2,
    Together = 3,
    Quiz = 4,
}

// ---------- Состояние игры ----------
struct GameState {
    mode: Mode,
    hour_angle: f64,   // градусы, 0 = 12 часов
    minute_angle: f64, // градусы, 0 = 12 часов
    target_hour_idx: u8, // 0..11 (0 означает 12)
    target_min_idx: u8,  // 0..11 (умножаем на 5 => минуты)
    score: u32,
    message: Option<String>,
    dragging: Option<Hand>,
    hour_placed: bool,   // часовая стрелка уже установлена ребёнком
    minute_placed: bool, // минутная стрелка уже установлена

    // Анимация питомца (забег по башне): время старта, None = питомец в домике
    run_start: Option<f64>,
    pet: Pet,             // текущий питомец
    shown_hour: u8,      // который час показывают стрелки (режим WhatHour, 1..=12)
    answers_shown: bool, // показывать ли кнопки-ответы
    msg_until: Option<f64>, // момент (ms) автоскрытия сообщения — по реальному времени
    minute_hints: bool,     // показывать ли вокруг циферблата числа минут (00..55)

    // Обучалка «Обучение»: пример времени и текущий шаг (1..4)
    tut_hour: u8,   // 1..=12 — час примера
    tut_min: u8,    // 0 или 30 — минуты примера
    tut_step: u8,   // 1..=4 — текущий шаг обучалки
    tut_done: u32,  // сколько мини-проверок обучалки пройдено в сессии (для перехода к половинам)

    /// Уровень сложности режима «Время» (ровные часы -> половины -> четверти -> 5 мин)
    difficulty: Difficulty,
    /// Счётчик ошибок подряд в режиме «Время» (мягкая подсказка после 2)
    wrong_streak: u32,
    /// Мягкая подсказка активна: подсветить нужную цифру/деление на циферблате
    hint_active: bool,

    // ---------- Режим «Сколько прошло?» (§2 ROADMAP) ----------
    /// Уровень сложности: Лёгкий / Средний / Сложный
    elapsed_level: ElapsedLevel,
    /// Начальное время (минуты от 00:00, 0..719)
    elapsed_start_min: u32,
    /// Интервал в минутах (то, что нужно найти)
    elapsed_interval_min: u32,
    /// Целевое время = start + interval (минуты от 00:00, 0..719)
    elapsed_target_min: u32,
    /// Варианты ответа в минутах (4 шт., перемешаны)
    elapsed_options: [u32; 4],
    /// Индекс правильного варианта среди options
    elapsed_correct_idx: usize,
    /// Ошибки подряд в режиме «Прошло» (мягкая подсказка после 2)
    elapsed_wrong_streak: u32,
    /// Мягкая подсказка активна: правильная карточка зелёной рамкой
    elapsed_hint_active: bool,
    /// Пауза показа результата после верного ответа (1.0 сек)
    elapsed_next_round_at: Option<f64>,
    /// Колода (Shuffle Bag) интервалов — без повторов подряд
    elapsed_deck: Vec<u32>,
    /// Последний использованный интервал (для проверки «не подряд»)
    elapsed_last_interval: Option<u32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Hour,
    Minute,
}

// ---------- Приложение ----------
pub struct ClockApp {
    ctx: CanvasRenderingContext2d,
    state: GameState,
    rng: Rng,

    // Пружины стрелок (snap с отскоком при отпускании)
    hour_spring: Spring,
    minute_spring: Spring,

    // Сжатие кнопок-ответов при клике (упругий отклик). 6 слотов: 3 кнопки
    // «Который час?» / мини-проверки обучалки + 4 карточки режима «Прошло»
    btn_press: [f64; 6],

    // Мультяшные эффекты
    stars: Vec<StarParticle>,
    bell_shake: f64,
    hour_total_deg: f64,
    day_minutes: f64,
    sky_minutes: f64,

    /// Запрос на +1 к общему счёту звёзд (обрабатывает внешний App в tick)
    pub score_bump_requested: bool,

    /// Запрос возврата в главное меню (обрабатывает внешний App)
    pub menu_requested: bool,

    /// Запрос перерисовки после события (обрабатывает внешний App)
    pub redraw_requested: bool,

    /// Открыто ли модальное окно подсказки «Как играть?»
    show_help: bool,

    /// Время предыдущего кадра (для dt)
    last_frame_ms: f64,
}

impl ClockApp {
    /// Читает накопленный счётчик из localStorage (0 если пусто/ошибка)
    pub fn new(
        ctx: CanvasRenderingContext2d,
        _rng: &mut Rng,
    ) -> Result<Self, JsValue> {
        let mut app = Self {
            ctx,
            rng: Rng((js_sys::Date::now() as u32).max(1)),
            state: GameState {
                mode: Mode::SetTime,
                hour_angle: 0.0,
                minute_angle: 0.0,
                target_hour_idx: 0,
                target_min_idx: 0,
                score: 0,
                message: None,
                dragging: None,
                hour_placed: false,
                minute_placed: false,
                run_start: None,
                pet: Pet::Mouse,
                shown_hour: 0,
                answers_shown: false,
                msg_until: None,
                minute_hints: true,
                tut_hour: 3,
                tut_min: 0,
                tut_step: 1,
                tut_done: 0,
                difficulty: Difficulty::OnTheHour,
                wrong_streak: 0,
                hint_active: false,
                elapsed_level: ElapsedLevel::Easy,
                elapsed_start_min: 0,
                elapsed_interval_min: 60,
                elapsed_target_min: 60,
                elapsed_options: [60, 120, 180, 240],
                elapsed_correct_idx: 0,
                elapsed_wrong_streak: 0,
                elapsed_hint_active: false,
                elapsed_next_round_at: None,
                elapsed_deck: Vec::new(),
                elapsed_last_interval: None,
            },
            hour_spring: Spring::new(0.0),
            minute_spring: Spring::new(0.0),
            btn_press: [0.0; 6],
            stars: Vec::new(),
            bell_shake: 0.0,
            hour_total_deg: 0.0,
            day_minutes: 720.0,
            sky_minutes: 720.0,
            score_bump_requested: false,
            menu_requested: false,
            redraw_requested: false,
            show_help: false,
            last_frame_ms: js_sys::Date::now(),
        };
        app.new_target();
        Ok(app)
    }

    /// Угол (градусы, 0 = вверх/12 часов) -> точка на длине length от центра
    fn hand_end(&self, angle_deg: f64, length: f64) -> (f64, f64) {
        let rad = (angle_deg - 90.0).to_radians();
        (DIAL_CX + rad.cos() * length, DIAL_CY + rad.sin() * length)
    }

    /// Точки мыши -> угол от центра циферблата (0 = вверх)
    fn mouse_angle(&self, x: f64, y: f64) -> f64 {
        let mut a = (y - DIAL_CY).atan2(x - DIAL_CX).to_degrees() + 90.0;
        if a < 0.0 {
            a += 360.0;
        }
        a
    }

    fn dist_to_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
        let dx = bx - ax;
        let dy = by - ay;
        let len2 = dx * dx + dy * dy;
        if len2 < 1e-9 {
            return ((px - ax).powi(2) + (py - ay).powi(2)).sqrt();
        }
        let t = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
        let proj_x = ax + t * dx;
        let proj_y = ay + t * dy;
        ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt()
    }

    fn new_target(&mut self) {
        // Минуты — по уровню сложности; час случайный, без повтора подряд.
        // При ровных часах минутная стрелка на 12 — ребёнок не путается
        // с промежуточным положением часовой стрелки.
        let options = self.state.difficulty.minute_options();
        loop {
            let h = self.rng.range(1, 12); // 1..12 часов
            let h_idx = h % 12; // 12 -> 0
            if h_idx != self.state.target_hour_idx {
                self.state.target_hour_idx = h_idx;
                self.state.target_min_idx = options[self.rng.next_u32() as usize % options.len()];
                return;
            }
        }
    }

    /// Новый вопрос «который час?»: стрелки показывают случайный целый час
    fn new_what_hour(&mut self) {
        self.state.shown_hour = self.rng.range(1, 12);
        // Часовая стрелка на этот час, минутная — на 12 (ровно)
        let h_idx = self.state.shown_hour % 12;
        self.hour_spring.set_target(h_idx as f64 * 30.0);
        self.minute_spring.set_target(0.0);
        self.state.answers_shown = false;
    }

    // ---------- Режим «Сколько прошло?» (§2 ROADMAP) ----------

    /// Интервалы по уровню сложности (в минутах):
    /// Лёгкий — целые часы +1/+2/+3; Средний — получасы и целые часы;
    /// Сложный — шаг 15/30 минут с переходом через 12 часов.
    fn elapsed_intervals(level: ElapsedLevel) -> &'static [u32] {
        match level {
            ElapsedLevel::Easy => &[60, 120, 180],
            ElapsedLevel::Medium => &[30, 60, 90, 120],
            ElapsedLevel::Hard => &[15, 30, 45, 60, 90, 120],
        }
    }

    /// Извлечение интервала из колоды (Shuffle Bag): без повторов подряд
    fn elapsed_next_interval(&mut self) -> u32 {
        let intervals = Self::elapsed_intervals(self.state.elapsed_level);
        if self.state.elapsed_deck.is_empty() {
            self.state.elapsed_deck = intervals.to_vec();
            // Фишер–Йетс
            for i in (1..intervals.len()).rev() {
                let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
                self.state.elapsed_deck.swap(i, j);
            }
            // Верхний элемент не должен совпадать с последним использованным
            if intervals.len() > 1 {
                if let Some(last) = self.state.elapsed_last_interval {
                    if *self.state.elapsed_deck.last().unwrap() == last {
                        self.state.elapsed_deck.swap(0, intervals.len() - 1);
                    }
                }
            }
        }
        let v = self.state.elapsed_deck.pop().unwrap_or(60);
        self.state.elapsed_last_interval = Some(v);
        v
    }

    /// Новый раунд «Сколько прошло?»: интервал из колоды, случайное начало,
    /// 4 варианта ответа (правильный + 3 соседних), стрелки на начальное время.
    fn new_elapsed(&mut self) {
        let interval = self.elapsed_next_interval();
        // Случайное начало: кратно 5 минутам, чтобы стрелки стояли ровно
        let start = (self.rng.next_u32() % 144) * 5; // 0..715
        let target = (start + interval) % 720;

        // Варианты: правильный интервал + 3 соседних (уникальные, > 0)
        let mut opts = [interval, interval.saturating_add(60), interval.saturating_sub(30), interval.saturating_add(30)];
        // Нормализация: все > 0 и уникальные
        for o in opts.iter_mut() {
            if *o == 0 {
                *o = interval;
            }
        }
        let mut uniq: Vec<u32> = Vec::new();
        for o in opts.iter() {
            if !uniq.contains(o) {
                uniq.push(*o);
            }
        }
        // Добиваем до 4 уникальных соседними значениями
        let mut extra = interval.saturating_add(15);
        while uniq.len() < 4 {
            if !uniq.contains(&extra) {
                uniq.push(extra);
            }
            extra = extra.saturating_add(15);
            if extra == 0 {
                break;
            }
        }
        // Перемешиваем (Фишер–Йетс) по фактической длине (аудит: не паниковать
        // при uniq.len() != 4 — вариант ниже защищён get().unwrap_or)
        for i in (1..uniq.len()).rev() {
            let j = (self.rng.next_u32() % (i as u32 + 1)) as usize;
            uniq.swap(i, j);
        }
        let correct_idx = uniq.iter().position(|&o| o == interval).unwrap_or(0);

        self.state.elapsed_start_min = start;
        self.state.elapsed_interval_min = interval;
        self.state.elapsed_target_min = target;
        self.state.elapsed_options = [
            uniq.get(0).copied().unwrap_or(interval),
            uniq.get(1).copied().unwrap_or(interval),
            uniq.get(2).copied().unwrap_or(interval),
            uniq.get(3).copied().unwrap_or(interval),
        ];
        self.state.elapsed_correct_idx = correct_idx;
        self.state.elapsed_wrong_streak = 0;
        self.state.elapsed_hint_active = false;
        self.state.elapsed_next_round_at = None;

        // Стрелки на начальное время (пружина плавно доводит)
        let h_angle = (start as f64 / 60.0) * 30.0; // 30° за час
        let m_angle = (start % 60) as f64 * 6.0;
        self.hour_spring.set_target(h_angle);
        self.minute_spring.set_target(m_angle);

        // Озвучка задания: «Было X часов, стало Y часов. Сколько времени прошло?»
        let text = format!(
            "Было {}, стало {}. Сколько времени прошло?",
            Self::elapsed_time_words(start),
            Self::elapsed_time_words(target)
        );
        crate::common::speak(&text, Self::sound_on());
    }

    /// Время в минутах -> «X:XX» (цифровой формат для карточки задания)
    fn elapsed_time_text(min: u32) -> String {
        format!("{}:{:02}", min / 60, min % 60)
    }

    /// Время в минутах -> слова для озвучки («три часа», «два тридцать»)
    fn elapsed_time_words(min: u32) -> String {
        let h = min / 60;
        let m = min % 60;
        let hour_word = match h {
            0 => "двенадцать".to_string(),
            1 => "один".to_string(),
            2 => "два".to_string(),
            3 => "три".to_string(),
            4 => "четыре".to_string(),
            5 => "пять".to_string(),
            6 => "шесть".to_string(),
            7 => "семь".to_string(),
            8 => "восемь".to_string(),
            9 => "девять".to_string(),
            10 => "десять".to_string(),
            11 => "одиннадцать".to_string(),
            _ => "двенадцать".to_string(),
        };
        if m == 0 {
            format!("{} часов", hour_word)
        } else if m == 30 {
            format!("{} тридцать", hour_word)
        } else {
            format!("{} {}", hour_word, m)
        }
    }

    /// Интервал в минутах -> подпись варианта ответа («1 час», «30 мин», «1 ч 30 мин»)
    fn elapsed_option_label(min: u32) -> String {
        let h = min / 60;
        let m = min % 60;
        match (h, m) {
            (0, _) => format!("{} мин", min),
            (_, 0) if h == 1 => "1 час".to_string(),
            (_, 0) => format!("{} часа", h),
            (_, 30) if h == 1 => "1 ч 30 мин".to_string(),
            (_, 30) => format!("{} ч 30 мин", h),
            _ => format!("{} ч {} мин", h, m),
        }
    }

    /// Проверка нажатого варианта ответа (индекс 0..3)
    fn check_elapsed(&mut self, idx: usize) {
        if idx == self.state.elapsed_correct_idx {
            // Верно: +1 звезда, пауза 1.0с с зелёной подсветкой правильной карточки
            self.state.score += 1;
            self.state.elapsed_wrong_streak = 0;
            self.state.elapsed_hint_active = false;
            self.score_bump_requested = true;
            self.set_message("Отлично! ⭐");
            self.praise();
            self.spawn_victory_stars();
            self.bell_shake = 6.0;
            self.state.elapsed_next_round_at = Some(js_sys::Date::now() + 1000.0);
        } else {
            // Безошибочное обучение: после 2 ошибок — мягкая зелёная подсветка
            self.state.elapsed_wrong_streak += 1;
            if self.state.elapsed_wrong_streak >= 2 {
                self.state.elapsed_hint_active = true;
                self.set_message("Смотри на зелёную карточку!");
                crate::common::speak("Смотри на зелёную подсказку", Self::sound_on());
            } else {
                self.set_message("Попробуй ещё раз!");
                crate::common::speak("Попробуй ещё раз", Self::sound_on());
            }
        }
    }

    /// Новый пример для обучалки: сначала ровные часы (1:00..12:00),
    /// после 3 успешных мини-проверок в этой сессии — половины (1:30..12:30).
    /// Без повторов подряд. Прогресс — в session-счёте state.score.
    fn new_tutorial_example(&mut self) {
        let use_halves = self.state.tut_done >= 3;
        loop {
            let h = self.rng.range(1, 12); // 1..=12
            if h != self.state.tut_hour {
                self.state.tut_hour = h;
                break;
            }
        }
        self.state.tut_min = if use_halves { 30 } else { 0 };
        self.state.tut_step = 1; // всегда с шага 1: часы -> минуты -> вместе -> проверка
        // Стрелки примера: часовая на H (+0.5 при 30 мин), минутная на M
        let h_angle = ((self.state.tut_hour % 12) as f64) * 30.0 + (self.state.tut_min as f64) * 0.5;
        let m_angle = self.state.tut_min as f64 * 6.0;
        self.hour_spring.value = h_angle;
        self.hour_spring.target = h_angle;
        self.hour_spring.velocity = 0.0;
        self.minute_spring.value = m_angle;
        self.minute_spring.target = m_angle;
        self.minute_spring.velocity = 0.0;
        self.state.hour_angle = h_angle;
        self.state.minute_angle = m_angle;
    }

    /// Переход на следующий шаг обучалки (кнопка «Дальше →» / «Закрепить! →»)
    fn tutorial_next(&mut self) {
        if self.state.tut_step < 4 {
            self.state.tut_step += 1;
        }
        self.redraw_requested = true;
    }

    /// Ответ в мини-проверке обучалки: безошибочное обучение — правильная кнопка
    /// подсвечена, при нажатии +1 в общий счётчик, забег зверька и новый пример.
    fn tutorial_answer(&mut self, num: u8) {
        if num == self.state.tut_hour {
            self.state.score += 1;
            self.state.tut_done += 1;
            self.score_bump_requested = true;
            self.set_message("Отлично! ⭐");
            self.praise();
            self.spawn_victory_stars();
            self.bell_shake = 6.0;
            self.state.run_start = Some(js_sys::Date::now());
        } else {
            // softly: не «ошибка», а мягкая подсказка — правильный вариант зелёной рамкой
            crate::common::speak("Смотри на зелёную подсказку", Self::sound_on());
            self.set_message("Смотри на зелёную кнопку!");
        }
        self.redraw_requested = true;
    }

    fn target_text(&self) -> String {
        let hour_disp = if self.state.target_hour_idx == 0 {
            12
        } else {
            self.state.target_hour_idx as i32
        };
        format!("{}:{:02}", hour_disp, self.state.target_min_idx as u32 * 5)
    }

    fn current_text(&self) -> String {
        let h_idx = (self.state.hour_angle / 30.0).round() as i32 % 12;
        let m_idx = ((self.state.minute_angle / 30.0).round() as i32) % 12;
        let hour_disp = if h_idx == 0 { 12 } else { h_idx };
        format!("{}:{:02}", hour_disp, m_idx * 5)
    }

    // ---------- Отрисовка ----------

    /// Отладочная информация для автотестов
    pub fn debug_info(&self) -> String {
        format!(
            "mode={:?}|target={}|score={}|hour={:.1}|min={:.1}|msg={}",
            self.state.mode,
            self.target_text(),
            self.state.score,
            self.state.hour_angle,
            self.state.minute_angle,
            self.state.message.as_deref().unwrap_or("-")
        )
    }

    /// Точка входа от общего App: рисует часы с общими ресурсами
    pub fn draw_with(&mut self, shared: &mut crate::SharedRef) {
        // Кнопка «Меню» рисуется поверх — в самом конце
        self.draw_inner(shared);
        // Кнопка подсказки «?» рядом с «🏠» (единый App Bar)
        let ctx = self.ctx.clone();
        draw_help_button(&ctx);
        // Модальное окно подсказки — поверх всего
        if self.show_help {
            let help_text = self.state.mode.help_text();
            draw_help_modal(
                &ctx,
                "Как играть?",
                help_text,
            );
        }
        self.draw_menu_button();
    }

    fn draw_inner(&mut self, shared: &mut crate::SharedRef) {
        // Ассеты нужны только для отрисовки. SharedRef<'a>持有 &mut Assets,
        // а методы отрисовки требуют &Assets — безопасная ковариация
        // &mut T -> &T выполняется автоматически при передаче аргумента
        // (по аналогии с organs.rs), без unsafe-указателей.
        // Небо и земля (цвет неба зависит от времени суток в режиме «Покрутить»)
        {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str(&self.sky_color());
            ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
            // Трава — до самого низа экрана: башня с цоколем стоит на ней,
            // а не «висит» в воздухе (цоколь y=690..735 уходит за линию холмов)
            ctx.set_fill_style_str(&self.grass_color());
            ctx.fill_rect(0.0, 640.0, CANVAS_W, CANVAS_H - 640.0);
        }

        // Ночное небо: полумесяц и звёздочки с плавной прозрачностью (smoothstep)
        if self.state.mode == Mode::Sandbox && self.night_alpha() > 0.01 {
            self.draw_night_sky();
        }

        // Плывущие облака (общие для App)
        crate::menu::draw_clouds(shared);

        self.draw_top_buttons();
        // &mut Assets ковариантно приводится к &Assets при передаче — безопасно
        self.draw_tower(shared.assets);

        match self.state.mode {
            Mode::SetTime => self.draw_set_time(),
            Mode::WhatHour => self.draw_what_hour_mode(),
            Mode::Sandbox => self.draw_sandbox_mode(),
            Mode::Tutorial => self.draw_tutorial_mode(),
            Mode::Elapsed => self.draw_elapsed_mode(),
        }

        // Питомец рисуется поверх всего
        self.draw_mouse_character(shared.assets);

        // Звёзды-частицы при победе (поверх всего)
        self.draw_star_particles(shared.assets);

        // Жетонная доска «5 шагов до награды» — свободная нижняя зона под башней
        let ctx = self.ctx.clone();
        draw_token_board(&ctx, self.state.score, CANVAS_W / 2.0, 786.0);

        // Бейдж общего счёта звёзд (справа вверху)
        crate::menu::draw_score_badge(shared);
    }

    /// Тихий режим («Сенсорное спокойствие») — общий флаг из настроек App.
    /// В тихом режиме не спавнятся разлетающиеся частицы звёзд.
    fn quiet_mode() -> bool {
        crate::app_settings().0
    }

    /// Озвучка включена? (настройки App, снимок на кадр)
    fn sound_on() -> bool {
        crate::app_settings().1
    }

    /// Спокойная похвала при верном ответе: серия из 5 шагов завершена —
    /// «Ура! Пять звёзд! Отлично!», иначе — «Отлично!»
    fn praise(&self) {
        let new_score = self.state.score;
        if new_score > 0 && new_score % 5 == 0 {
            crate::common::speak("Ура! Пять звёзд! Отлично!", Self::sound_on());
        } else {
            crate::common::speak("Отлично!", Self::sound_on());
        }
    }

    /// Кнопка «🏠» в левом верхнем углу — единый App Bar (тактильная, без серой рамки)
    fn draw_menu_button(&mut self) {
        let ctx = self.ctx.clone();
        let (bx, by, bw, bh) = menu_button_rect();
        draw_tactile_card(&ctx, bx, by, bw, bh, 12.0, "#ffffff", "#cfd8dc");
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 20px Arial");
        let label = "🏠";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 7.0);
    }

    /// Облака рисуются общим App (см. lib.rs) — в clock не дублируем

    /// Звёзды-частицы при победе: разлетаются и гаснут (assets — общие)
    fn draw_star_particles(&mut self, assets: &Assets) {
        let ctx = self.ctx.clone();
        for p in self.stars.iter() {
            if p.life <= 0.0 {
                continue;
            }
            ctx.save();
            let _ = ctx.translate(p.x, p.y);
            let _ = ctx.rotate(p.rot.to_radians());
            let scale = ease_out_back(p.life.clamp(0.0, 1.0));
            if let Some(img) = assets.get("star") {
                let size = p.size * scale;
                let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(img, -size / 2.0, -size / 2.0, size, size);
            } else {
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, p.size * scale / 2.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#fbc02d");
                ctx.fill();
            }
            ctx.restore();
        }
    }

    fn draw_top_buttons(&mut self) {
        // Заголовок раздела в единой верхней панели App Bar (y=16..60):
        // центрируется в свободной области x=68..304 (draw_app_bar_title)
        draw_app_bar_title(&self.ctx, "Мои часы");

        // Единый сегментированный переключатель режимов (подложка-капсула +
        // активная вкладка #1976d2 с белым текстом). 5 вкладок: «Время»,
        // «Час?», «Крутить», «Учебник» и «Прошло» (§2 ROADMAP).
        let labels = ["Время", "Час?", "Крутить", "Учебник", "Прошло"];
        let active = match self.state.mode {
            Mode::SetTime => 0,
            Mode::WhatHour => 1,
            Mode::Sandbox => 2,
            Mode::Tutorial => 3,
            Mode::Elapsed => 4,
        };
        {
            let ctx = self.ctx.clone();
            draw_segmented_control(&ctx, &labels, active);
        }

        // Кнопка-переключатель подсказки минут «Минуты: Вкл/Выкл» (слева над башней)
        {
            let ctx = self.ctx.clone();
            let (bx, by, bw, bh) = minute_toggle_rect();
            let on = self.state.minute_hints;
            draw_tactile_card(&ctx, bx, by, bw, bh, 10.0,
                if on { "#455a64" } else { "#ffffff" },
                if on { "#263238" } else { "#cfd8dc" });
            ctx.set_fill_style_str(if on { "#ffffff" } else { "#37474f" });
            ctx.set_font("bold 13px Arial");
            let label = if on { "Минуты: Вкл" } else { "Минуты: Выкл" };
            let tw = text_width(&ctx, label);
            let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
        }

        // Кнопка-переключатель уровня сложности «Шаг: 1 час / 30 мин / 15 мин / 5 мин»
        // (справа над башней, под бейджем счёта) — только в режиме «Время»
        if self.state.mode == Mode::SetTime {
            let ctx = self.ctx.clone();
            let (bx, by, bw, bh) = difficulty_rect();
            draw_tactile_card(&ctx, bx, by, bw, bh, 10.0, "#e8f5e9", "#a5d6a7");
            ctx.set_fill_style_str("#1b5e20");
            ctx.set_font("bold 13px Arial");
            let label = self.state.difficulty.label();
            let tw = text_width(&ctx, &label);
            let _ = ctx.fill_text(&label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
        }

        // Кнопка-переключатель уровня «Лёгкий / Средний / Сложный» —
        // только в режиме «Прошло» (единая позиция difficulty_rect)
        if self.state.mode == Mode::Elapsed {
            let ctx = self.ctx.clone();
            let (bx, by, bw, bh) = difficulty_rect();
            draw_tactile_card(&ctx, bx, by, bw, bh, 10.0, "#e8f5e9", "#a5d6a7");
            ctx.set_fill_style_str("#1b5e20");
            ctx.set_font("bold 13px Arial");
            let label = self.state.elapsed_level.label();
            let tw = text_width(&ctx, &label);
            let _ = ctx.fill_text(&label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
        }

    }

    /// Часы-башня: крыша, корпус, циферблат, окно с маятником, дверь
    fn draw_tower(&mut self, assets: &Assets) {
        let ctx = self.ctx.clone();
        let left = TOWER_CX - TOWER_HW;
        let right = TOWER_CX + TOWER_HW;
        // Низ корпуса продлён до y=735 — за линию зелёных холмов, чтобы
        // башня уверенно стояла на земле (раньше низ был на y=668 и «висел»)
        let body_bottom = 735.0;

        // Тень башни на земле (под цоколем)
        ctx.begin_path();
        let _ = ctx.ellipse(TOWER_CX, body_bottom + 14.0, TOWER_HW + 30.0, 12.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#81c784");
        ctx.fill();

        // Корпус башни — тёплый песочно-кремовый камень сказочной ратуши
        ctx.set_fill_style_str("#f5ebd6");
        ctx.fill_rect(left, TOWER_TOP, TOWER_HW * 2.0, body_bottom - TOWER_TOP);

        // Мягкая рамка стен (тёплый песочный бордюр)
        ctx.set_stroke_style_str("#e0d0b0");
        ctx.set_line_width(3.0);
        ctx.begin_path();
        ctx.move_to(left + 1.5, TOWER_TOP);
        ctx.line_to(left + 1.5, body_bottom);
        ctx.stroke();
        ctx.begin_path();
        ctx.move_to(right - 1.5, TOWER_TOP);
        ctx.line_to(right - 1.5, body_bottom);
        ctx.stroke();

        // Декоративные камни по краям стен (вместо тёмной плотной кирпичной сетки):
        // два ряда аккуратных овальных камушков у левого и правого края
        let stone_rows = [TOWER_TOP + 40.0, TOWER_TOP + 130.0];
        for (row_i, sy) in stone_rows.iter().enumerate() {
            for side in 0..2 {
                let sx = if side == 0 { left + 16.0 } else { right - 16.0 };
                ctx.begin_path();
                let _ = ctx.ellipse(sx, *sy + row_i as f64 * 6.0, 9.0, 6.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#e8d9bd");
                ctx.fill();
                ctx.set_stroke_style_str("#d4c3a1");
                ctx.set_line_width(1.5);
                ctx.stroke();
            }
        }

        // Каменный цоколь-фундамент внизу: башня стоит на траве
        let plinth_top = 690.0;
        ctx.begin_path();
        round_rect(&ctx, left - 14.0, plinth_top, TOWER_HW * 2.0 + 28.0, body_bottom - plinth_top, 10.0);
        ctx.set_fill_style_str("#cfc4b4");
        ctx.fill();
        ctx.set_stroke_style_str("#9e9282");
        ctx.set_line_width(3.0);
        ctx.stroke();
        // Мягкий верхний бортик цоколя (тень под корпусом)
        ctx.begin_path();
        round_rect(&ctx, left - 14.0, plinth_top, TOWER_HW * 2.0 + 28.0, 8.0, 6.0);
        ctx.set_fill_style_str("#bdb09e");
        ctx.fill();

        // Крыша (конус, как у башни с часами) — тёплая терракота с выступающим
        // деревянным карнизом по нижнему краю
        let roof_apex_y = TOWER_TOP - ROOF_H;
        ctx.begin_path();
        ctx.move_to(left - 18.0, TOWER_TOP + 4.0);
        ctx.line_to(TOWER_CX, roof_apex_y);
        ctx.line_to(right + 18.0, TOWER_TOP + 4.0);
        ctx.close_path();
        ctx.set_fill_style_str("#c85a32");
        ctx.fill();
        ctx.set_stroke_style_str("#9e4526");
        ctx.set_line_width(3.0);
        ctx.stroke();
        // Выступающий деревянный карниз (тёмно-терракотовая планка под крышей)
        ctx.begin_path();
        round_rect(&ctx, left - 24.0, TOWER_TOP + 2.0, TOWER_HW * 2.0 + 48.0, 10.0, 4.0);
        ctx.set_fill_style_str("#a84a28");
        ctx.fill();
        ctx.set_stroke_style_str("#7e3a20");
        ctx.set_line_width(2.0);
        ctx.stroke();

        // Шпиль с колокольчиком (вибрирует при забеге питомца — bell_shake затухает)
        let shake_x = if self.bell_shake > 0.0 {
            // Вибрация: случайное смещение, затухающее со временем
            (js_sys::Date::now() * 0.05).sin() * self.bell_shake
        } else {
            0.0
        };
        ctx.begin_path();
        ctx.move_to(TOWER_CX, roof_apex_y);
        ctx.line_to(TOWER_CX + shake_x, roof_apex_y - 10.0);
        ctx.set_stroke_style_str("#7f8c8d");
        ctx.set_line_width(4.0);
        ctx.stroke();

        // Колокольчик: SVG-ассет с вибрацией, или жёлтый шарик-заглушка
        let bell_cx = TOWER_CX + shake_x;
        let bell_cy = roof_apex_y - 18.0;
        if let Some(img) = assets.get("bell") {
            let size = 26.0;
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(img, bell_cx - size / 2.0, bell_cy - size / 2.0, size, size);
        } else {
            ctx.begin_path();
            let _ = ctx.arc(bell_cx, bell_cy, 7.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#f1c40f");
            ctx.fill();
        }

        // Круги звуковой волны от колокольчика, когда питомец на вершине (t ≈ 0.5 забега)
        if let Some(t) = self.run_progress() {
            let dist_to_peak = (t - 0.5).abs();
            if dist_to_peak < 0.12 {
                // Волны расходятся от колокольчика: фаза зависит от времени
                for wave in 0..3 {
                    let phase = (js_sys::Date::now() / 400.0 + wave as f64 * 0.33) % 1.0;
                    let r = 10.0 + phase * 45.0;
                    let alpha = (1.0 - phase) * 0.5;
                    ctx.begin_path();
                    let _ = ctx.arc(bell_cx, bell_cy, r, 0.0, std::f64::consts::PI * 2.0);
                    ctx.set_stroke_style_str(&format!("rgba(255,193,7,{})", alpha));
                    ctx.set_line_width(2.5);
                    ctx.stroke();
                }
            }
        }

        // Циферблат: тонкий аккуратный ободок + светлый кремовый фон
        ctx.begin_path();
        let _ = ctx.arc(DIAL_CX, DIAL_CY, CLOCK_RADIUS + 18.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#a1887f");
        ctx.fill();

        // Светлый кремовый фон циферблата
        ctx.begin_path();
        let _ = ctx.arc(DIAL_CX, DIAL_CY, CLOCK_RADIUS + 11.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#fffdf7");
        ctx.fill();

        // Блик стекла: мягкая дуга сверху-слева (полупрозрачный белый овал)
        ctx.save();
        let _ = ctx.translate(DIAL_CX - 35.0, DIAL_CY - 45.0);
        let _ = ctx.rotate(-0.6);
        ctx.begin_path();
        let _ = ctx.ellipse(0.0, 0.0, 42.0, 18.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("rgba(255,255,255,0.35)");
        ctx.fill();
        ctx.restore();

        // Дверь внизу башни (арка) — в уровне цоколя, выше плашки «Сейчас:»
        let door_w = 56.0;
        let door_h = 78.0;
        let door_top = plinth_top - door_h;
        ctx.begin_path();
        ctx.move_to(TOWER_CX - door_w / 2.0, plinth_top);
        ctx.line_to(TOWER_CX - door_w / 2.0, door_top + door_w / 2.0);
        let _ = ctx.arc(TOWER_CX, door_top + door_w / 2.0, door_w / 2.0, std::f64::consts::PI, 0.0);
        ctx.line_to(TOWER_CX + door_w / 2.0, plinth_top);
        ctx.close_path();
        ctx.set_fill_style_str("#6d4c33");
        ctx.fill();
        ctx.set_stroke_style_str("#54381f");
        ctx.set_line_width(3.0);
        ctx.stroke();

        // Окно с маятником (между циферблатом и дверью)
        let win_cy = 505.0;
        let win_w = 74.0;
        let win_h = 110.0;
        ctx.begin_path();
        round_rect(&ctx, TOWER_CX - win_w / 2.0, win_cy - win_h / 2.0, win_w, win_h, 30.0);
        ctx.set_fill_style_str("#37474f");
        ctx.fill();

        // Маятник: покачивание зависит от времени (простые часы)
        let t = js_sys::Date::now() / 1000.0;
        let swing = (t * 2.0).sin() * 0.35; // ±0.35 рад
        let pivot_y = win_cy - win_h / 2.0 + 14.0;
        let len = 62.0;
        let bob_x = TOWER_CX + swing.sin() * len;
        let bob_y = pivot_y + swing.cos() * len;
        ctx.begin_path();
        ctx.move_to(TOWER_CX, pivot_y);
        ctx.line_to(bob_x, bob_y);
        ctx.set_stroke_style_str("#cfd8dc");
        ctx.set_line_width(3.0);
        ctx.stroke();
        ctx.begin_path();
        let _ = ctx.arc(bob_x, bob_y, 12.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#f1c40f");
        ctx.fill();
        ctx.set_stroke_style_str("#b7950b");
        ctx.set_line_width(2.0);
        ctx.stroke();

        // Рамка окна — тёплая золотисто-деревянная
        ctx.begin_path();
        round_rect(&ctx, TOWER_CX - win_w / 2.0, win_cy - win_h / 2.0, win_w, win_h, 30.0);
        ctx.set_stroke_style_str("#e2b04a");
        ctx.set_line_width(4.0);
        ctx.stroke();
    }

    /// Циферблат: 60 минутных рисок, цифры часов, минутные подсказки снаружи,
    /// стрелки (без башни — вызывается из режимов)
    fn draw_dial(&mut self) {
        let ctx = self.ctx.clone();

        // 60 тонких минутных рисок по краю циферблата (каждая 6°).
        // Часовые риски (каждые 30°) — чуть длиннее и темнее, чтобы отличались.
        for i in 0..60 {
            let angle = (i as f64 * 6.0 - 90.0).to_radians();
            let is_hour = i % 5 == 0;
            let (r1, r2) = if is_hour {
                (CLOCK_RADIUS - 10.0, CLOCK_RADIUS - 2.0)
            } else {
                (CLOCK_RADIUS - 6.0, CLOCK_RADIUS - 2.0)
            };
            let x1 = DIAL_CX + angle.cos() * r1;
            let y1 = DIAL_CY + angle.sin() * r1;
            let x2 = DIAL_CX + angle.cos() * r2;
            let y2 = DIAL_CY + angle.sin() * r2;
            ctx.begin_path();
            ctx.move_to(x1, y1);
            ctx.line_to(x2, y2);
            ctx.set_stroke_style_str(if is_hour { "#5d4037" } else { "#bcaaa4" });
            ctx.set_line_width(if is_hour { 2.0 } else { 1.0 });
            ctx.stroke();
        }

        // Цифры часов 1..12 на радиусе CLOCK_RADIUS - 25 (крупные, КРАСНЫЕ —
        // визуальная связка «короткая красная стрелка -> красные цифры часа»)
        for i in 1..=12 {
            let angle = (i as f64 * 30.0 - 90.0).to_radians();
            let tx = DIAL_CX + angle.cos() * (CLOCK_RADIUS - 25.0);
            let ty = DIAL_CY + angle.sin() * (CLOCK_RADIUS - 25.0);
            ctx.set_fill_style_str("#c62828"); // красный — в тон часовой стрелке
            ctx.set_font("bold 20px Arial");
            let s = format!("{}", i);
            let nw = text_width(&ctx, &s);
            let _ = ctx.fill_text(&s, tx - nw / 2.0, ty + 7.0);
        }

        // Минутные подсказки (00, 05, ... 55) — СНАРУЖИ ободка на радиусе
        // CLOCK_RADIUS + 28: внутри циферблата не тесно, связь «часы × 5 = минуты»
        // сохраняется. Синий цвет как у минутной стрелки (#1565c0), каждая цифра
        // — в светлой круглой плашке (r=13) с тонкой синей обводкой, чтобы не
        // сливались с крышей, кирпичами и маятником башни.
        if self.state.minute_hints {
            let ctx = self.ctx.clone();
            for i in 0..12 {
                let angle = (i as f64 * 30.0 - 90.0).to_radians();
                let tx = DIAL_CX + angle.cos() * (CLOCK_RADIUS + 28.0);
                let ty = DIAL_CY + angle.sin() * (CLOCK_RADIUS + 28.0);
                // Светлая круглая плашка под цифрой минут
                ctx.begin_path();
                let _ = ctx.arc(tx, ty - 4.0, 13.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("rgba(255,255,255,0.94)");
                ctx.fill();
                ctx.set_stroke_style_str("#1565c0");
                ctx.set_line_width(1.5);
                ctx.stroke();
                // Цифра минут — синим, в тон длинной минутной стрелке
                ctx.set_fill_style_str("#1565c0");
                ctx.set_font("bold 11px Arial");
                let s = format!("{:02}", i * 5);
                let nw = text_width(&ctx, &s);
                let _ = ctx.fill_text(&s, tx - nw / 2.0, ty + 0.5);
            }
        }

        self.draw_hands();
    }

    /// Стрелки с педагогическим цветовым кодированием «Стрелка ↔ Её цифры»:
    /// - короткая ЧАСОВАЯ — красная #e53935, широкая 13px, ~52% радиуса,
    ///   с выразительным наконечником-стрелкой (указывает на красные цифры часов);
    /// - длинная МИНУТНАЯ — синяя #1e88e5, узкая 6px, ~82% радиуса (доходит
    ///   до шкалы минут), с тонким наконечником (синие цифры минут в плашках);
    /// - многослойный центр оси: красный круг r=12 под часовой, синий r=7 под
    ///   минутной, светлая точка r=3 в самом центре — стрелки не сливаются
    ///   даже ровно на 12:00 (разная ширина, длина и двойной центр).
    fn draw_hands(&mut self) {
        let ctx = self.ctx.clone();

        // Сектор пройденного времени: от 12 часов до положения минутной стрелки,
        // полупрозрачный синий (цвет минутной стрелки) — доля часа считывается визуально
        let m_norm = self.state.minute_angle % 360.0;
        if m_norm > 0.5 {
            ctx.save();
            ctx.set_global_alpha(0.14);
            ctx.begin_path();
            ctx.move_to(DIAL_CX, DIAL_CY);
            let _ = ctx.arc(
                DIAL_CX,
                DIAL_CY,
                CLOCK_RADIUS - 14.0,
                -std::f64::consts::FRAC_PI_2,
                m_norm.to_radians() - std::f64::consts::FRAC_PI_2,
            );
            ctx.close_path();
            ctx.set_fill_style_str("#1e88e5");
            ctx.fill();
            ctx.restore();
        }

        // 1. Часовая стрелка — короткая, широкая, красная, с наконечником-стрелкой
        let h_color = if self.state.dragging == Some(Hand::Hour) { "#b71c1c" } else { "#e53935" };
        Self::draw_hour_hand(&ctx, self.state.hour_angle, h_color);

        // 2. Красный центральный круг часовой стрелки (r=12) — под минутной
        ctx.begin_path();
        let _ = ctx.arc(DIAL_CX, DIAL_CY, 12.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#c62828");
        ctx.fill();

        // 3. Минутная стрелка — длинная, узкая, синяя, с тонким наконечником
        let m_color = if self.state.dragging == Some(Hand::Minute) { "#0d47a1" } else { "#1e88e5" };
        Self::draw_minute_hand(&ctx, self.state.minute_angle, m_color);

        // 4. Синий центральный круг минутной стрелки (r=7) — поверх красного
        ctx.begin_path();
        let _ = ctx.arc(DIAL_CX, DIAL_CY, 7.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#1565c0");
        ctx.fill();

        // 5. Светлая точка в самом центре оси (r=3)
        ctx.begin_path();
        let _ = ctx.arc(DIAL_CX, DIAL_CY, 3.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#ffffff");
        ctx.fill();
    }

    /// Короткая часовая стрелка: красная, широкая (13px), ~52% радиуса,
    /// с выразительным наконечником-стрелкой. Рисуется от центра к углу angle.
    fn draw_hour_hand(ctx: &CanvasRenderingContext2d, angle_deg: f64, color: &str) {
        let len = CLOCK_RADIUS * 0.52; // ~52% радиуса — короткая
        let rad = (angle_deg - 90.0).to_radians();
        let dir_x = rad.cos();
        let dir_y = rad.sin();
        // Перпендикуляр для ширины основания
        let perp_x = -dir_y;
        let perp_y = dir_x;
        // Наконечник-стрелка: основание стрелки отступает на 16px от кончика
        let tip_x = DIAL_CX + dir_x * len;
        let tip_y = DIAL_CY + dir_y * len;
        let base_x = DIAL_CX + dir_x * (len - 16.0);
        let base_y = DIAL_CY + dir_y * (len - 16.0);
        // Треугольный наконечник (широкий — выразительный указатель)
        ctx.begin_path();
        ctx.move_to(tip_x, tip_y);
        ctx.line_to(base_x + perp_x * 9.0, base_y + perp_y * 9.0);
        ctx.line_to(base_x - perp_x * 9.0, base_y - perp_y * 9.0);
        ctx.close_path();
        ctx.set_fill_style_str(color);
        ctx.fill();
        // Широкая стержневая часть (13px) от центра до основания наконечника
        ctx.begin_path();
        ctx.move_to(DIAL_CX, DIAL_CY);
        ctx.line_to(base_x, base_y);
        ctx.set_stroke_style_str(color);
        ctx.set_line_width(13.0);
        ctx.set_line_cap("round".into());
        ctx.stroke();
    }

    /// Длинная минутная стрелка: синяя, узкая (6px), ~82% радиуса (доходит
    /// до шкалы минут), с тонким наконечником-стрелкой.
    fn draw_minute_hand(ctx: &CanvasRenderingContext2d, angle_deg: f64, color: &str) {
        let len = CLOCK_RADIUS * 0.82; // ~82% радиуса — доходит до минутной шкалы
        let rad = (angle_deg - 90.0).to_radians();
        let dir_x = rad.cos();
        let dir_y = rad.sin();
        let perp_x = -dir_y;
        let perp_y = dir_x;
        // Тонкий наконечник: основание отступает на 12px от кончика
        let tip_x = DIAL_CX + dir_x * len;
        let tip_y = DIAL_CY + dir_y * len;
        let base_x = DIAL_CX + dir_x * (len - 12.0);
        let base_y = DIAL_CY + dir_y * (len - 12.0);
        ctx.begin_path();
        ctx.move_to(tip_x, tip_y);
        ctx.line_to(base_x + perp_x * 5.0, base_y + perp_y * 5.0);
        ctx.line_to(base_x - perp_x * 5.0, base_y - perp_y * 5.0);
        ctx.close_path();
        ctx.set_fill_style_str(color);
        ctx.fill();
        // Узкий стержень (6px) от центра до основания наконечника
        ctx.begin_path();
        ctx.move_to(DIAL_CX, DIAL_CY);
        ctx.line_to(base_x, base_y);
        ctx.set_stroke_style_str(color);
        ctx.set_line_width(6.0);
        ctx.set_line_cap("round".into());
        ctx.stroke();
    }

    /// Прогресс забега мышки 0.0..1.0 (или None, если она дома)
    fn run_progress(&self) -> Option<f64> {
        self.state.run_start.map(|start| {
            let now = js_sys::Date::now();
            ((now - start) / RUN_MS).clamp(0.0, 1.0)
        })
    }

    /// Маршрут мышки из НОРКИ по граням башни и обратно (прогресс t 0..1 -> координаты):
    /// 0.00-0.38:出场 из норки и подъём по ЛЕВОЙ боковой грани
    /// 0.38-0.52: левый скат крыши к вершине
    /// 0.52-0.66: правый скат крыши вниз к краю
    /// 0.66-0.88: спуск по ПРАВОЙ боковой грани до нижнего правого угла
    /// 0.88-1.00:沿 земли обратно в НОРКУ
    fn mouse_path_point(&self, t: f64) -> (f64, f64, f64) {
        // Норка: ровно на уровне стыка цоколя и травы (y≈725), у ЛЕВОЙ части башни
        let burrow = (TOWER_CX - TOWER_HW + 35.0, 725.0);

        // Углы стены/крыши (снаружи, «по граням»)
        let wall_l_top = (TOWER_CX - TOWER_HW - 8.0, TOWER_TOP - 2.0);
        let roof_apex = (TOWER_CX, TOWER_TOP - ROOF_H + 6.0);
        let wall_r_top = (TOWER_CX + TOWER_HW + 8.0, TOWER_TOP - 2.0);
        let wall_r_bottom = (TOWER_CX + TOWER_HW + 8.0, 735.0); // низ корпуса башни

        // Угол «нос по направлению движения»: nose_dir = (-sin a, cos a)
        let run_angle = |dx: f64, dy: f64| -> f64 {
            (-dx).atan2(dy).to_degrees()
        };

        if t < 0.38 {
            // Выход из норки и подъём по ЛЕВОЙ грани
            let p = t / 0.38;
            let x = burrow.0 + (wall_l_top.0 - burrow.0) * p;
            let y = burrow.1 + (wall_l_top.1 - burrow.1) * p;
            (x, y, run_angle(wall_l_top.0 - burrow.0, wall_l_top.1 - burrow.1))
        } else if t < 0.52 {
            // Левый скат крыши: от края к вершине
            let p = (t - 0.38) / 0.14;
            let x = wall_l_top.0 + (roof_apex.0 - wall_l_top.0) * p;
            let y = wall_l_top.1 + (roof_apex.1 - wall_l_top.1) * p;
            (x, y, run_angle(roof_apex.0 - wall_l_top.0, roof_apex.1 - wall_l_top.1))
        } else if t < 0.66 {
            // Правый скат крыши: от вершины к краю
            let p = (t - 0.52) / 0.14;
            let x = roof_apex.0 + (wall_r_top.0 - roof_apex.0) * p;
            let y = roof_apex.1 + (wall_r_top.1 - roof_apex.1) * p;
            (x, y, run_angle(wall_r_top.0 - roof_apex.0, wall_r_top.1 - roof_apex.1))
        } else if t < 0.88 {
            // Спуск по ПРАВОЙ грани вниз до нижнего правого угла
            let p = (t - 0.66) / 0.22;
            let x = wall_r_top.0 + (wall_r_bottom.0 - wall_r_top.0) * p;
            let y = wall_r_top.1 + (wall_r_bottom.1 - wall_r_top.1) * p;
            (x, y, run_angle(0.0, 1.0)) // нос вниз
        } else {
            //沿 земли обратно в норку
            let p = (t - 0.88) / 0.12;
            let x = wall_r_bottom.0 + (burrow.0 - wall_r_bottom.0) * p;
            let y = wall_r_bottom.1 + (burrow.1 - wall_r_bottom.1) * p;
            (x, y, run_angle(burrow.0 - wall_r_bottom.0, 0.0)) // нос влево
        }
    }

    /// Питомец: в домике или бежит по маршруту
    fn draw_mouse_character(&mut self, assets: &Assets) {
        let ctx = self.ctx.clone();
        let (x, y, angle_deg) = match self.run_progress() {
            None => {
                // Сидит в домике (полушарик торчит) — на стыке цоколя и травы
                let burrow_x = TOWER_CX - TOWER_HW + 35.0;
                let burrow_y = 725.0;
                draw_burrow(&ctx, burrow_x, burrow_y);
                (burrow_x, burrow_y - 6.0, 0.0)
            }
            Some(t) => {
                let (px, py, pa) = self.mouse_path_point(t);
                // Мультяшный забег: подпрыгивание + squash & stretch.
                // Прыжок — синусоида по t (несколько прыж за забег),
                // squash при приземлении, stretch в верхней точке.
                let jump_phase = (t * 8.0 * std::f64::consts::PI).sin(); // 4 полных прыжка
                let bounce = jump_phase.abs() * 12.0; // высота прыжка до 12px
                (px, py - bounce, pa + jump_phase * 6.0) // лёгкий наклон в прыжке
            }
        };
        draw_pet_image(&ctx, assets, x, y, angle_deg, self.state.pet);
    }

    fn draw_set_time(&mut self) {
        // Задание — спокойная тактильная карточка на строке настроек (y=124..158),
        // по центру между кнопками «Минуты» слева и «Шаг: ...» справа
        self.draw_task_card(&format!("⏰ {}", self.target_text()));

        self.draw_dial();

        // Мягкая подсказка: после 2 ошибок подряд подсветить нужную цифру часа
        // и минутное деление — ребёнок сам довёл стрелку до цели
        if self.state.hint_active {
            let h_angle = (self.state.target_hour_idx as f64) * 30.0;
            let m_angle = (self.state.target_min_idx as f64) * 30.0;
            // Ореол на нужной цифре часа (синий — цвет часовой стрелки)
            self.draw_halo(h_angle, CLOCK_RADIUS - 30.0, "#1565c0");
            // Ореол на минутном делении (зелёный — цвет минутной стрелки)
            self.draw_halo(m_angle, 86.0, "#2e7d32");
        }

        // Текущее время — в рамке-бейдже на траве под башней
        self.draw_badge(&format!("Сейчас: {}", self.current_text()), 697.0, "#1565c0", "#e3f2fd"); // сдвинут вниз на 25px — не наезжает на норку и хвост

        // Жетонная доска рисуется в draw_inner на единой позиции y=786
        self.draw_message(758.0);

        // Инструкция
        {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str("#1b5e20"); // тёмно-зелёная — читается на траве
            ctx.set_font("14px Arial");
            let hint = "Возьми стрелку мышкой и поверни к нужному времени";
            let hw = text_width(&ctx, hint);
            let _ = ctx.fill_text(hint, TOWER_CX - hw / 2.0, 758.0);
        }
    }

    fn draw_what_hour_mode(&mut self) {
        // Задание — спокойная тактильная карточка на строке настроек (y=124..158)
        self.draw_task_card("Который час?");

        // Стрелки показывают время (установлено в new_what_hour)
        self.draw_dial();

        // Кнопки-ответы с числами — видны всегда, никаких ударов/кругов
        self.draw_answer_buttons();

        // Сообщение (жетонная доска рисуется в draw_inner на единой позиции y=786)
        if self.state.message.is_some() {
            self.draw_message(758.0);
        } else {
            // Инструкция вместо сообщения (не наезжают)
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str("#1b5e20"); // тёмно-зелёная — читается на траве
            ctx.set_font("14px Arial");
            let hint = "Посмотри на стрелки и выбери который сейчас час";
            let hw = text_width(&ctx, hint);
            let _ = ctx.fill_text(hint, TOWER_CX - hw / 2.0, 758.0);
        }
    }

    /// Режим «Сколько прошло?» (§2 ROADMAP): карточка задания сверху
    /// («Было X:XX → Сколько прошло до Y:XX?»), сектор пройденного интервала
    /// на циферблате и сетка 2×2 из 4 крупных тактильных вариантов ответа.
    fn draw_elapsed_mode(&mut self) {
        // Задание — карточка на строке настроек (y=124..158)
        let start_text = Self::elapsed_time_text(self.state.elapsed_start_min);
        let target_text = Self::elapsed_time_text(self.state.elapsed_target_min);
        self.draw_task_card(&format!("⏳ {} → {}", start_text, target_text));

        // Циферблат со стрелками на начальном времени + сектор пройденного интервала
        self.draw_dial();
        self.draw_elapsed_sector();

        // Сетка 2×2 вариантов ответа (крупные тактильные карточки над холмами)
        self.draw_elapsed_options();

        // Сообщение или инструкция (жетонная доска рисуется в draw_inner на y=786)
        if self.state.message.is_some() {
            self.draw_message(758.0);
        } else {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str("#1b5e20"); // тёмно-зелёная — читается на траве
            ctx.set_font("14px Arial");
            let hint = "Сколько времени прошло? Выбери ответ";
            let hw = text_width(&ctx, hint);
            let _ = ctx.fill_text(hint, TOWER_CX - hw / 2.0, 758.0);
        }
    }

    /// Сектор пройденного интервала: от начального времени до целевого —
    /// мягкая зелёная дуга на циферблате (цвет минутной стрелки #2e7d32).
    fn draw_elapsed_sector(&mut self) {
        let ctx = self.ctx.clone();
        let start_angle = (self.state.elapsed_start_min as f64 / 60.0) * 30.0;
        let sweep = self.state.elapsed_interval_min as f64 * 6.0; // 6° за минуту
        if sweep <= 0.5 {
            return;
        }
        ctx.save();
        ctx.set_global_alpha(0.22);
        ctx.begin_path();
        ctx.move_to(DIAL_CX, DIAL_CY);
        let _ = ctx.arc(
            DIAL_CX,
            DIAL_CY,
            CLOCK_RADIUS - 14.0,
            start_angle.to_radians() - std::f64::consts::FRAC_PI_2,
            (start_angle + sweep).to_radians() - std::f64::consts::FRAC_PI_2,
        );
        ctx.close_path();
        ctx.set_fill_style_str("#2e7d32");
        ctx.fill();
        ctx.restore();
    }

    /// Сетка 2×2 из 4 крупных тактильных карточек-вариантов ответа.
    /// Подсветки: elapsed_hint_active — правильная карточка зелёной рамкой;
    /// во время паузы верного ответа — тоже зелёная рамка.
    fn draw_elapsed_options(&mut self) {
        let ctx = self.ctx.clone();
        for i in 0..4 {
            let (bx, by, bw, bh) = elapsed_option_rect(i);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.08;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            // Тактильная белая карточка без серой рамки
            draw_tactile_card(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0, "#ffffff", "#cfd8dc");
            let is_hint = self.state.elapsed_hint_active && i == self.state.elapsed_correct_idx;
            let is_pause_correct = self.state.elapsed_next_round_at.is_some() && i == self.state.elapsed_correct_idx;
            if is_hint || is_pause_correct {
                ctx.begin_path();
                round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0);
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
                ctx.stroke();
            }
            // Подпись варианта («1 час», «30 мин», «1 ч 30 мин»)
            let label = Self::elapsed_option_label(self.state.elapsed_options[i]);
            ctx.set_fill_style_str("#e65100");
            let font_size = if label.chars().count() > 8 { 17 } else { 24 };
            ctx.set_font(&format!("bold {}px Arial", font_size));
            draw_wrapped_text(&ctx, &label, 0.0, bh / 2.0 - 26.0, bw - 16.0, 20.0);
            ctx.restore();
        }
    }

    fn draw_sandbox_mode(&mut self) {
        // Циферблат со стрелками (свободное вращение, без проверок)
        self.draw_dial();

        // Бейдж с цифровым временем в реальном времени (03:00, 14:30 и т.д.)
        let time_text = self.sandbox_time_text();
        self.draw_badge(&time_text, 697.0, "#1565c0", "#e3f2fd");

        // Подпись времени суток словами: «Утро», «День», «Вечер», «Ночь»
        let daypart = self.day_part_label();
        {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str("#1b5e20"); // тёмно-зелёная — читается на траве
            ctx.set_font("bold 16px Arial");
            let tw = text_width(&ctx, &daypart);
            let _ = ctx.fill_text(&daypart, TOWER_CX - tw / 2.0, 745.0);
        }

        // Инструкция
        {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str("#1b5e20");
            ctx.set_font("14px Arial");
            let hint = "Крути стрелки — посмотри, как меняётся время";
            let hw = text_width(&ctx, hint);
            let _ = ctx.fill_text(hint, TOWER_CX - hw / 2.0, 758.0);
        }
    }

    /// Цифровое время в свободном режиме: часы по положением часовой стрелки (0..23),
    /// минуты — по минутной. Формат «03:00», «14:30».
    fn sandbox_time_text(&self) -> String {
        // Часовая стрелка делает 2 оборота за 24 часа. Накопленный поворот
        // (hour_total_deg) хранит, сколько раз стрелка прошла вокруг — это и есть
        // «первый/второй полдень». Старт отсчёта: 12:00 (hour_angle=0).
        let hour_24 = ((self.hour_total_deg / 30.0).round() as i32 % 24 + 24) % 24;
        let min_idx = ((self.state.minute_angle / 30.0).round() as i32) % 12;
        // Показываем 12 как «00» только в полночь; sonst как есть (12:00 = полдень)
        format!("{:02}:{:02}", hour_24, min_idx * 5)
    }

    /// Небо «день» ли сейчас (по положению часовой стрелки в свободном режиме)
    #[allow(dead_code)]
    fn sky_is_day(&self) -> bool {
        // День: 7:00–18:59 (по накопленному повороту часовой стрелки)
        let hour_24 = ((self.hour_total_deg / 30.0).round() as i32 % 24 + 24) % 24;
        matches!(hour_24, 7..=18)
    }

    /// Подпись времени суток словами по положению часовой стрелки
    fn day_part_label(&self) -> String {
        let hour_24 = ((self.hour_total_deg / 30.0).round() as i32 % 24 + 24) % 24;
        match hour_24 {
            5..=10 => "Утро".to_string(),
            11..=16 => "День".to_string(),
            17..=21 => "Вечер".to_string(),
            _ => "Ночь".to_string(),
        }
    }

    /// Ночь ли сейчас (по накопленному повороту часовой стрелки)
    #[allow(dead_code)]
    fn sky_is_night(&self) -> bool {
        let hour_24 = ((self.hour_total_deg / 30.0).round() as i32 % 24 + 24) % 24;
        matches!(hour_24, 22..=23 | 0..=4)
    }

    /// Плавный smoothstep: 0 при x<=edge0, 1 при x>=edge1, плавно между
    fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
        let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Прозрачность ночных элементов (звёзды/луна) 0..1 от сглаженных sky_minutes:
    /// плавно гаснет на рассвете (5:00-7:00) и загорается на закате (19:00-21:30).
    /// Никаких жёстких порогов — только smoothstep, мерцания не будет.
    fn night_alpha(&self) -> f64 {
        if self.state.mode != Mode::Sandbox {
            return 0.0;
        }
        let m = self.sky_minutes; // 0..1440
        // Ночь горит: 21:30 (1290) .. 05:00 (300) через полночь
        // Восход: гаснет 300..420 (5:00-7:00). Закат: загорается 1170..1290 (19:30-21:30)
        let morning = 1.0 - Self::smoothstep(300.0, 420.0, m); // 1 ночью/ранним утром -> 0 днём
        let evening = Self::smoothstep(1170.0, 1290.0, m);      // 0 днём -> 1 вечером
        // Утроactивно: если сейчас ночь (m<300 или m>1290) — единица; иначе максимум из фаз
        let deep_night = if m < 300.0 || m > 1290.0 { 1.0 } else { 0.0 };
        morning.max(evening).max(deep_night)
    }

    /// Цвет неба: плавная RGB-интерполяция ключевых фаз от сглаженных sky_minutes.
    /// Ключи (минуты суток -> цвет): 0 ночь, 360 раннее утро, 540 день,
    /// 1080 закат, 1230 сумерки, 1350 ночь. Линейная интерполяция между соседями.
    fn sky_color(&self) -> String {
        // Только в режиме «Покрутить» небо меняется; в остальных режимах — ясный день
        if self.state.mode != Mode::Sandbox {
            return "#dbeefe".to_string();
        }
        let m = self.sky_minutes;
        // Ключевые точки: (минута, R, G, B)
        let keys: [(f64, f64, f64, f64); 6] = [
            (0.0, 26.0, 35.0, 126.0),     // полночь — тёмно-синее #1a237e
            (360.0, 207.0, 232.0, 252.0), // 6:00 раннее утро #cfe8fc
            (540.0, 179.0, 229.0, 252.0), // 9:00 день #b3e5fc
            (1080.0, 255.0, 205.0, 178.0),// 18:00 закат #ffcdb2
            (1230.0, 159.0, 168.0, 218.0),// 20:30 сумерки #9fa8da
            (1440.0, 26.0, 35.0, 126.0),  // следующая полночь — снова тёмно-синее
        ];
        // Находим сегмент и интерполируем
        for w in keys.windows(2) {
            if m >= w[0].0 && m <= w[1].0 {
                let t = (m - w[0].0) / (w[1].0 - w[0].0);
                let r = (w[0].1 + (w[1].1 - w[0].1) * t).round() as u8;
                let g = (w[0].2 + (w[1].2 - w[0].2) * t).round() as u8;
                let b = (w[0].3 + (w[1].3 - w[0].3) * t).round() as u8;
                return format!("rgb({},{},{})", r, g, b);
            }
        }
        "#dbeefe".to_string()
    }

    /// Цвет травы: плавно темнеет к ночи от сглаженных sky_minutes
    fn grass_color(&self) -> String {
        if self.state.mode != Mode::Sandbox {
            return "#a5d6a7".to_string();
        }
        let a = self.night_alpha(); // 0 день .. 1 ночь
        let r = (165.0 + (74.0 - 165.0) * a).round() as u8;
        let g = (214.0 + (124.0 - 214.0) * a).round() as u8;
        let b = (167.0 + (79.0 - 167.0) * a).round() as u8;
        format!("rgb({},{},{})", r, g, b)
    }

    /// Ночное небо: полумесяц и 5 звёздочек. Прозрачность строго от night_alpha()
    /// (сглаженные sky_minutes + smoothstep) — никаких резких порогов и мерцания.
    fn draw_night_sky(&mut self) {
        let ctx = self.ctx.clone();
        let alpha = self.night_alpha();

        // Полумесяц слева вверху: рисуем двумя дугами (основной круг + «вырез» цветом неба).
        // Вырез делаем с той же альфой, чтобы на плавном фоне не было ступенек.
        ctx.save();
        ctx.set_global_alpha(alpha);
        ctx.begin_path();
        let _ = ctx.arc(70.0, 85.0, 26.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#fff9c4");
        ctx.fill();
        // Вырез серпа: цвет неба С той же альфой — на плавном фоне не будет ступенек
        ctx.begin_path();
        let _ = ctx.arc(80.0, 77.0, 22.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str(&self.sky_color());
        ctx.fill();
        ctx.restore();

        // 5 звёздочек: альфа = night_alpha * лёгкое пульсирование (плавно, без скачков)
        let stars_pos = [(150.0, 70.0), (230.0, 140.0), (300.0, 60.0), (390.0, 140.0), (40.0, 165.0)];
        for (i, (sx, sy)) in stars_pos.iter().enumerate() {
            let twinkle = ((js_sys::Date::now() / 600.0 + i as f64) % std::f64::consts::PI).sin().abs();
            let r = 1.5 + twinkle * 1.5;
            let a = (alpha * (0.6 + 0.4 * twinkle)).clamp(0.0, 1.0);
            ctx.begin_path();
            let _ = ctx.arc(*sx, *sy, r, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str(&format!("rgba(255,249,196,{:.3})", a));
            ctx.fill();
        }
    }

    /// Рамка-бейдж с текстом по центру (y — вертикальный центр бейджа)
    fn draw_badge(&mut self, text: &str, cy: f64, text_color: &str, bg_color: &str) {
        self.draw_badge_sized(text, cy, text_color, bg_color, 21.0);
    }

    /// Спокойная тактильная карточка задания на строке настроек (y=124..158):
    /// белая карточка с мягким бортиком-тенью, по центру между кнопками «Минуты»
    /// слева и «Шаг: ...» справа. Не касается ни кнопок по бокам, ни колокольчика.
    fn draw_task_card(&mut self, text: &str) {
        let ctx = self.ctx.clone();
        let (bx, by, bw, bh) = (138.0, 124.0, 144.0, 34.0);
        draw_tactile_card(&ctx, bx, by, bw, bh, 10.0, "#ffffff", "#cfd8dc");
        // Двухцветное время «X:XX»: часы — красным (в тон короткой часовой
        // стрелке), двоеточие — тёмно-серым, минуты — синим (в тон длинной
        // минутной стрелке). Ребёнок сразу видит: красная цифра = красная
        // стрелка, синяя цифра = синяя стрелка.
        Self::draw_two_tone_time(&ctx, text, bx + bw / 2.0, by + bh / 2.0 + 6.0, 16);
    }

    /// Двухцветная цифровая плашка времени «H:MM»: часы — красные #c62828,
    /// двоеточие — тёмно-серое, минуты — синие #1565c0. Текст центрируется
    /// по cx (вертикальный baseline — y).
    fn draw_two_tone_time(ctx: &CanvasRenderingContext2d, text: &str, cx: f64, y: f64, font_size: u32) {
        let font = format!("bold {}px Arial", font_size);
        ctx.set_font(&font);
        // Разбиваем «H:MM» на часы / двоеточие / минуты
        let (hour_s, colon_s, min_s) = match text.find(':') {
            Some(pos) => (&text[..pos], ":", &text[pos + 1..]),
            None => (text, "", ""),
        };
        let hw = text_width(ctx, hour_s);
        let cw = text_width(ctx, colon_s);
        let mw = text_width(ctx, min_s);
        let total = hw + cw + mw;
        let mut x = cx - total / 2.0;
        ctx.set_fill_style_str("#c62828"); // часы — красные
        let _ = ctx.fill_text(hour_s, x, y);
        x += hw;
        ctx.set_fill_style_str("#37474f"); // двоеточие — тёмно-серое
        let _ = ctx.fill_text(colon_s, x, y);
        x += cw;
        ctx.set_fill_style_str("#1565c0"); // минуты — синие
        let _ = ctx.fill_text(min_s, x, y);
    }

    fn draw_badge_sized(&mut self, text: &str, cy: f64, text_color: &str, bg_color: &str, font_size: f64) {
        let ctx = self.ctx.clone();
        ctx.set_font(&format!("bold {}px Arial", font_size));
        let tw = text_width(&ctx, text);
        let bw = tw + 36.0;
        let bh = font_size + 15.0;
        let bx = TOWER_CX - bw / 2.0;
        ctx.begin_path();
        round_rect(&ctx, bx, cy - bh / 2.0, bw, bh, 14.0);
        ctx.set_fill_style_str(bg_color);
        ctx.fill();
        ctx.set_stroke_style_str(text_color);
        ctx.set_line_width(2.5);
        ctx.stroke();
        // Двухцветное время внутри бейджа: часы красные, минуты синие
        Self::draw_two_tone_time(&ctx, text, TOWER_CX, cy + font_size * 0.38, font_size as u32);
    }

    // ---------- Режим «Обучение» ----------

    /// Полный режим обучалки: циферблат с примером, подсветка по шагу, кнопка/проверка внизу
    fn draw_tutorial_mode(&mut self) {
        let ctx = self.ctx.clone();
        // Заголовок — спокойная тактильная карточка на строке настроек (y=124..158)
        self.draw_task_card("Обучение");

        // Циферблат: в обучалке минутные подсказки не нужны — рисуем напрямую
        self.draw_dial();

        // Подсветка стрелок и цифр по шагу + текст/кнопка внизу
        match self.state.tut_step {
            1 => self.draw_tutorial_hours(),
            2 => self.draw_tutorial_minutes(),
            3 => self.draw_tutorial_together(),
            _ => self.draw_tutorial_quiz(),
        }

        // Легенда «Часы / Минуты» — цветовая связка стрелок и цифр
        self.draw_hand_legend();

        // Питомец в домике во время обучалки (забег запускается только на верном ответе)
        let _ = ctx;
    }

    /// Пульсирующий ореол вокруг точки (угол, радиус) — мягкое свечение для подсветки
    fn draw_halo(&mut self, angle_deg: f64, radius: f64, color: &str) {
        let ctx = self.ctx.clone();
        // Пульс по реальному времени: 0.75..1.0 — плавное «дыхание», без резких скачков
        let pulse = 0.85 + 0.15 * ((js_sys::Date::now() / 500.0) % std::f64::consts::PI).sin();
        let (ex, ey) = self.hand_end(angle_deg, radius);
        ctx.save();
        ctx.set_global_alpha(0.35 * pulse);
        ctx.begin_path();
        let _ = ctx.arc(ex, ey, 14.0 * pulse, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str(color);
        ctx.fill();
        // Второе, более широкое кольцо — мягкость
        ctx.set_global_alpha(0.15 * pulse);
        ctx.begin_path();
        let _ = ctx.arc(ex, ey, 22.0 * pulse, 0.0, std::f64::consts::PI * 2.0);
        ctx.fill();
        ctx.restore();
    }

    /// Шаг 1 (Часы): минутная стрелка полупрозрачна, часовая + цифра часа в оранжевом ореоле
    fn draw_tutorial_hours(&mut self) {
        let h_angle = ((self.state.tut_hour % 12) as f64) * 30.0;
        let m_angle = self.state.tut_min as f64 * 6.0;
        self.draw_tutorial_hands(h_angle, m_angle, true, false);

        // Ореол на конце часовой стрелки и на цифре часа
        self.draw_halo(h_angle, HOUR_HAND_LEN, "#ff9800");
        let ctx = self.ctx.clone();
        let digit_angle = (h_angle - 90.0).to_radians();
        let dx = DIAL_CX + digit_angle.cos() * (CLOCK_RADIUS - 30.0);
        let dy = DIAL_CY + digit_angle.sin() * (CLOCK_RADIUS - 30.0);
        ctx.save();
        let pulse = 0.85 + 0.15 * ((js_sys::Date::now() / 500.0) % std::f64::consts::PI).sin();
        ctx.set_global_alpha(0.3 * pulse);
        ctx.begin_path();
        let _ = ctx.arc(dx, dy, 15.0 * pulse, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#ff9800");
        ctx.fill();
        ctx.restore();

        // Текст шага внизу (на траве)
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#1b5e20");
        ctx.set_font("bold 17px Arial");
        let text = format!("1. Короткая стрелка смотрит на {} — это {} ч.", self.state.tut_hour, self.state.tut_hour);
        let tw = text_width(&ctx, &text);
        let _ = ctx.fill_text(&text, TOWER_CX - tw / 2.0, 700.0);

        // Кнопка «Дальше →»
        self.draw_tutorial_next_button("Дальше →");
    }

    /// Шаг 2 (Минуты): часовая полупрозрачна, минутная + цифра минут в синем ореоле
    fn draw_tutorial_minutes(&mut self) {
        let h_angle = ((self.state.tut_hour % 12) as f64) * 30.0 + (self.state.tut_min as f64) * 0.5;
        let m_angle = self.state.tut_min as f64 * 6.0;
        self.draw_tutorial_hands(h_angle, m_angle, false, true);

        // Ореол на конце минутной стрелки и на внешней цифре минут (00/30)
        self.draw_halo(m_angle, MINUTE_HAND_LEN, "#2196f3");
        let ctx = self.ctx.clone();
        let m_label_angle = (m_angle - 90.0).to_radians();
        let mx = DIAL_CX + m_label_angle.cos() * 86.0;
        let my = DIAL_CY + m_label_angle.sin() * 86.0;
        ctx.save();
        let pulse = 0.85 + 0.15 * ((js_sys::Date::now() / 500.0) % std::f64::consts::PI).sin();
        ctx.set_global_alpha(0.3 * pulse);
        ctx.begin_path();
        let _ = ctx.arc(mx, my, 14.0 * pulse, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#2196f3");
        ctx.fill();
        ctx.restore();

        // Текст шага
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#1b5e20");
        ctx.set_font("bold 17px Arial");
        let text = format!("2. Длинная стрелка смотрит на {} — это {} мин.", if self.state.tut_min == 0 { 0 } else { 30 }, self.state.tut_min);
        let tw = text_width(&ctx, &text);
        let _ = ctx.fill_text(&text, TOWER_CX - tw / 2.0, 700.0);

        self.draw_tutorial_next_button("Дальше →");
    }

    /// Шаг 3 (Вместе): обе стрелки яркие, лёгкий сектор между ними, крупное цифровое время
    fn draw_tutorial_together(&mut self) {
        let h_angle = ((self.state.tut_hour % 12) as f64) * 30.0 + (self.state.tut_min as f64) * 0.5;
        let m_angle = self.state.tut_min as f64 * 6.0;
        self.draw_tutorial_hands(h_angle, m_angle, false, false);

        // Лёгкий полупрозрачный сектор между стрелками (от часовой к минутной, кратчайшей дугой)
        let ctx = self.ctx.clone();
        let a1 = (h_angle - 90.0).to_radians();
        let a2 = (m_angle - 90.0).to_radians();
        // Кратчайшая дуга: нормализуем разницу в [-pi, pi], затем рисуем по часовой
        let mut diff = a2 - a1;
        while diff > std::f64::consts::PI {
            diff -= std::f64::consts::PI * 2.0;
        }
        while diff < -std::f64::consts::PI {
            diff += std::f64::consts::PI * 2.0;
        }
        // Если дуга «назад» (diff<0) — разворачиваем: рисуем от a2 к a1 по часовой
        let (start, end) = if diff >= 0.0 { (a1, a1 + diff) } else { (a2, a2 - diff) };
        ctx.save();
        ctx.set_global_alpha(0.18);
        ctx.begin_path();
        ctx.move_to(DIAL_CX, DIAL_CY);
        let _ = ctx.arc(DIAL_CX, DIAL_CY, CLOCK_RADIUS - 14.0, start, end);
        ctx.close_path();
        ctx.set_fill_style_str("#ffb74d");
        ctx.fill();
        ctx.restore();

        // Крупное цифровое время {HH}:{MM} над кнопкой
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#e65100");
        ctx.set_font("bold 40px Arial");
        let time_text = format!("{}:{:02}", self.state.tut_hour, self.state.tut_min);
        let tw = text_width(&ctx, &time_text);
        let _ = ctx.fill_text(&time_text, TOWER_CX - tw / 2.0, 705.0);

        // Кнопка «Закрепить! →»
        self.draw_tutorial_next_button("Закрепить! →");
    }

    /// Шаг 4 (Мини-проверка): 3 кнопки ответа, правильная — с мягкой зелёной рамкой
    fn draw_tutorial_quiz(&mut self) {
        let h_angle = ((self.state.tut_hour % 12) as f64) * 30.0 + (self.state.tut_min as f64) * 0.5;
        let m_angle = self.state.tut_min as f64 * 6.0;
        self.draw_tutorial_hands(h_angle, m_angle, false, false);

        // Вопрос
        let ctx = self.ctx.clone();
        ctx.set_fill_style_str("#1b5e20");
        ctx.set_font("bold 17px Arial");
        let text = "Который час показывает? Выбери кнопку:";
        let tw = text_width(&ctx, &text);
        let _ = ctx.fill_text(&text, TOWER_CX - tw / 2.0, 695.0);

        // Три кнопки-ответа: правильная подсвечена мягкой зелёной рамкой (безошибочное обучение)
        for i in 0..3 {
            let (bx, by, bw, bh) = answer_rect(i);
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.12;
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            ctx.begin_path();
            round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 12.0);
            ctx.set_fill_style_str(if press > 0.3 { "#ffe0b2" } else { "#fff3e0" });
            ctx.fill();
            let num = tutorial_answer_value(self.state.tut_hour, i);
            if num == self.state.tut_hour {
                // Мягкая зелёная рамка-подсказка у правильного варианта
                ctx.set_stroke_style_str("#66bb6a");
                ctx.set_line_width(4.0);
            } else {
                ctx.set_stroke_style_str("#fb8c00");
                ctx.set_line_width(2.0);
            }
            ctx.stroke();
            ctx.set_fill_style_str("#e65100");
            ctx.set_font("bold 32px Arial");
            let s = format!("{}", num);
            let nw = text_width(&ctx, &s);
            let _ = ctx.fill_text(&s, -nw / 2.0, 12.0);
            ctx.restore();
        }

        // Сообщение (если было) — над жетонной доской y=786, автоскрывается
        if self.state.message.is_some() {
            self.draw_message(758.0);
        }
    }

    /// Стрелки обучалки: highlight_hour/highlight_minute — какие стрелки рисовать ярко,
    /// остальные — полупрозрачные (alpha 0.25). При tut_min=30 часовая между цифрами.
    fn draw_tutorial_hands(&mut self, h_angle: f64, m_angle: f64, dim_minute: bool, dim_hour: bool) {
        let ctx = self.ctx.clone();
        // Часовая стрелка — короткая красная (как в основном режиме)
        ctx.save();
        if dim_hour {
            ctx.set_global_alpha(0.25);
        }
        Self::draw_hour_hand(&ctx, h_angle, "#e53935");
        // Красный центральный круг часовой стрелки (r=12)
        ctx.begin_path();
        let _ = ctx.arc(DIAL_CX, DIAL_CY, 12.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#c62828");
        ctx.fill();
        ctx.restore();

        // Минутная стрелка — длинная синяя (как в основном режиме)
        ctx.save();
        if dim_minute {
            ctx.set_global_alpha(0.25);
        }
        Self::draw_minute_hand(&ctx, m_angle, "#1e88e5");
        // Синий центральный круг минутной стрелки (r=7) + светлая точка (r=3)
        ctx.begin_path();
        let _ = ctx.arc(DIAL_CX, DIAL_CY, 7.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#1565c0");
        ctx.fill();
        ctx.begin_path();
        let _ = ctx.arc(DIAL_CX, DIAL_CY, 3.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#ffffff");
        ctx.fill();
        ctx.restore();
    }

    /// Легенда «короткая красная = Часы, длинная синяя = Минуты» — в режиме
    /// «Учебник» под циферблатом: цветовая связка стрелок и цифр усваивается
    /// наглядно (красный кружок + подпись, синий кружок + подпись).
    fn draw_hand_legend(&mut self) {
        let ctx = self.ctx.clone();
        let y = 505.0;
        // Левая половина: короткая красная стрелка = Часы
        ctx.begin_path();
        let _ = ctx.arc(120.0, y - 4.0, 7.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#e53935");
        ctx.fill();
        ctx.set_fill_style_str("#c62828");
        ctx.set_font("bold 14px Arial");
        let t1 = "Часы";
        let _tw1 = text_width(&ctx, t1);
        let _ = ctx.fill_text(t1, 132.0, y + 1.0);
        // Правая половина: длинная синяя стрелка = Минуты
        ctx.begin_path();
        let _ = ctx.arc(250.0, y - 4.0, 7.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#1e88e5");
        ctx.fill();
        ctx.set_fill_style_str("#1565c0");
        let t2 = "Минуты";
        let _tw2 = text_width(&ctx, t2);
        let _ = ctx.fill_text(t2, 262.0, y + 1.0);
    }

    /// Кнопка «Дальше →» / «Закрепить! →» внизу обучалки
    fn draw_tutorial_next_button(&mut self, label: &str) {
        let ctx = self.ctx.clone();
        let (bx, by, bw, bh) = tutorial_next_rect();
        ctx.begin_path();
        round_rect(&ctx, bx, by, bw, bh, 14.0);
        ctx.set_fill_style_str("#43a047");
        ctx.fill();
        ctx.set_stroke_style_str("#2e7d32");
        ctx.set_line_width(2.5);
        ctx.stroke();
        ctx.set_fill_style_str("#ffffff");
        ctx.set_font("bold 19px Arial");
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 7.0);
    }

    fn draw_answer_buttons(&mut self) {
        let ctx = self.ctx.clone();
        for i in 0..3 {
            let (bx, by, bw, bh) = answer_rect(i);
            // Упругое сжатие кнопки при клике: масштаб вокруг центра
            let press = self.btn_press[i];
            let scale = 1.0 - press * 0.12; // сжата на 12%
            let cx = bx + bw / 2.0;
            let cy = by + bh / 2.0;
            ctx.save();
            let _ = ctx.translate(cx, cy);
            let _ = ctx.scale(scale, scale);
            ctx.begin_path();
            round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 12.0);
            ctx.set_fill_style_str(if press > 0.3 { "#ffe0b2" } else { "#fff3e0" });
            ctx.fill();
            ctx.set_stroke_style_str("#fb8c00");
            ctx.set_line_width(2.0);
            ctx.stroke();
            let num = answer_value(self.state.shown_hour, i);
            ctx.set_fill_style_str("#e65100");
            ctx.set_font("bold 32px Arial");
            let s = format!("{}", num);
            let nw = text_width(&ctx, &s);
            let _ = ctx.fill_text(&s, -nw / 2.0, 12.0);
            ctx.restore();
        }
    }

    fn draw_message(&mut self, y: f64) {
        if let Some(msg) = &self.state.message {
            let ctx = self.ctx.clone();
            ctx.set_fill_style_str(if msg.contains("Отлично") || msg.contains("Правильно") {
                "#2e7d32"
            } else {
                "#e65100"
            });
            ctx.set_font("bold 24px Arial");
            let mw = text_width(&ctx, msg);
            let _ = ctx.fill_text(msg, TOWER_CX - mw / 2.0, y);
        }
    }

    // ---------- Логика ----------
    pub fn on_mouse_down(&mut self, x: f64, y: f64) {
        // 0a. Модальное окно подсказки открыто — любое нажатие закрывает его
        if self.show_help {
            self.show_help = false;
            // Останавливаем озвучку правил, чтобы фраза не звучала поверх задания
            crate::common::stop_speech();
            self.redraw_requested = true;
            return;
        }

        // 0b. Кнопка «?» — открыть подсказку «Как играть?»
        let (hbx, hby, hbw, hbh) = help_button_rect();
        if point_in_rect(x, y, hbx, hby, hbw, hbh) {
            self.show_help = true;
            // Озвучиваем правила модального окна «Как играть?» (текст активного режима)
            crate::common::speak(self.state.mode.help_text(), Self::sound_on());
            self.redraw_requested = true;
            return;
        }

        // 0. Кнопка «Меню» — возврат в главное меню
        let (mbx, mby, mbw, mbh) = menu_button_rect();
        if point_in_rect(x, y, mbx, mby, mbw, mbh) {
            self.menu_requested = true;
            return;
        }

        // 1. Кнопки режимов? (единый сегментированный контрол, 5 вкладок)
        for i in 0..5 {
            let (bx, by, bw, bh) = segmented_rect(i, 5);
            if point_in_rect(x, y, bx, by, bw, bh) {
                let new_mode = match i {
                    0 => Mode::SetTime,
                    1 => Mode::WhatHour,
                    2 => Mode::Sandbox,
                    3 => Mode::Tutorial,
                    _ => Mode::Elapsed,
                };
                if self.state.mode != new_mode {
                    self.state.mode = new_mode;
                    self.state.message = None;
                    self.state.run_start = None;
                    match new_mode {
                        Mode::WhatHour => {
                            self.new_what_hour();
                            crate::common::speak("Который час?", Self::sound_on());
                        }
                        Mode::Tutorial => {
                            self.new_tutorial_example();
                            crate::common::speak("Давай поиграем и научимся читать часы", Self::sound_on());
                        }
                        Mode::Sandbox => {
                            // Свободный режим: стрелки остаются где есть, пружины не мешают.
                            // Отсчёт суток стартует с полудня (12:00): часовая стрелка на 12,
                            // небо — «День». Ребёнок крутит вперёд: вечер -> ночь -> утро -> день.
                            self.hour_spring.value = self.state.hour_angle;
                            self.minute_spring.value = self.state.minute_angle;
                            self.hour_total_deg = self.state.hour_angle + 360.0; // 12 часов = 360°
                            // Сутки стартуют с полудня; sky сразу на месте — без анимации при входе
                            self.day_minutes = ((self.hour_total_deg / 30.0) * 60.0 % 1440.0 + 1440.0) % 1440.0;
                            self.sky_minutes = self.day_minutes;
                        }
                        Mode::Elapsed => {
                            // Режим «Сколько прошло?»: новый раунд с озвучкой задания
                            self.new_elapsed();
                        }
                        _ => {
                            self.hour_spring.set_target(0.0);
                            self.minute_spring.set_target(0.0);
                            self.state.hour_placed = false;
                            self.state.minute_placed = false;
                            self.new_target();
                            let t = self.target_text();
                            crate::common::speak(&format!("Поставь время: {}", t), Self::sound_on());
                        }
                    }
                    self.redraw_requested = true;
                }
                return;
            }
        }

        // 1b. Кнопка-переключатель «Минуты: Вкл/Выкл»?
        {
            let (bx, by, bw, bh) = minute_toggle_rect();
            if point_in_rect(x, y, bx, by, bw, bh) {
                self.state.minute_hints = !self.state.minute_hints;
                self.redraw_requested = true;
                return;
            }
        }

        // 1c. Кнопка уровня сложности «Время: :00/:30/1⁄4/5 мин»? — режим «Время»
        if self.state.mode == Mode::SetTime {
            let (bx, by, bw, bh) = difficulty_rect();
            if point_in_rect(x, y, bx, by, bw, bh) {
                // Циклически: :00 -> :30 -> 1/4 -> 5 мин -> :00
                self.state.difficulty = self.state.difficulty.next();
                self.state.wrong_streak = 0;
                self.state.hint_active = false;
                // Новый пример под выбранный уровень
                self.hour_spring.set_target(0.0);
                self.minute_spring.set_target(0.0);
                self.state.hour_placed = false;
                self.state.minute_placed = false;
                self.new_target();
                let t = self.target_text();
                crate::common::speak(&format!("Поставь время: {}", t), Self::sound_on());
                self.redraw_requested = true;
                return;
            }
        }

        // 1d. Кнопка уровня «Лёгкий / Средний / Сложный»? — режим «Прошло»
        if self.state.mode == Mode::Elapsed {
            let (bx, by, bw, bh) = difficulty_rect();
            if point_in_rect(x, y, bx, by, bw, bh) {
                // Циклически: Лёгкий -> Средний -> Сложный -> Лёгкий
                self.state.elapsed_level = self.state.elapsed_level.next();
                // Колода интервалов сбрасывается под новый уровень
                self.state.elapsed_deck.clear();
                self.new_elapsed();
                self.redraw_requested = true;
                return;
            }
        }

        // 1c. Режим «Обучение»: кнопка «Дальше →» / «Закрепить! →» внизу,
        // а на шаге 4 — три кнопки мини-проверки (правильная подсвечена зелёным)
        if self.state.mode == Mode::Tutorial && self.run_progress().is_none() {
            // Кнопка перехода между шагами 1-3
            if self.state.tut_step <= 3 {
                let (bx, by, bw, bh) = tutorial_next_rect();
                if point_in_rect(x, y, bx, by, bw, bh) {
                    self.tutorial_next();
                    return;
                }
                return; // на шагах 1-3 стрелки не тяняем — только смотрим
            }
            // Шаг 4: мини-проверка
            for i in 0..3 {
                let (bx, by, bw, bh) = answer_rect(i);
                if point_in_rect(x, y, bx, by, bw, bh) {
                    self.btn_press[i] = 1.0;
                    self.tutorial_answer(tutorial_answer_value(self.state.tut_hour, i));
                    return;
                }
            }
            return;
        }

        // 2. Кнопки-ответы (режим «Который час?»)?
        if self.state.mode == Mode::WhatHour && self.run_progress().is_none() {
            for i in 0..3 {
                let (bx, by, bw, bh) = answer_rect(i);
                if point_in_rect(x, y, bx, by, bw, bh) {
                    // Упругое сжатие кнопки при клике
                    self.btn_press[i] = 1.0;
                    self.check_answer(answer_value(self.state.shown_hour, i));
                    return;
                }
            }
            return;
        }

        // 2b. Режим «Сколько прошло?»: сетка 2×2 вариантов ответа.
        // Во время паузы верного ответа (1.0с) карточки заблокированы.
        if self.state.mode == Mode::Elapsed && self.run_progress().is_none() {
            if self.state.elapsed_next_round_at.is_some() {
                return;
            }
            for i in 0..4 {
                let (bx, by, bw, bh) = elapsed_option_rect(i);
                if point_in_rect(x, y, bx, by, bw, bh) {
                    self.btn_press[i] = 1.0;
                    self.check_elapsed(i);
                    return;
                }
            }
            return;
        }

        // 3. Тянем стрелку? (режимы SetTime и Sandbox, не во время забега питомца)
        if self.state.message.is_some() || self.run_progress().is_some() {
            return;
        }
        let dial_modes = self.state.mode == Mode::SetTime || self.state.mode == Mode::Sandbox;
        if !dial_modes {
            return;
        }
        let dist = ((x - DIAL_CX).powi(2) + (y - DIAL_CY).powi(2)).sqrt();
        if dist > CLOCK_RADIUS + 30.0 || dist < 15.0 {
            return; // мимо циферблата или точно в центр — игнорируем
        }

        // Берём стрелку, отрезок которой ближе к клику
        let (hhx, hhy) = self.hand_end(self.state.hour_angle, HOUR_HAND_LEN);
        let (mmx, mmy) = self.hand_end(self.state.minute_angle, MINUTE_HAND_LEN);
        let dh = Self::dist_to_segment(x, y, DIAL_CX, DIAL_CY, hhx, hhy);
        let dm = Self::dist_to_segment(x, y, DIAL_CX, DIAL_CY, mmx, mmy);

        self.state.dragging = if dm < dh {
            Some(Hand::Minute)
        } else {
            Some(Hand::Hour)
        };
        self.redraw_requested = true;
    }

    pub fn on_mouse_move(&mut self, x: f64, y: f64) {
        if let Some(hand) = self.state.dragging {
            let a = self.mouse_angle(x, y);
            match hand {
                Hand::Hour => {
                    // В режиме «Покрутить» копим полный поворот стрелки (0..24ч = 2 оборота)
                    if self.state.mode == Mode::Sandbox {
                        let mut delta = a - self.state.hour_angle;
                        if delta > 180.0 {
                            delta -= 360.0;
                        } else if delta < -180.0 {
                            delta += 360.0;
                        }
                        self.hour_total_deg += delta;
                        // Сутки: 30° часовой стрелки = 1 час = 60 минут (непрерывно, без скачков)
                        self.day_minutes = (self.day_minutes + delta * 2.0 % 1440.0 + 1440.0) % 1440.0;
                    }
                    self.state.hour_angle = a;
                }
                Hand::Minute => self.state.minute_angle = a,
            }
            self.redraw_requested = true;
        }
    }

    pub fn on_mouse_up(&mut self) {
        if let Some(hand) = self.state.dragging.take() {
            // В свободном режиме «Покрутить» — без привязки и проверок:
            // стрелка просто остаётся там, где отпустили (пружина доводит плавно)
            if self.state.mode == Mode::Sandbox {
                match hand {
                    Hand::Hour => {
                        self.hour_spring.set_target(self.state.hour_angle);
                        self.hour_spring.velocity = 0.0;
                    }
                    Hand::Minute => {
                        self.minute_spring.set_target(self.state.minute_angle);
                        self.minute_spring.velocity = 0.0;
                    }
                }
                self.redraw_requested = true;
                return;
            }

            // Привязка к сетке: 30 градусов = 1 час / 5 минут.
            // Стрелка «доедет» до деления пружинным отскоком (spring в tick)
            match hand {
                Hand::Hour => {
                    let idx = (self.state.hour_angle / 30.0).round() % 12.0;
                    self.hour_spring.set_target(idx * 30.0);
                    self.state.hour_placed = true;
                }
                Hand::Minute => {
                    let idx = (self.state.minute_angle / 30.0).round() % 12.0;
                    self.minute_spring.set_target(idx * 30.0);
                    self.state.minute_placed = true;
                }
            }

            // Проверка только после установки ОБЕИХ стрелок
            if !(self.state.hour_placed && self.state.minute_placed) {
                self.redraw_requested = true;
                return;
            }

            let h_idx = ((self.state.hour_angle / 30.0).round() as u8) % 12;
            let m_idx = ((self.state.minute_angle / 30.0).round() as u8) % 12;

            if h_idx == self.state.target_hour_idx && m_idx == self.state.target_min_idx {
                self.state.score += 1;
                self.state.wrong_streak = 0;
                self.state.hint_active = false;
                self.score_bump_requested = true;
                self.set_message("Отлично! ⭐");
                self.praise();
                // Звёзды-частицы при победе + вибрация колокольчика
                self.spawn_victory_stars();
                self.bell_shake = 6.0;
                // Запускаем забег питомца по башне
                self.state.run_start = Some(js_sys::Date::now());
                self.redraw_requested = true;
            } else {
                // Безошибочное обучение: после 2 ошибок подряд — мягкая подсказка,
                // прогресс не сбрасываем, стрелки остаются где стоят
                self.state.wrong_streak += 1;
                if self.state.wrong_streak >= 2 {
                    self.state.hint_active = true;
                    self.set_message("Подсветка покажет, куда повернуть стрелку");
                    crate::common::speak("Смотри на зелёную подсказку", Self::sound_on());
                } else {
                    self.set_message("Попробуй ещё раз!");
                    crate::common::speak("Попробуй ещё раз", Self::sound_on());
                }
                self.redraw_requested = true;
            }
        }
    }

    fn check_answer(&mut self, num: u8) {
        if num == self.state.shown_hour {
            self.state.score += 1;
            self.score_bump_requested = true;
            self.set_message("Правильно! ⭐");
            self.praise();
            // Звёзды-частицы + вибрация колокольчика при победе
            self.spawn_victory_stars();
            self.bell_shake = 6.0;
            self.state.run_start = Some(js_sys::Date::now());
            self.redraw_requested = true;
        } else {
            self.set_message("Попробуй ещё раз!");
            crate::common::speak("Попробуй ещё раз", Self::sound_on());
            self.redraw_requested = true;
        }
    }

    fn set_message(&mut self, msg: &str) {
        self.state.message = Some(msg.to_string());
        // Автоскрытие по реальному времени: 1500 мс (не зависит от частоты кадров)
        let keep = msg.contains("Отлично") || msg.contains("Правильно");
        self.state.msg_until = if keep {
            None
        } else {
            Some(js_sys::Date::now() + 1500.0)
        };
    }

    /// Точка входа от общего App: физика + отрисовка кадра
    pub fn tick_with(&mut self, shared: &mut crate::SharedRef) {
        self.tick_inner(shared);
    }

    fn tick_inner(&mut self, shared: &mut crate::SharedRef) {
        // Забег питомца: плавный по времени (не зависит от частоты кадров)
        if let Some(t) = self.run_progress() {
            if t >= 1.0 {
                self.state.run_start = None;
                self.state.pet = self.state.pet.next();
                match self.state.mode {
                    Mode::SetTime => {
                        self.state.message = None;
                        self.hour_spring.set_target(0.0);
                        self.minute_spring.set_target(0.0);
                        self.state.hour_placed = false;
                        self.state.minute_placed = false;
                        self.new_target();
                        let t = self.target_text();
                        crate::common::speak(&format!("Поставь время: {}", t), Self::sound_on());
                    }
                    Mode::WhatHour => {
                        self.state.message = None;
                        self.new_what_hour();
                        crate::common::speak("Который час?", Self::sound_on());
                    }
                    Mode::Sandbox => {
                        self.state.message = None;
                    }
                    Mode::Tutorial => {
                        self.state.message = None;
                        self.new_tutorial_example();
                    }
                    Mode::Elapsed => {
                        // В режиме «Прошло» забеги питомца не запускаются —
                        // новый раунд приходит по таймеру паузы (elapsed_next_round_at)
                        self.state.message = None;
                    }
                }
            }
        }

        // Автоскрытие сообщения через 1500 мс по реальному времени
        if let Some(until) = self.state.msg_until {
            if js_sys::Date::now() >= until {
                self.state.message = None;
                self.state.msg_until = None;
            }
        }

        // Пауза показа результата в режиме «Прошло» истекла — новый раунд
        if self.state.mode == Mode::Elapsed {
            if let Some(at) = self.state.elapsed_next_round_at {
                if js_sys::Date::now() >= at {
                    self.new_elapsed();
                    self.redraw_requested = true;
                }
            }
        }

        // === Физика и анимации по delta_time ===
        let now_ms = js_sys::Date::now();
        let dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);

        // Пружины стрелок
        if self.hour_spring.step(dt) || self.minute_spring.step(dt) {
            if self.state.mode == Mode::Sandbox && self.state.dragging.is_none() {
                let mut delta = self.hour_spring.value - self.state.hour_angle;
                if delta > 180.0 {
                    delta -= 360.0;
                } else if delta < -180.0 {
                    delta += 360.0;
                }
                self.hour_total_deg += delta;
                self.day_minutes = (self.day_minutes + delta * 2.0 % 1440.0 + 1440.0) % 1440.0;
            }
            self.state.hour_angle = self.hour_spring.value;
            self.state.minute_angle = self.minute_spring.value;
        }

        // Сглаживание неба
        {
            let mut diff = self.day_minutes - self.sky_minutes;
            if diff > 720.0 {
                diff -= 1440.0;
            } else if diff < -720.0 {
                diff += 1440.0;
            }
            self.sky_minutes = (self.sky_minutes + diff * (dt * 6.0).min(1.0) % 1440.0 + 1440.0) % 1440.0;
        }

        // Кнопки-ответы: упругое сжатие
        for press in self.btn_press.iter_mut() {
            if *press > 0.01 {
                *press *= (-8.0 * dt).exp();
            } else {
                *press = 0.0;
            }
        }

        // Звёзды-частицы
        let mut i = 0;
        while i < self.stars.len() {
            let p = &mut self.stars[i];
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += 300.0 * dt;
            p.rot += 200.0 * dt;
            p.life -= dt * 0.8;
            if p.life <= 0.0 {
                self.stars.remove(i);
            } else {
                i += 1;
            }
        }

        // Вибрация колокольчика
        if self.bell_shake > 0.01 {
            self.bell_shake *= (-4.0 * dt).exp();
        } else {
            self.bell_shake = 0.0;
        }

        self.last_frame_ms = now_ms;

        // Запрос на +1 к общему счёту (отвечает App)
        if self.score_bump_requested {
            self.score_bump_requested = false;
            shared.score.bump();
        }

        self.draw_with(shared);
    }

    /// Запуск звёзд-частиц при победе (из центра циферблата во все стороны).
    /// В тихом режиме («Сенсорное спокойствие») частицы не спавнятся.
    fn spawn_victory_stars(&mut self) {
        if Self::quiet_mode() {
            return;
        }
        for _ in 0..10 {
            let angle = self.rng.next_u32() as f64 / u32::MAX as f64 * std::f64::consts::PI * 2.0;
            let speed = 150.0 + self.rng.next_u32() as f64 / u32::MAX as f64 * 250.0;
            self.stars.push(StarParticle {
                x: DIAL_CX,
                y: DIAL_CY,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - 150.0, // подброс вверх
                life: 1.0,
                size: 14.0 + self.rng.next_u32() as f64 / u32::MAX as f64 * 14.0,
                rot: self.rng.next_u32() as f64 / u32::MAX as f64 * 360.0,
            });
        }
    }
}


// ---------- Геометрия кнопок ----------

/// Легаси-геометрия старых отдельных кнопок режимов (заменена единым
/// сегментированным контролом segmented_rect в common.rs)
#[allow(dead_code)]
fn button_rect(i: usize) -> (f64, f64, f64, f64) {
    match i {
        0 => (88.0, 12.0, 76.0, 42.0),
        1 => (168.0, 12.0, 76.0, 42.0),
        2 => (248.0, 12.0, 76.0, 42.0),
        _ => (328.0, 12.0, 76.0, 42.0),
    }
}

fn menu_button_rect() -> (f64, f64, f64, f64) {
    // Единый App Bar: тактильная кнопка «🏠» слева на линии y=16..60
    (16.0, 16.0, 48.0, 44.0)
}

/// Прямоугольник i-й карточки-варианта ответа режима «Сколько прошло?»:
/// сетка 2×2 крупных тактильных карточек в нижней зоне над холмами травы.
/// x=30/216, w=174, h=84, y=596..764 (сообщение y=758 рисуется поверх,
/// жетонная доска — на единой позиции y=786).
pub fn elapsed_option_rect(i: usize) -> (f64, f64, f64, f64) {
    let bw = 174.0;
    let bh = 84.0;
    let gap_x = 12.0;
    let gap_y = 10.0;
    let total_w = bw * 2.0 + gap_x;
    let start_x = (CANVAS_W - total_w) / 2.0;
    let col = i % 2;
    let row = i / 2;
    (
        start_x + col as f64 * (bw + gap_x),
        596.0 + row as f64 * (bh + gap_y),
        bw,
        bh,
    )
}
