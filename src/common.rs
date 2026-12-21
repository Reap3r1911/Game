//! Общие типы и отрисовка, разделяемые между играми (часы и паровозик).

use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, HtmlImageElement};

// ---------- Ассеты (SVG-иконки OpenMoji) ----------
/// Список загружаемых картинок: (имя файла, ключ)
pub const ASSETS: [(&str, &str); 15] = [
    ("assets/mouse-face.svg", "mouse"),
    ("assets/cat-face.svg", "cat"),
    ("assets/dog-face.svg", "dog"),
    ("assets/fox.svg", "fox"),
    ("assets/hamster.svg", "hamster"),
    ("assets/star.svg", "star"),
    ("assets/cloud.svg", "cloud"),
    ("assets/bell.svg", "bell"),
    ("assets/brain.svg", "brain"),
    ("assets/heart.svg", "heart"),
    ("assets/lungs.svg", "lungs"),
    ("assets/kidney.svg", "kidney"),
    ("assets/stomach.svg", "stomach"),
    ("assets/liver.svg", "liver"),
    ("assets/body.svg", "body"),
];

/// Загрузчик картинок: хранит HtmlImageElement по ключу.
/// Готовность проверяется колбэком onload — пока не все загружены, рисуем заглушки.
pub struct Assets {
    pub images: std::collections::HashMap<String, HtmlImageElement>,
    pub loaded: u32,
}

impl Assets {
    pub fn new() -> Self {
        Self { images: Default::default(), loaded: 0 }
    }

    /// Запускает загрузку всех SVG. Колбэки вешаются на каждый image.
    pub fn load_all(&mut self) {
        for (path, key) in ASSETS.iter() {
            let img = web_sys::HtmlImageElement::new().expect("img");
            let on_load = Closure::wrap(Box::new(move || {
                // Увеличиваем счётчик загруженного
                ASSETS_LOADED.with(|c| c.set(c.get() + 1));
            }) as Box<dyn FnMut()>);
            if img.add_event_listener_with_callback("load", on_load.as_ref().unchecked_ref()).is_err() {
                continue;
            }
            on_load.forget();
            img.set_src(path);
            self.images.insert(key.to_string(), img);
        }
    }

    pub fn is_ready(&self) -> bool {
        ASSETS_LOADED.with(|c| c.get() >= ASSETS.len() as u32)
    }

    pub fn get(&self, key: &str) -> Option<&HtmlImageElement> {
        self.images.get(key)
    }
}

thread_local! {
    static ASSETS_LOADED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

// ---------- Константы отрисовки ----------
pub const CANVAS_W: f64 = 420.0;
pub const CANVAS_H: f64 = 810.0;

// Башня
pub const TOWER_CX: f64 = 210.0; // центр по X
pub const TOWER_TOP: f64 = 242.0; // низ крыши (верх башни) — опущено, чтобы между строкой задания (y=158) и колокольчиком на шпиле был свободный зазор
#[allow(dead_code)]
pub const TOWER_BOTTOM: f64 = 668.0; // низ башни (легаси: корпус продлён до y=735)
pub const TOWER_HW: f64 = 130.0; // половина ширины башни
pub const ROOF_H: f64 = 58.0;

// Циферблат внутри башни
pub const DIAL_CX: f64 = 210.0;
pub const DIAL_CY: f64 = 362.0; // опущен вместе с башней
pub const CLOCK_RADIUS: f64 = 95.0;
pub const HOUR_HAND_LEN: f64 = 50.0;
pub const MINUTE_HAND_LEN: f64 = 50.0; // укорочена, чтобы в положении 12 не перечеркивать цифру

// Мышка: длительность забега в мс (плавно, независимо от частоты кадров)
pub const RUN_MS: f64 = 6000.0; // ~6 секунд — медленно и заметно

// ---------- Питомцы (меняются после каждой победы) ----------
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pet {
    Mouse,
    Cat,
    Dog,
    Fox,
    Hamster,
}

impl Pet {
    pub const ALL: [Pet; 5] = [Pet::Mouse, Pet::Cat, Pet::Dog, Pet::Fox, Pet::Hamster];

    pub fn next(&self) -> Pet {
        let idx = Self::ALL.iter().position(|p| p == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// Основной цвет тела
    pub fn body_color(&self) -> &'static str {
        match self {
            Pet::Mouse => "#b0bec5",
            Pet::Cat => "#ff9800",
            Pet::Dog => "#a1887f",
            Pet::Fox => "#e64a19",
            Pet::Hamster => "#ffcc80",
        }
    }

    /// Цвет ушек/внутренней части
    pub fn ear_color(&self) -> &'static str {
        match self {
            Pet::Mouse => "#f8bbd0",
            Pet::Cat => "#ffccbc",
            Pet::Dog => "#8d6e63",
            Pet::Fox => "#bf360c",
            Pet::Hamster => "#ffe0b2",
        }
    }

    #[allow(dead_code)]
    pub fn name(&self) -> &'static str {
        match self {
            Pet::Mouse => "Мышка",
            Pet::Cat => "Кошка",
            Pet::Dog => "Собака",
            Pet::Fox => "Лиса",
            Pet::Hamster => "Хомяк",
        }
    }
}

// ---------- Пружинная физика (Spring & Easing) ----------
/// Пружина с жёсткостью и демпфированием — для упругого snap стрелок (EaseOutBack)
pub struct Spring {
    pub value: f64,
    pub target: f64,
    pub velocity: f64,
    pub stiffness: f64,
    pub damping: f64,
}

impl Spring {
    pub fn new(value: f64) -> Self {
        Self { value, target: value, velocity: 0.0, stiffness: 170.0, damping: 12.0 }
    }

    /// Шаг физики по dt (сек). Возвращает true, если пружина ещё движется.
    pub fn step(&mut self, dt: f64) -> bool {
        let force = (self.target - self.value) * self.stiffness;
        self.velocity += force * dt;
        self.velocity *= (-self.damping * dt).exp(); // затухание
        self.value += self.velocity * dt;
        (self.value - self.target).abs() > 0.05 || self.velocity.abs() > 0.05
    }

    pub fn set_target(&mut self, t: f64) {
        self.target = t;
    }
}

/// EaseOutBack — лёгкий «отскок назад-вперёд» при появлении элементов
pub fn ease_out_back(t: f64) -> f64 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

// ---------- Частицы-звёздочки при победе ----------
pub struct StarParticle {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub size: f64,
    pub rot: f64,
}

// ---------- Облака на фоне ----------
pub struct Cloud {
    pub x: f64,
    pub y: f64,
    pub speed: f64,
    pub scale: f64,
}

// ---------- Живая сменяемая погода на фоне ----------
/// Спокойные состояния неба для детей с РАС: без резких вспышек и звуков.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weather {
    /// Ясно: тёплое пастельно-голубое небо + мягкий полупрозрачный круг солнца
    Sunny,
    /// Облачно: спокойный мягкий серо-голубой тон
    Cloudy,
    /// Дождь: приглушённый серо-синий фон + редкие тонкие штрихи дождя
    Rainy,
    /// Снег: нежный зимний бело-голубой фон + мягко падающие снежинки
    Snowy,
}

/// Состояние живой погоды: плавная смена каждые ~25 секунд с мягким переходом
pub struct WeatherState {
    pub current: Weather,
    /// Прогресс перехода к следующему состоянию (0.0..1.0)
    pub transition: f64,
    /// Время до следующей смены погоды (секунды)
    pub timer: f64,
}

impl WeatherState {
    pub fn new() -> Self {
        Self { current: Weather::Sunny, transition: 1.0, timer: 25.0 }
    }

    /// Плавный переход к следующему состоянию (цикл: Ясно -> Облачно -> Дождь -> Снег)
    pub fn next(&mut self) {
        self.current = match self.current {
            Weather::Sunny => Weather::Cloudy,
            Weather::Cloudy => Weather::Rainy,
            Weather::Rainy => Weather::Snowy,
            Weather::Snowy => Weather::Sunny,
        };
        self.transition = 0.0;
        self.timer = 25.0;
    }

    /// Тик: обновляет таймер и плавный переход (мягко, без резких изменений)
    pub fn tick(&mut self, dt: f64) {
        if self.transition < 1.0 {
            // Переход длится ~3 секунды — очень плавно
            self.transition = (self.transition + dt / 3.0).min(1.0);
        } else {
            self.timer -= dt;
            if self.timer <= 0.0 {
                self.next();
            }
        }
    }
}

/// Цвет неба в зависимости от погоды (мягкие пастельные тона для детей с РАС):
/// Ясно — тёплый голубой, Облачно — серо-голубой, Дождь — приглушённый
/// серо-синий, Снег — нежный зимний бело-голубой.
pub fn sky_color(weather: Weather) -> &'static str {
    match weather {
        Weather::Sunny => "#e3f2fd",
        Weather::Cloudy => "#dce6f0",
        Weather::Rainy => "#cfd8dc",
        Weather::Snowy => "#e8eef5",
    }
}

// ---------- Настройки (тихий режим и озвучка) ----------
/// Ключи localStorage для настроек (Блок A ROADMAP: сенсорный комфорт)
pub const QUIET_KEY: &str = "clock_game_quiet";
pub const SOUND_KEY: &str = "clock_game_sound";

/// Настройки приложения: «тихий фон» (без анимаций) и озвучка.
/// Обе по умолчанию ВЫКЛЮЧЕНЫ — для сенсорной безопасности; загружаются
/// из localStorage при старте и сохраняются при переключении в меню.
pub struct Settings {
    /// Тихий режим: облака не плывут, погода не меняется, нет дождя/снега/лучей
    pub quiet_mode: bool,
    /// Озвучка через Web Speech API (ru-RU)
    pub sound_enabled: bool,
}

impl Settings {
    /// Загружает настройки из localStorage (по умолчанию обе выключены)
    pub fn load() -> Self {
        let get = |key: &str| -> bool {
            web_sys::window()
                .and_then(|w| w.local_storage().ok())
                .flatten()
                .and_then(|s| s.get_item(key).ok())
                .flatten()
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false)
        };
        Self { quiet_mode: get(QUIET_KEY), sound_enabled: get(SOUND_KEY) }
    }

    /// Сохраняет настройки в localStorage
    pub fn save(&self) {
        if let Some(window) = web_sys::window() {
            if let Ok(Some(storage)) = window.local_storage() {
                let _ = storage.set_item(QUIET_KEY, if self.quiet_mode { "1" } else { "0" });
                let _ = storage.set_item(SOUND_KEY, if self.sound_enabled { "1" } else { "0" });
            }
        }
    }
}

/// Спокойная русская озвучка через Web Speech API (Блок A ROADMAP).
/// Если `enabled == false` или API недоступен — безопасно игнорирует без паники.
///
/// Реализация: вызов JS-хелпера `window.__appSpeak(text)` из `docs/index.html`.
/// Вся сложная логика (отмена предыдущей фразы с задержкой 40мс, resume()
/// «засыпающего» движка Android Chrome, удержание объекта фразы от сборщика
/// мусора) живёт в JS — это надёжнее на iOS Safari и Android Chrome, чем
/// синхронный `cancel()` + `speak()` из Rust (на мобильных cancel() прямо
/// перед speak() глушит саму новую фразу).
pub fn speak(text: &str, enabled: bool) {
    if !enabled || text.trim().is_empty() {
        return;
    }
    let Some(window) = web_sys::window() else { return };
    // Хелпер определён в docs/index.html; если его нет (старый кэш) —
    // безопасно игнорируем без паники
    if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__appSpeak")) {
        if f.is_function() {
            let f: js_sys::Function = f.into();
            let _ = f.call1(&window, &js_sys::JsString::from(text));
        }
    }
}

/// Останавливает текущую озвучку (JS-хелпер `window.__appStopSpeak()`).
/// Вызывается при закрытии модального окна «Как играть?», чтобы фраза
/// не продолжала звучать поверх задания. Безопасен: если API недоступен —
/// тихо игнорирует без паники.
pub fn stop_speech() {
    let Some(window) = web_sys::window() else { return };
    if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__appStopSpeak")) {
        if f.is_function() {
            let f: js_sys::Function = f.into();
            let _ = f.call0(&window);
        }
    }
}

/// Останавливает все звуки/ноты металлофона (JS-хелпер `window.__appStopSound()`).
/// Центральная точка мгновенного стопа: кнопка App Bar, выход в меню.
/// Безопасен: если API недоступен — тихо игнорирует без паники.
pub fn stop_sound() {
    let Some(window) = web_sys::window() else { return };
    if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__appStopSound")) {
        if f.is_function() {
            let f: js_sys::Function = f.into();
            let _ = f.call0(&window);
        }
    }
}

/// Читаает строку диагностики синтеза речи из `window.__ttsStatus` (обновляется
/// JS-хелперами в docs/index.html). Пуста, если диагностика ещё не готова.
pub fn tts_status() -> String {
    let Some(window) = web_sys::window() else { return String::new() };
    match js_sys::Reflect::get(&window, &js_sys::JsString::from("__ttsStatus")) {
        Ok(v) => v.as_string().unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// Мелкая серая строка диагностики синтеза речи внизу главного меню (на траве,
/// y=795): «Голоса: N (RU: да/нет) | Статус: ok». Родителям сразу видно, видит
/// ли браузер синтезатор речи и загружен ли русский голос. Пустая строка —
/// ничего не рисуем.
///
/// НЕ вызывается: диагностика выводится только DOM-оверлеем #tts-status в
/// docs/index.html (иначе строка дублируется в canvas и в DOM). Оставлено как
/// легаси-хелпер — помечено #[allow(dead_code)] по правилам проекта.
#[allow(dead_code)]
pub fn draw_tts_status(ctx: &CanvasRenderingContext2d, y: f64) {
    let line = tts_status();
    if line.is_empty() {
        return;
    }
    ctx.set_fill_style_str("#9e9e9e");
    ctx.set_font("10px Arial");
    let tw = text_width(ctx, &line);
    let _ = ctx.fill_text(&line, (CANVAS_W - tw) / 2.0, y);
}

/// Мягкий двухслойный плавный холм травы внизу экрана (задний слой светлее,
/// передний — основной). Нижняя граница сохраняется для персонажей и звёздочек.
pub fn draw_grass_hills(ctx: &CanvasRenderingContext2d) {
    // Задний холм (светлее, чуть выше)
    ctx.set_fill_style_str("#b9e1bc");
    ctx.begin_path();
    ctx.move_to(0.0, 640.0);
    ctx.quadratic_curve_to(105.0, 600.0, 210.0, 632.0);
    ctx.quadratic_curve_to(315.0, 660.0, CANVAS_W, 618.0);
    ctx.line_to(CANVAS_W, CANVAS_H);
    ctx.line_to(0.0, CANVAS_H);
    ctx.close_path();
    ctx.fill();
    // Передний основной слой травы
    ctx.set_fill_style_str("#a5d6a7");
    ctx.begin_path();
    ctx.move_to(0.0, 668.0);
    ctx.quadratic_curve_to(140.0, 636.0, 260.0, 660.0);
    ctx.quadratic_curve_to(350.0, 676.0, CANVAS_W, 652.0);
    ctx.line_to(CANVAS_W, CANVAS_H);
    ctx.line_to(0.0, CANVAS_H);
    ctx.close_path();
    ctx.fill();
}

// ---------- Простой ГПСЧ (без зависимостей) ----------
pub struct Rng(pub u32);

impl Rng {
    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 >> 16
    }

    pub fn range(&mut self, min: u8, max: u8) -> u8 {
        let span = (max - min + 1) as u32;
        min + (self.next_u32() % span) as u8
    }
}

// ---------- Геометрия кнопок ----------

/// Прямоугольник кнопки-переключателя «Минуты» — строка настроек под
/// сегментированным контролом (y=74..116), строго на y=124
pub fn minute_toggle_rect() -> (f64, f64, f64, f64) {
    (16.0, 124.0, 114.0, 34.0)
}

/// Прямоугольник кнопки уровня сложности «Шаг: 1 час / 30 мин / 15 мин / 5 мин» —
/// строка настроек под сегментированным контролом, строго на y=124
pub fn difficulty_rect() -> (f64, f64, f64, f64) {
    (290.0, 124.0, 114.0, 34.0)
}

/// Прямоугольник кнопки подсказки «?» («Как играть?») — рядом с кнопкой «🏠»
/// в левой части App Bar (единый для всех разделов).
pub fn help_button_rect() -> (f64, f64, f64, f64) {
    (72.0, 16.0, 44.0, 44.0)
}

/// Тактильная кнопка подсказки «?»: белая карточка с синим знаком вопроса.
pub fn draw_help_button(ctx: &CanvasRenderingContext2d) {
    let (bx, by, bw, bh) = help_button_rect();
    draw_tactile_card(ctx, bx, by, bw, bh, 12.0, "#ffffff", "#cfd8dc");
    ctx.set_fill_style_str("#1976d2");
    ctx.set_font("bold 20px Arial");
    let tw = text_width(ctx, "?");
    let _ = ctx.fill_text("?", bx + (bw - tw) / 2.0, by + bh / 2.0 + 7.0);
}

/// Модальное окно подсказки «Как играть?»: полупрозрачное затемнение экрана,
/// белая тактильная карточка с заголовком и понятным текстом (перенос строк),
/// зелёная кнопка «Понятно». Любое нажатие вне кнопки закрывает окно.
pub fn draw_help_modal(ctx: &CanvasRenderingContext2d, title: &str, text: &str) {
    // Затемнение экрана
    ctx.set_fill_style_str("rgba(0, 0, 0, 0.4)");
    ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
    // Белая тактильная карточка модалки
    draw_tactile_card(ctx, 24.0, 230.0, 372.0, 310.0, 18.0, "#ffffff", "#cfd8dc");
    // Заголовок по центру
    ctx.set_fill_style_str("#263238");
    ctx.set_font("bold 19px Arial");
    let tw = text_width(ctx, title);
    let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 275.0);
    // Понятный текст с переносом строк
    ctx.set_fill_style_str("#37474f");
    ctx.set_font("15px Arial");
    draw_wrapped_text(ctx, text, CANVAS_W / 2.0, 365.0, 332.0, 22.0);
    // Зелёная тактильная кнопка «Понятно»
    draw_tactile_card(ctx, 130.0, 472.0, 160.0, 48.0, 14.0, "#a5d6a7", "#81c784");
    ctx.set_fill_style_str("#1b5e20");
    ctx.set_font("bold 17px Arial");
    let bw = text_width(ctx, "Понятно");
    let _ = ctx.fill_text("Понятно", 130.0 + (160.0 - bw) / 2.0, 472.0 + 48.0 / 2.0 + 6.0);
}

#[allow(dead_code)]
pub fn score_badge_rect() -> (f64, f64, f64, f64) {
    // Единая верхняя панель (App Bar): правый край — бейдж «⭐ N» на линии y=16..60.
    // Сдвинут вправо (362), чтобы освободить место кнопке стопа (310..354).
    (362.0, 16.0, 42.0, 44.0)
}

/// Прямоугольник кнопки мгновенного стопа/переключения звука в App Bar:
/// 44×44, x=310..354, y=16..60 — между заголовком (68..304) и бейджем счёта.
/// Единый для всех разделов; клик обрабатывается централизованно в lib.rs.
pub fn stop_button_rect() -> (f64, f64, f64, f64) {
    (310.0, 16.0, 44.0, 44.0)
}

/// Тактильная кнопка стопа/переключения звука: 🔊 (включено) / 🔇 (выключено).
/// Нажатие мгновенно глушит речь и ноты и переключает sound_enabled.
pub fn draw_stop_button(ctx: &CanvasRenderingContext2d, sound_on: bool) {
    let (bx, by, bw, bh) = stop_button_rect();
    draw_tactile_card(ctx, bx, by, bw, bh, 12.0, "#ffffff", "#cfd8dc");
    ctx.set_fill_style_str("#37474f");
    ctx.set_font("20px 'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', Arial");
    let icon = if sound_on { "🔊" } else { "🔇" };
    let tw = text_width(ctx, icon);
    let _ = ctx.fill_text(icon, bx + (bw - tw) / 2.0, by + bh / 2.0 + 7.0);
}

/// Заголовок раздела в App Bar, аккуратно центрированный в свободной области
/// x=68..304 (между «?», x=72..116, и кнопкой стопа, x=310): длинные названия
/// («Карточки просьб», «Понятия и сравнение») не наезжают на кнопки.
pub fn draw_app_bar_title(ctx: &CanvasRenderingContext2d, title: &str) {
    ctx.set_fill_style_str("#263238");
    ctx.set_font("bold 19px Arial");
    let tw = text_width(ctx, title);
    let x = 68.0 + ((304.0 - 68.0 - tw) / 2.0).max(0.0);
    let _ = ctx.fill_text(title, x, 44.0);
}

/// Прямоугольник тактильной кнопки «🏠 Меню» в левой части App Bar.
/// Единый для всех разделов: y=16, h=44, только крупная иконка домика.
#[allow(dead_code)]
pub fn home_button_rect() -> (f64, f64, f64, f64) {
    (16.0, 16.0, 48.0, 44.0)
}

/// Геометрия сегментированного переключателя режимов (Segmented Control):
/// общая подложка-капсула (x=16, y=74, w=388, h=42) и прямоугольник i-й вкладки.
/// Единый стиль для «Органов», «Цветов», «Часов» и «Паровозика».
pub fn segmented_rect(i: usize, count: usize) -> (f64, f64, f64, f64) {
    let pad = 5.0;
    let gw = (CANVAS_W - 32.0 - pad * 2.0) / count as f64;
    (16.0 + pad + i as f64 * gw, 79.0, gw, 32.0)
}

/// Тактильная кнопка/карточка без серых рамок: мягкий нижний объёмный бортик
/// (тень со смещением +4px по Y цветом shadow) и сверху чистая карточка цвета bg
/// со скруглением r. Выглядит как в современных детских обучающих приложениях
/// и убирает визуальный шум.
pub fn draw_tactile_card(
    ctx: &CanvasRenderingContext2d,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    bg: &str,
    shadow: &str,
) {
    // Нижний объёмный бортик-тень (+4px по Y)
    ctx.begin_path();
    round_rect(ctx, x, y + 4.0, w, h, r);
    ctx.set_fill_style_str(shadow);
    ctx.fill();
    // Чистая карточка сверху
    ctx.begin_path();
    round_rect(ctx, x, y, w, h, r);
    ctx.set_fill_style_str(bg);
    ctx.fill();
}

/// Сегментированный переключатель режимов: светлая тактильная подложка-капсула
/// с мягкой тенью; активная вкладка выделена мягким насыщенным цветом (#1976d2
/// с белым текстом), неактивные — спокойный тёмно-серый текст без лишних рамок.
/// labels — подписи вкладок, active — индекс активной вкладки.
pub fn draw_segmented_control(
    ctx: &CanvasRenderingContext2d,
    labels: &[&str],
    active: usize,
) {
    let count = labels.len();
    // Подложка-капсула (тактильная, без серой рамки)
    draw_tactile_card(ctx, 16.0, 74.0, 388.0, 42.0, 14.0, "#ffffff", "#cfd8dc");
    for (i, label) in labels.iter().enumerate() {
        let (gx, gy, gw, gh) = segmented_rect(i, count);
        if i == active {
            ctx.begin_path();
            round_rect(ctx, gx, gy, gw, gh, 10.0);
            ctx.set_fill_style_str("#1976d2");
            ctx.fill();
            ctx.set_fill_style_str("#ffffff");
        } else {
            ctx.set_fill_style_str("#546e7a");
        }
        ctx.set_font("bold 13px Arial");
        let tw = text_width(ctx, label);
        let _ = ctx.fill_text(label, gx + (gw - tw) / 2.0, gy + gh / 2.0 + 5.0);
    }
}

/// Прямоугольник кнопки «Дальше →» / «Закрепить! →» в обучалке (внизу под башней)
pub fn tutorial_next_rect() -> (f64, f64, f64, f64) {
    (135.0, 720.0, 150.0, 52.0)
}

/// Значения кнопок мини-проверки обучалки: правильный час + два соседних (как в WhatHour)
pub fn tutorial_answer_value(target: u8, i: usize) -> u8 {
    match i {
        0 => {
            let v = target.saturating_sub(1);
            if v < 1 { 2 } else { v }
        }
        1 => target,
        _ => {
            let v = target + 1;
            if v > 12 { 11 } else { v }
        }
    }
}

pub fn answer_rect(i: usize) -> (f64, f64, f64, f64) {
    // Три кнопки-ответа внизу (на траве, под башней)
    let bw = 105.0;
    let gap = 28.0;
    let total = bw * 3.0 + gap * 2.0;
    let start_x = (CANVAS_W - total) / 2.0;
    (start_x + i as f64 * (bw + gap), 715.0, bw, 58.0)
}

pub fn answer_value(target: u8, i: usize) -> u8 {
    // Варианты: правильный и два соседних часа (в диапазоне 1..=12)
    match i {
        0 => {
            let v = target.saturating_sub(1);
            if v < 1 { 2 } else { v }
        }
        1 => target,
        _ => {
            let v = target + 1;
            if v > 12 { 11 } else { v }
        }
    }
}

pub fn point_in_rect(x: f64, y: f64, rx: f64, ry: f64, rw: f64, rh: f64) -> bool {
    x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
}

pub fn round_rect(ctx: &CanvasRenderingContext2d, x: f64, y: f64, w: f64, h: f64, r: f64) {
    ctx.move_to(x + r, y);
    ctx.line_to(x + w - r, y);
    ctx.quadratic_curve_to(x + w, y, x + w, y + r);
    ctx.line_to(x + w, y + h - r);
    ctx.quadratic_curve_to(x + w, y + h, x + w - r, y + h);
    ctx.line_to(x + r, y + h);
    ctx.quadratic_curve_to(x, y + h, x, y + h - r);
    ctx.line_to(x, y + r);
    ctx.quadratic_curve_to(x, y, x + r, y);
    ctx.close_path();
}

// ---------- Норка мышки ----------
pub fn draw_burrow(ctx: &CanvasRenderingContext2d, x: f64, y: f64) {
    // земляной бугорок с тёмной полостью
    ctx.begin_path();
    let _ = ctx.ellipse(x, y + 6.0, 34.0, 14.0, 0.0, std::f64::consts::PI, std::f64::consts::PI * 2.0);
    ctx.set_fill_style_str("#8d6e63");
    ctx.fill();

    // тёмная нора (вход)
    ctx.begin_path();
    let _ = ctx.ellipse(x, y + 4.0, 20.0, 12.0, 0.0, std::f64::consts::PI, std::f64::consts::PI * 2.0);
    ctx.set_fill_style_str("#3e2723");
    ctx.fill();

    // травинки у норки
    ctx.set_stroke_style_str("#66bb6a");
    ctx.set_line_width(2.0);
    for dx in [-30.0f64, -22.0, 24.0, 31.0] {
        ctx.begin_path();
        ctx.move_to(x + dx, y + 8.0);
        ctx.quadratic_curve_to(x + dx + 2.0, y - 2.0, x + dx + 5.0, y + 2.0);
        ctx.stroke();
    }
}

// ---------- Питомцы ----------
/// Универсальная отрисовка питомца: тело + уникальные черты для каждого вида
/// Отрисовка питомца: SVG-ассет если загружен, иначе векторная заглушка (draw_pet).
/// Поддержка squash & stretch через scale(x, y) вокруг центра.
pub fn draw_pet_image(ctx: &CanvasRenderingContext2d, assets: &Assets, x: f64, y: f64, angle_deg: f64, pet: Pet) {
    let key = match pet {
        Pet::Mouse => "mouse",
        Pet::Cat => "cat",
        Pet::Dog => "dog",
        Pet::Fox => "fox",
        Pet::Hamster => "hamster",
    };

    ctx.save();
    let _ = ctx.translate(x, y);
    let _ = ctx.rotate(angle_deg.to_radians());

    if let Some(img) = assets.get(key) {
        // SVG-иконка: рисуем с увеличением и squash & stretch
        let size = 56.0;
        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(img, -size / 2.0, -size / 2.0, size, size);
    } else {
        // Заглушка пока SVG не загружен — старая векторная отрисовка
        let _ = ctx.scale(1.5, 1.5);
        draw_pet(ctx, x * 0.0, y * 0.0, 0.0, pet); // рисует в локальных координатах (translate уже применён)
    }
    ctx.restore();
}

pub fn draw_pet(ctx: &CanvasRenderingContext2d, x: f64, y: f64, angle_deg: f64, pet: Pet) {
    ctx.save();
    let _ = ctx.translate(x, y);
    let _ = ctx.rotate(angle_deg.to_radians());
    // Увеличенный масштаб — чтобы питомца было хорошо видно
    let _ = ctx.scale(1.5, 1.5);

    let body = pet.body_color();
    let ear = pet.ear_color();

    // Хвост (свой для каждого вида)
    draw_pet_tail(ctx, pet);

    // Тело (oval)
    ctx.begin_path();
    ctx.save();
    let _ = ctx.scale(1.0, 0.75);
    let _ = ctx.arc(0.0, 0.0, 14.0, 0.0, std::f64::consts::PI * 2.0);
    ctx.restore();
    ctx.set_fill_style_str(body);
    ctx.fill();

    // Уши (разной формы для каждого вида)
    draw_pet_ears(ctx, pet, body, ear);

    // Глазки
    for side in [-1.0f64, 1.0] {
        ctx.begin_path();
        let _ = ctx.arc(side * 5.0, -2.0, 2.2, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#263238");
        ctx.fill();
    }

    // Носик и мордочка — свои для каждого вида
    draw_pet_face(ctx, pet);

    ctx.restore();
}

pub fn draw_pet_tail(ctx: &CanvasRenderingContext2d, pet: Pet) {
    match pet {
        Pet::Mouse => {
            // Тонкий розовый хвостик
            ctx.begin_path();
            ctx.move_to(0.0, 8.0);
            ctx.quadratic_curve_to(14.0, 16.0, 20.0, 6.0);
            ctx.set_stroke_style_str("#f48fb1");
            ctx.set_line_width(2.5);
            ctx.stroke();
        }
        Pet::Cat => {
            // Длинный изогнутый хвост
            ctx.begin_path();
            ctx.move_to(6.0, 8.0);
            ctx.quadratic_curve_to(24.0, 14.0, 22.0, -4.0);
            ctx.set_stroke_style_str("#ff9800");
            ctx.set_line_width(5.0);
            ctx.set_line_cap("round".into());
            ctx.stroke();
        }
        Pet::Dog => {
            // Короткий виляющий хвост
            ctx.begin_path();
            ctx.move_to(8.0, 4.0);
            ctx.quadratic_curve_to(18.0, -2.0, 16.0, -10.0);
            ctx.set_stroke_style_str("#a1887f");
            ctx.set_line_width(5.0);
            ctx.set_line_cap("round".into());
            ctx.stroke();
        }
        Pet::Fox => {
            // Пушистый хвост с белым кончиком
            ctx.begin_path();
            ctx.move_to(6.0, 8.0);
            ctx.quadratic_curve_to(26.0, 16.0, 24.0, 0.0);
            ctx.set_stroke_style_str("#e64a19");
            ctx.set_line_width(8.0);
            ctx.set_line_cap("round".into());
            ctx.stroke();
            ctx.begin_path();
            let _ = ctx.arc(24.0, 1.0, 4.5, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#ffffff");
            ctx.fill();
        }
        Pet::Hamster => {
            // Короткий хвостик
            ctx.begin_path();
            ctx.move_to(8.0, 6.0);
            ctx.quadratic_curve_to(14.0, 10.0, 13.0, 4.0);
            ctx.set_stroke_style_str("#ffb74d");
            ctx.set_line_width(3.0);
            ctx.set_line_cap("round".into());
            ctx.stroke();
        }
    }
}

pub fn draw_pet_ears(ctx: &CanvasRenderingContext2d, pet: Pet, body: &str, ear: &str) {
    match pet {
        Pet::Mouse | Pet::Hamster => {
            // Круглые ушки сверху
            for side in [-1.0f64, 1.0] {
                ctx.begin_path();
                let _ = ctx.arc(side * 9.0, -10.0, 6.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(body);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(side * 9.0, -10.0, 3.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str(ear);
                ctx.fill();
            }
        }
        Pet::Cat => {
            // Острые треугольные ушки
            for side in [-1.0f64, 1.0] {
                ctx.begin_path();
                ctx.move_to(side * 4.0, -8.0);
                ctx.line_to(side * 11.0, -16.0);
                ctx.line_to(side * 12.0, -6.0);
                ctx.close_path();
                ctx.set_fill_style_str(body);
                ctx.fill();
                ctx.begin_path();
                ctx.move_to(side * 6.0, -8.5);
                ctx.line_to(side * 10.0, -13.0);
                ctx.line_to(side * 10.5, -7.5);
                ctx.close_path();
                ctx.set_fill_style_str(ear);
                ctx.fill();
            }
        }
        Pet::Dog => {
            // Висячие ушки по бокам
            for side in [-1.0f64, 1.0] {
                ctx.begin_path();
                ctx.save();
                let _ = ctx.translate(side * 11.0, -2.0);
                let _ = ctx.rotate(side * 0.5);
                let _ = ctx.ellipse(0.0, 4.0, 5.0, 9.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.restore();
                ctx.set_fill_style_str(ear);
                ctx.fill();
            }
        }
        Pet::Fox => {
            // Большие острые ушки
            for side in [-1.0f64, 1.0] {
                ctx.begin_path();
                ctx.move_to(side * 3.0, -7.0);
                ctx.line_to(side * 12.0, -18.0);
                ctx.line_to(side * 13.0, -5.0);
                ctx.close_path();
                ctx.set_fill_style_str(body);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(side * 11.5, -16.5, 2.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#263238");
                ctx.fill();
            }
        }
    }
}

pub fn draw_pet_face(ctx: &CanvasRenderingContext2d, pet: Pet) {
    match pet {
        Pet::Mouse => {
            // Розовый носик + усики
            ctx.begin_path();
            let _ = ctx.arc(0.0, 5.0, 2.5, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#f06292");
            ctx.fill();
            ctx.set_stroke_style_str("#90a4ae");
            ctx.set_line_width(1.0);
            for side in [-1.0f64, 1.0] {
                ctx.begin_path();
                ctx.move_to(side * 3.0, 5.0);
                ctx.line_to(side * 12.0, 3.0);
                ctx.stroke();
            }
        }
        Pet::Cat => {
            // Треугольный нос + усы
            ctx.begin_path();
            ctx.move_to(-2.5, 4.0);
            ctx.line_to(2.5, 4.0);
            ctx.line_to(0.0, 7.0);
            ctx.close_path();
            ctx.set_fill_style_str("#f06292");
            ctx.fill();
            ctx.set_stroke_style_str("#e0e0e0");
            ctx.set_line_width(1.0);
            for side in [-1.0f64, 1.0] {
                ctx.begin_path();
                ctx.move_to(side * 3.0, 5.0);
                ctx.line_to(side * 13.0, 4.0);
                ctx.stroke();
            }
        }
        Pet::Dog => {
            // Больший чёрный нос + язык
            ctx.begin_path();
            let _ = ctx.ellipse(0.0, 4.5, 3.5, 2.8, 0.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#3e2723");
            ctx.fill();
            ctx.begin_path();
            let _ = ctx.ellipse(0.0, 8.5, 2.5, 3.5, 0.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#ef9a9a");
            ctx.fill();
        }
        Pet::Fox => {
            // Чёрный нос + белая мордочка
            ctx.begin_path();
            let _ = ctx.ellipse(0.0, 8.0, 6.0, 5.0, 0.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#ffffff");
            ctx.fill();
            ctx.begin_path();
            let _ = ctx.arc(0.0, 5.5, 2.2, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#263238");
            ctx.fill();
        }
        Pet::Hamster => {
            // Розовый носик + щёчки
            ctx.begin_path();
            let _ = ctx.arc(0.0, 4.5, 2.0, 0.0, std::f64::consts::PI * 2.0);
            ctx.set_fill_style_str("#f06292");
            ctx.fill();
            for side in [-1.0f64, 1.0] {
                ctx.begin_path();
                let _ = ctx.arc(side * 8.0, 3.0, 4.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#ffe0b2");
                ctx.fill();
            }
        }
    }
}

pub fn draw_star(ctx: &CanvasRenderingContext2d, cx: f64, cy: f64, r: f64) {
    ctx.begin_path();
    for i in 0..10 {
        let angle = std::f64::consts::FRAC_PI_2 * -1.0 + i as f64 * std::f64::consts::PI / 5.0;
        let radius = if i % 2 == 0 { r } else { r * 0.45 };
        let px = cx + angle.cos() * radius;
        let py = cy + angle.sin() * radius;
        if i == 0 {
            ctx.move_to(px, py);
        } else {
            ctx.line_to(px, py);
        }
    }
    ctx.close_path();
    ctx.set_fill_style_str("#fbc02d");
    ctx.fill();
    ctx.set_stroke_style_str("#f57f17");
    ctx.set_line_width(1.5);
    ctx.stroke();
}

/// Жетонная доска «5 шагов до награды» (Блок A ROADMAP): аккуратная
/// тактильная капсула-плашка с 5 звёздочками-жетонами в ряд. Ребёнок наглядно
/// видит, сколько заданий осталось до завершения серии из 5 шагов.
///
/// `step` — счётчик верных ответов раздела. Показ заполненных жетонов:
/// - `i < step % 5` — обычные шаги серии;
/// - при `step > 0 && step % 5 == 0` (пауза победы) горят ВСЕ 5 звёзд.
/// Оставшиеся шаги — светло-серый контур звёздочки (`#cfd8dc`).
pub fn draw_token_board(ctx: &CanvasRenderingContext2d, step: u32, cx: f64, cy: f64) {
    // Тактильная капсула-плашка по центру (cx, cy)
    let w = 180.0;
    let h = 28.0;
    draw_tactile_card(ctx, cx - w / 2.0, cy - h / 2.0, w, h, 14.0, "rgba(255,255,255,0.82)", "#cfd8dc");

    // 5 звёздочек в ряд: шаг 28, радиус 8
    let r = 8.0;
    let step_x = 28.0;
    let total_w = step_x * 4.0; // от первой до последней вершины
    let start_x = cx - total_w / 2.0;
    let filled = if step > 0 && step % 5 == 0 { 5 } else { (step % 5) as usize };
    for i in 0..5 {
        let sx = start_x + i as f64 * step_x;
        if i < filled {
            // Выполненный шаг — яркая золотая звезда
            draw_star(ctx, sx, cy, r);
        } else {
            // Оставшийся шаг — светло-серый контур звёздочки
            ctx.begin_path();
            for k in 0..10 {
                let angle = std::f64::consts::FRAC_PI_2 * -1.0 + k as f64 * std::f64::consts::PI / 5.0;
                let radius = if k % 2 == 0 { r } else { r * 0.45 };
                let px = sx + angle.cos() * radius;
                let py = cy + angle.sin() * radius;
                if k == 0 {
                    ctx.move_to(px, py);
                } else {
                    ctx.line_to(px, py);
                }
            }
            ctx.close_path();
            ctx.set_stroke_style_str("#cfd8dc");
            ctx.set_line_width(1.5);
            ctx.stroke();
        }
    }
}

pub fn text_width(ctx: &CanvasRenderingContext2d, text: &str) -> f64 {
    ctx.measure_text(text).map(|m| m.width()).unwrap_or(0.0)
}

/// Умный перенос текста по словам: строки собираются так, чтобы ширина каждой
/// была не больше max_w; строки рисуются по центру cx (если строк две —
/// симметрично вокруг cy с шагом line_height). Подписи на карточках никогда
/// не вылезает за края.
pub fn draw_wrapped_text(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    cx: f64,
    cy: f64,
    max_w: f64,
    line_height: f64,
) {
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return;
    }
    // Собираем строки, не превышающие max_w
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in words {
        if cur.is_empty() {
            cur.push_str(w);
        } else if text_width(ctx, &format!("{} {}", cur, w)) <= max_w {
            cur.push(' ');
            cur.push_str(w);
        } else {
            lines.push(cur.clone());
            cur.clear();
            cur.push_str(w);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    // Рисуем строки по центру: 1 строка — на cy, 2 строки — симметрично вокруг cy
    let n = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let y = if n == 1 {
            cy
        } else {
            cy - line_height * ((n - 1) as f64 / 2.0) + i as f64 * line_height
        };
        let tw = text_width(ctx, line);
        let _ = ctx.fill_text(line, cx - tw / 2.0, y);
    }
}
