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
pub const TOWER_TOP: f64 = 213.0; // низ крыши (верх башни) — опущено на 18px, чтобы колокол не упирался в бейдж
pub const TOWER_BOTTOM: f64 = 658.0; // низ башни
pub const TOWER_HW: f64 = 130.0; // половина ширины башни
pub const ROOF_H: f64 = 58.0;

// Циферблат внутри башни
pub const DIAL_CX: f64 = 210.0;
pub const DIAL_CY: f64 = 333.0; // опущен на 18px вместе с башней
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
    /// Солнечно: тёплое солнце с ореолом и лучиками + 3–4 пушистых облака
    Sunny,
    /// Облачно: солнце прячется, 5–6 объёмных облаков разного размера
    Cloudy,
    /// Тихий дождик: серо-голубые облака + спокойные полупрозрачные капли
    Rainy,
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

    /// Плавный переход к следующему состоянию (цикл: Солнечно -> Облачно -> Дождик)
    pub fn next(&mut self) {
        self.current = match self.current {
            Weather::Sunny => Weather::Cloudy,
            Weather::Cloudy => Weather::Rainy,
            Weather::Rainy => Weather::Sunny,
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

/// Прямоугольник кнопки-переключателя «Минуты» (справа над башней)
pub fn minute_toggle_rect() -> (f64, f64, f64, f64) {
    // Левый верхний угол: не наезжает на бейдж задания (по центру), шпиль и крышу
    (12.0, 78.0, 118.0, 34.0)
}

/// Прямоугольник кнопки уровня сложности «Время: :00/:30/1⁄4/5 мин»
/// (справа над башней, под бейджем счёта звёзд)
pub fn difficulty_rect() -> (f64, f64, f64, f64) {
    (288.0, 122.0, 120.0, 34.0)
}

#[allow(dead_code)]
pub fn score_badge_rect() -> (f64, f64, f64, f64) {
    // Единая верхняя панель (App Bar): правый край — бейдж «⭐ N» на линии y=16..60
    (316.0, 16.0, 88.0, 44.0)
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

pub fn text_width(ctx: &CanvasRenderingContext2d, text: &str) -> f64 {
    ctx.measure_text(text).map(|m| m.width()).unwrap_or(0.0)
}
