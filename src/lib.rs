//! Мои часы и Весёлый паровозик — мини-игра для обучения счёту времени.
//! Структура: common.rs (общее), clock.rs (часы), train.rs (паровозик).

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, PointerEvent};

mod utils;
mod common;
mod clock;
mod train;
mod colors;
mod organs;

use common::{Assets, Cloud, Rng, Spring, CANVAS_H, CANVAS_W};

/// Экраны приложения: главное меню и обучающие разделы
pub enum Screen {
    Menu,
    Clock(clock::ClockApp),
    Train(train::TrainApp),
    Colors(colors::ColorsApp),
    Organs(organs::OrgansApp),
}

/// Общий счётчик звёзд (localStorage) — виден во всех экранах
pub struct Score {
    pub total: u32,
    pub spring: Spring,
}

const SCORE_KEY: &str = "clock_game_score";

impl Score {
    fn load() -> u32 {
        web_sys::window()
            .and_then(|w| w.local_storage().ok())
            .flatten()
            .and_then(|s| s.get_item(SCORE_KEY).ok())
            .flatten()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0)
    }

    fn save(&self) {
        if let Some(window) = web_sys::window() {
            if let Ok(Some(storage)) = window.local_storage() {
                let _ = storage.set_item(SCORE_KEY, &self.total.to_string());
            }
        }
    }

    fn bump(&mut self) {
        self.total += 1;
        self.save();
        // Пружина бейджа: 1.35 -> 1.0 с отскоком
        self.spring.value = 1.35;
        self.spring.velocity = 0.0;
        self.spring.set_target(1.0);
    }
}

/// Общий контекст, который игры получают от App (ctx, ассеты, облака, счёт, погода)
pub struct SharedRef<'a> {
    pub ctx: &'a mut CanvasRenderingContext2d,
    pub assets: &'a mut Assets,
    pub clouds: &'a mut Vec<Cloud>,
    pub score: &'a mut Score,
    pub reset_confirm: &'a mut bool,
    pub weather: &'a mut crate::common::WeatherState,
}

/// Верхний уровень приложения: экран + общие ресурсы (ассеты, облака, счёт)
pub struct App {
    pub canvas: HtmlCanvasElement,
    pub ctx: CanvasRenderingContext2d,
    screen: Screen,
    pub rng: Rng,
    tick_count: u64,
    pub assets: Assets,
    pub last_frame_ms: f64,
    pub score: Score,
    pub clouds: Vec<Cloud>,
    /// Запрошено ли подтверждение сброса счёта (меню)
    pub reset_confirm: bool,
    /// Живая сменяемая погода на фоне (Солнечно -> Облачно -> Тихий дождик)
    pub weather: crate::common::WeatherState,
}

impl App {
    fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let ctx = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("Нет 2D контекста"))?
            .dyn_into::<CanvasRenderingContext2d>()?;

        canvas.set_width(CANVAS_W as u32);
        canvas.set_height(CANVAS_H as u32);

        let seed = js_sys::Date::now() as u32;
        let mut assets = Assets::new();
        assets.load_all();

        Ok(Self {
            canvas,
            ctx,
            screen: Screen::Menu,
            rng: Rng(seed.max(1)),
            tick_count: 0,
            assets,
            last_frame_ms: js_sys::Date::now(),
            score: Score { total: Score::load(), spring: Spring::new(1.0) },
            reset_confirm: false,
            weather: crate::common::WeatherState::new(),
            clouds: vec![
                Cloud { x: 60.0, y: 150.0, speed: 8.0, scale: 1.0 },
                Cloud { x: 260.0, y: 95.0, speed: 5.0, scale: 0.7 },
                Cloud { x: 380.0, y: 175.0, speed: 11.0, scale: 0.85 },
            ],
        })
    }

    /// Переход между экранами (меню <-> игры)
    fn goto(&mut self, screen: Screen) {
        self.screen = screen;
        self.draw();
    }

    /// Вызывается каждый кадр
    fn tick(&mut self) {
        self.tick_count += 1;
        let now_ms = js_sys::Date::now();
        let dt = ((now_ms - self.last_frame_ms) / 1000.0).clamp(0.0, 0.05);
        self.last_frame_ms = now_ms;

        // Пружина бейджа счёта (общая для всех экранов)
        self.score.spring.step(dt);

        // Живая погода: плавная смена состояний каждые ~25 секунд
        self.weather.tick(dt);

        // Облака плывут на всех экранах
        for cloud in self.clouds.iter_mut() {
            cloud.x += cloud.speed * dt;
            if cloud.x > CANVAS_W + 50.0 {
                cloud.x = -50.0;
            }
        }

        // Флаги от игр: возврат в меню / +1 к счёту обрабатываем здесь
        let mut go_menu = false;
        {
            let screen_ref = &mut self.screen;
            match screen_ref {
                Screen::Clock(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Train(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Colors(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Organs(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Menu => {}
            }
        }
        if go_menu {
            self.screen = Screen::Menu;
            self.draw();
            return;
        }

        // Тик игры: screen и остальные поля не пересекаются — берём через указатели
        let screen_ptr: *mut Screen = &mut self.screen;
        let ctx_ptr: *mut CanvasRenderingContext2d = &mut self.ctx;
        let assets_ptr: *mut Assets = &mut self.assets;
        let clouds_ptr: *mut Vec<Cloud> = &mut self.clouds;
        let score_ptr: *mut Score = &mut self.score;
        unsafe {
            match &mut *screen_ptr {
                Screen::Menu => menu_tick(&mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
                Screen::Clock(app) => clock_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
                Screen::Train(app) => train_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
                Screen::Colors(app) => colors_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
                Screen::Organs(app) => organs_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
            }
        }

        // Меню перерисовываем каждый кадр: облака плывут, а кнопки сброса
        // счёта должны сразу показывать подтверждение (раньше меню не рисовалось
        // вообще и счётчик «застревал» на старом значении)
        if matches!(self.screen, Screen::Menu) {
            self.draw();
        }
    }

    fn draw(&mut self) {
        let screen_ptr: *mut Screen = &mut self.screen;
        let ctx_ptr: *mut CanvasRenderingContext2d = &mut self.ctx;
        let assets_ptr: *mut Assets = &mut self.assets;
        let clouds_ptr: *mut Vec<Cloud> = &mut self.clouds;
        let score_ptr: *mut Score = &mut self.score;
        unsafe {
            match &mut *screen_ptr {
                Screen::Menu => menu_draw(&mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
                Screen::Clock(app) => clock_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
                Screen::Train(app) => train_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
                Screen::Colors(app) => colors_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
                Screen::Organs(app) => organs_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                }),
            }
        }
    }

    fn on_pointer_down(&mut self, x: f64, y: f64) {
        let mut new_screen = None;
        let mut need_redraw = false;
        {
            let screen_ref = &mut self.screen;
            match screen_ref {
                Screen::Menu => {
                    let ctx_ptr: *mut CanvasRenderingContext2d = &mut self.ctx;
                    let assets_ptr: *mut Assets = &mut self.assets;
                    let clouds_ptr: *mut Vec<Cloud> = &mut self.clouds;
                    let score_ptr: *mut Score = &mut self.score;
                    unsafe {
                        new_screen = menu::click(&mut SharedRef {
                            ctx: &mut *ctx_ptr,
                            assets: &mut *assets_ptr,
                            clouds: &mut *clouds_ptr,
                            score: &mut *score_ptr,
                            reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                        }, x, y);
                    }
                    need_redraw = true; // сразу показать подтверждение сброса / новый экран
                }
                Screen::Clock(app) => {
                    app.on_mouse_down(x, y);
                    if app.redraw_requested {
                        app.redraw_requested = false;
                        need_redraw = true;
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    }
                }
                Screen::Train(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw(); // паровозик перерисовывается сразу
                    }
                }
                Screen::Colors(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Organs(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
            }
        }
        if let Some(s) = new_screen {
            self.goto(s);
        } else if need_redraw {
            self.draw();
        }
    }

    fn on_pointer_move(&mut self, x: f64, y: f64) {
        match &mut self.screen {
            Screen::Menu => {}
            Screen::Clock(app) => app.on_mouse_move(x, y),
            Screen::Train(app) => app.on_mouse_move(x, y),
            Screen::Colors(app) => app.on_mouse_move(x, y),
            Screen::Organs(app) => app.on_mouse_move(x, y),
        }
    }

    fn on_pointer_up(&mut self) {
        match &mut self.screen {
            Screen::Menu => {}
            Screen::Clock(app) => {
                app.on_mouse_up();
                if app.redraw_requested {
                    app.redraw_requested = false;
                    self.draw();
                }
            }
            Screen::Train(app) => app.on_mouse_up(),
            Screen::Colors(app) => app.on_mouse_up(),
            Screen::Organs(app) => app.on_mouse_up(),
        }
    }
}

// ---------- Отрисовка/логика меню и мосты к играм ----------

fn menu_draw(shared: &mut SharedRef) {
    menu::draw(shared);
}

fn menu_tick(shared: &mut SharedRef) {
    menu::tick(shared);
}

fn clock_draw(clock_app: &mut clock::ClockApp, shared: &mut SharedRef) {
    clock_app.draw_with(shared);
}

fn clock_tick(clock_app: &mut clock::ClockApp, shared: &mut SharedRef) {
    clock_app.tick_with(shared);
}

fn train_draw(train_app: &mut train::TrainApp, shared: &mut SharedRef) {
    train_app.draw_with(shared);
}

fn train_tick(train_app: &mut train::TrainApp, shared: &mut SharedRef) {
    train_app.tick_with(shared);
}

fn colors_draw(colors_app: &mut colors::ColorsApp, shared: &mut SharedRef) {
    colors_app.draw_with(shared);
}

fn colors_tick(colors_app: &mut colors::ColorsApp, shared: &mut SharedRef) {
    colors_app.tick_with(shared);
}

fn organs_draw(organs_app: &mut organs::OrgansApp, shared: &mut SharedRef) {
    organs_app.draw_with(shared);
}

fn organs_tick(organs_app: &mut organs::OrgansApp, shared: &mut SharedRef) {
    organs_app.tick_with(shared);
}

// ---------- Модуль меню ----------
mod menu {
    use super::*;
    use crate::common::{round_rect, text_width, draw_star};

    /// Вид векторной иконки карточки игры в меню
    #[derive(Clone, Copy)]
    enum CardIcon {
        Clock,
        Train,
        Palette,
        Heart,
    }

    /// Прямоугольники карточек-игр в меню: 4 широкие горизонтальные плашки
    /// в один столбик (на всю ширину с отступами по бокам)
    fn card_clock() -> (f64, f64, f64, f64) {
        (20.0, 200.0, 380.0, 95.0)
    }

    /// Кнопка «Сбросить счёт» (рядом с бейджем ⭐, требует подтверждения)
    pub fn reset_btn() -> (f64, f64, f64, f64) {
        (232.0, 78.0, 84.0, 34.0)
    }

    /// Кнопки подтверждения сброса: Да (0) / Нет (1)
    pub fn reset_choice_rect(i: usize) -> (f64, f64, f64, f64) {
        match i {
            0 => (70.0, 400.0, 130.0, 52.0),
            _ => (220.0, 400.0, 130.0, 52.0),
        }
    }

    fn card_train() -> (f64, f64, f64, f64) {
        (20.0, 310.0, 380.0, 95.0)
    }

    /// Карточка «Цвета»
    fn card_colors() -> (f64, f64, f64, f64) {
        (20.0, 420.0, 380.0, 95.0)
    }

    /// Карточка «Органы человека»
    fn card_organs() -> (f64, f64, f64, f64) {
        (20.0, 530.0, 380.0, 95.0)
    }

    pub fn draw(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        // Небо и лужайка — общий стиль
        ctx.set_fill_style_str("#dbeefe");
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        ctx.set_fill_style_str("#a5d6a7");
        ctx.fill_rect(0.0, 620.0, CANVAS_W, CANVAS_H - 620.0);

        // Живая погода + облака (общая отрисовка неба для всех разделов)
        draw_clouds(shared);

        // Заголовок (ниже панели со звёздами и кнопкой сброса, чтобы не наезжал)
        ctx.set_fill_style_str("#37474f");
        ctx.set_font("bold 28px Arial");
        let title = "Выбери игру";
        let tw = text_width(&ctx, title);
        let _ = ctx.fill_text(title, (CANVAS_W - tw) / 2.0, 165.0);

        // Бейдж общего счёта звёзд (справа вверху, как в играх)
        draw_score_badge(shared);

        // Кнопка сброса счёта (плашка подтверждения рисуется поверх карточек в конце)
        draw_reset_button(shared);

        // Сетка из 4 широких горизонтальных плашек в столбик — все игры
        // помещаются на экране без скролла, текст гарантированно внутри
        draw_card(ctx.clone(), card_clock(), "#e8f5e9", "#2e7d32", CardIcon::Clock, "Мои часы", "Научись читать время");
        draw_card(ctx.clone(), card_train(), "#fff3e0", "#e65100", CardIcon::Train, "Весёлый паровозик", "Учись считать: плюс и минус");
        draw_card(ctx.clone(), card_colors(), "#fce4ec", "#c2185b", CardIcon::Palette, "Цвета", "Изучай цвета и оттенки");
        draw_card(ctx, card_organs(), "#e3f2fd", "#1565c0", CardIcon::Heart, "Органы человека", "Узнай, как устроено тело");

        // Плашка «Точно сбросить?» — поверх карточек, чтобы их не перекрывала
        if *shared.reset_confirm {
            draw_reset_confirm(shared);
        }
    }

    /// Вид векторной иконки карточки (canvas-рисование, без эмодзи —
    /// одинаково на iPhone, Android и ПК)
    fn draw_card(ctx: CanvasRenderingContext2d, rect: (f64, f64, f64, f64), bg: &str, accent: &str, icon: CardIcon, title: &str, subtitle: &str) {
        let (x, y, w, h) = rect;
        ctx.begin_path();
        round_rect(&ctx, x, y, w, h, 18.0);
        ctx.set_fill_style_str(bg);
        ctx.fill();
        ctx.set_stroke_style_str(accent);
        ctx.set_line_width(3.0);
        ctx.stroke();

        // Векторная иконка слева в круглой плашке
        let icon_cx = x + 48.0;
        let icon_cy = y + h / 2.0;
        ctx.begin_path();
        let _ = ctx.arc(icon_cx, icon_cy, 30.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#ffffff");
        ctx.fill();
        ctx.set_stroke_style_str(accent);
        ctx.set_line_width(2.5);
        ctx.stroke();
        match icon {
            CardIcon::Clock => {
                // Часы: циферблат со стрелками
                ctx.set_stroke_style_str("#2e7d32");
                ctx.set_line_width(2.5);
                ctx.begin_path();
                let _ = ctx.arc(icon_cx, icon_cy, 18.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(icon_cx, icon_cy);
                ctx.line_to(icon_cx, icon_cy - 12.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(icon_cx, icon_cy);
                ctx.line_to(icon_cx + 9.0, icon_cy + 4.0);
                ctx.stroke();
            }
            CardIcon::Train => {
                // Паровозик: корпус, кабина, колёса, дым
                ctx.set_fill_style_str("#e65100");
                ctx.begin_path();
                round_rect(&ctx, icon_cx - 20.0, icon_cy - 4.0, 30.0, 14.0, 3.0);
                ctx.fill();
                ctx.begin_path();
                round_rect(&ctx, icon_cx + 4.0, icon_cy - 12.0, 14.0, 22.0, 3.0);
                ctx.fill();
                ctx.set_fill_style_str("#4e342e");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 12.0, icon_cy + 12.0, 5.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(icon_cx + 8.0, icon_cy + 12.0, 5.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Дым
                ctx.set_fill_style_str("#90a4ae");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 14.0, icon_cy - 12.0, 4.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 8.0, icon_cy - 17.0, 3.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
            CardIcon::Palette => {
                // Палитра: круг с цветными точками
                ctx.set_stroke_style_str("#c2185b");
                ctx.set_line_width(2.5);
                ctx.begin_path();
                let _ = ctx.arc(icon_cx, icon_cy, 18.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                let dots: [(&str, f64, f64); 4] = [
                    ("#e53935", -7.0, -6.0),
                    ("#1e88e5", 7.0, -6.0),
                    ("#fdd835", -7.0, 7.0),
                    ("#43a047", 7.0, 7.0),
                ];
                for (color, dx, dy) in dots.iter() {
                    ctx.set_fill_style_str(color);
                    ctx.begin_path();
                    let _ = ctx.arc(icon_cx + *dx, icon_cy + *dy, 5.0, 0.0, std::f64::consts::PI * 2.0);
                    ctx.fill();
                }
            }
            CardIcon::Heart => {
                // Красное сердце (векторное, без эмодзи 🫀)
                ctx.set_fill_style_str("#c62828");
                let hx = icon_cx;
                let hy = icon_cy - 2.0;
                ctx.begin_path();
                let _ = ctx.arc(hx - 6.0, hy - 3.0, 7.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(hx + 6.0, hy - 3.0, 7.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                ctx.move_to(hx - 13.0, hy - 0.5);
                ctx.line_to(hx, hy + 13.0);
                ctx.line_to(hx + 13.0, hy - 0.5);
                ctx.close_path();
                ctx.fill();
            }
        }

        // Заголовок и подзаголовок (текст справа от иконки, гарантированно внутри)
        ctx.set_fill_style_str(accent);
        ctx.set_font("bold 20px Arial");
        let _ = ctx.fill_text(title, x + 92.0, y + h / 2.0 - 6.0);
        ctx.set_font("14px Arial");
        ctx.set_fill_style_str("#546e7a");
        let _ = ctx.fill_text(subtitle, x + 92.0, y + h / 2.0 + 18.0);
    }

    /// Живая погода (общая): солнце/облака/дождик с плавной сменой состояний.
    /// Вызывается из draw_clouds и menu::draw — живое небо работает во всех
    /// разделах игры (кроме ночного режима в «Покрутить», где небо своё).
    fn draw_weather(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        let w = &shared.weather;
        let t = w.transition; // 0.0..1.0 — плавность перехода
        let now = js_sys::Date::now() / 1000.0;

        match w.current {
            crate::common::Weather::Sunny => {
                // Тёплое мягкое солнце в правом верхнем углу с полупрозрачным ореолом
                // и плавно вращающимися лучиками
                let sun_x = 350.0;
                let sun_y = 90.0;
                let sun_r = 26.0;
                // Ореол (мягкое свечение)
                ctx.save();
                ctx.set_global_alpha(0.25 * t);
                ctx.begin_path();
                let _ = ctx.arc(sun_x, sun_y, sun_r + 18.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#fdd835");
                ctx.fill();
                ctx.restore();
                // Лучики (плавно вращаются)
                ctx.save();
                ctx.set_global_alpha(0.7 * t);
                ctx.set_stroke_style_str("#fdd835");
                ctx.set_line_width(3.0);
                ctx.set_line_cap("round".into());
                let rot = now * 0.15;
                for i in 0..8 {
                    let a = rot + i as f64 * std::f64::consts::PI / 4.0;
                    ctx.begin_path();
                    ctx.move_to(sun_x + a.cos() * (sun_r + 6.0), sun_y + a.sin() * (sun_r + 6.0));
                    ctx.line_to(sun_x + a.cos() * (sun_r + 14.0), sun_y + a.sin() * (sun_r + 14.0));
                    ctx.stroke();
                }
                ctx.restore();
                // Само солнце
                ctx.save();
                ctx.set_global_alpha(t);
                ctx.begin_path();
                let _ = ctx.arc(sun_x, sun_y, sun_r, 0.0, std::f64::consts::PI * 2.0);
                ctx.set_fill_style_str("#fdd835");
                ctx.fill();
                ctx.restore();
            }
            crate::common::Weather::Cloudy => {
                // Солнце мягко прячется — просто не рисуем (облака рисуются ниже)
            }
            crate::common::Weather::Rainy => {
                // Тихий дождик: спокойные полупрозрачные капли падают на траву
                ctx.save();
                ctx.set_global_alpha(0.5 * t);
                ctx.set_stroke_style_str("rgba(100, 181, 246, 0.5)");
                ctx.set_line_width(2.0);
                ctx.set_line_cap("round".into());
                // Капли: детерминированные позиции + плавное падение по времени
                for i in 0..14 {
                    let seed_x = 30.0 + (i as f64 * 67.0) % 360.0;
                    let phase = (now * 0.5 + i as f64 * 0.37) % 1.0;
                    let drop_y = 120.0 + phase * 480.0;
                    // Тонкий наклонный штрих
                    ctx.begin_path();
                    ctx.move_to(seed_x, drop_y);
                    ctx.line_to(seed_x - 3.0, drop_y + 12.0);
                    ctx.stroke();
                }
                ctx.restore();
            }
        }
    }

    /// Облака (общие): рисуются на всех экранах вместе с живой погодой
    pub fn draw_clouds(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        // Живая погода (солнце/дождик) рисуется под облаками
        draw_weather(shared);
        for cloud in shared.clouds.iter() {
            let s = cloud.scale;
            let circles: [(f64, f64, f64); 5] = [
                (-24.0 * s, 4.0 * s, 16.0 * s),
                (0.0 * s, -6.0 * s, 22.0 * s),
                (22.0 * s, 2.0 * s, 17.0 * s),
                (-8.0 * s, 8.0 * s, 14.0 * s),
                (10.0 * s, 9.0 * s, 13.0 * s),
            ];
            // В дождик облака мягко серо-голубые (#cfd8dc), иначе белые
            let fill = if shared.weather.current == crate::common::Weather::Rainy {
                "rgba(207, 216, 220, 0.9)"
            } else {
                "rgba(255,255,255,0.85)"
            };
            ctx.set_fill_style_str(fill);
            for (dx, dy, r) in circles.iter() {
                ctx.begin_path();
                let _ = ctx.arc(cloud.x + dx, cloud.y + dy, *r, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
        }
    }

    /// Бейдж «⭐ N» с пружинной анимацией — общий для всех экранов
    pub fn draw_score_badge(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        let (bx, by, bw, bh) = (323.0, 78.0, 85.0, 34.0);
        let scale = shared.score.spring.value.clamp(0.8, 1.6);
        let cx = bx + bw / 2.0;
        let cy = by + bh / 2.0;
        ctx.save();
        let _ = ctx.translate(cx, cy);
        let _ = ctx.scale(scale, scale);
        ctx.begin_path();
        round_rect(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 12.0);
        ctx.set_fill_style_str("#fff8e1");
        ctx.fill();
        ctx.set_stroke_style_str("#f9a825");
        ctx.set_line_width(2.5);
        ctx.stroke();
        let num = format!("{}", shared.score.total);
        ctx.set_font("bold 20px Arial");
        let nw = text_width(&ctx, &num);
        let star_r = 8.0;
        let gap = 6.0;
        let total_w = star_r * 2.0 + gap + nw;
        let start_x = -total_w / 2.0;
        draw_star(&ctx, start_x + star_r, 0.0, star_r);
        ctx.set_fill_style_str("#e65100");
        let _ = ctx.fill_text(&num, start_x + star_r * 2.0 + gap, 7.0);
        ctx.restore();
    }

    /// Кнопка «Сбросить счёт» рядом с бейджем ⭐
    fn draw_reset_button(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        let (bx, by, bw, bh) = reset_btn();
        ctx.begin_path();
        round_rect(&ctx, bx, by, bw, bh, 10.0);
        ctx.set_fill_style_str("#ffebee");
        ctx.fill();
        ctx.set_stroke_style_str("#ef9a9a");
        ctx.set_line_width(2.0);
        ctx.stroke();
        ctx.set_fill_style_str("#c62828");
        ctx.set_font("bold 12px Arial");
        let label = "Сбросить";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 4.0);
    }

    /// Плашка подтверждения «Точно сбросить?» с кнопками Да/Нет
    fn draw_reset_confirm(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        // Затемнение фона
        ctx.set_fill_style_str("rgba(0,0,0,0.35)");
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        // Плашка
        let (px, py, pw, ph) = (40.0, 330.0, 340.0, 150.0);
        ctx.begin_path();
        round_rect(&ctx, px, py, pw, ph, 18.0);
        ctx.set_fill_style_str("#ffffff");
        ctx.fill();
        ctx.set_stroke_style_str("#ef9a9a");
        ctx.set_line_width(3.0);
        ctx.stroke();
        ctx.set_fill_style_str("#c62828");
        ctx.set_font("bold 22px Arial");
        let q = "Точно сбросить?";
        let qw = text_width(&ctx, q);
        let _ = ctx.fill_text(q, px + (pw - qw) / 2.0, py + 45.0);
        // Кнопки Да / Нет
        for (i, label) in ["Да", "Нет"].iter().enumerate() {
            let (bx, by, bw, bh) = reset_choice_rect(i);
            ctx.begin_path();
            round_rect(&ctx, bx, by, bw, bh, 12.0);
            ctx.set_fill_style_str(if i == 0 { "#ef9a9a" } else { "#eceff1" });
            ctx.fill();
            ctx.set_stroke_style_str(if i == 0 { "#c62828" } else { "#90a4ae" });
            ctx.set_line_width(2.0);
            ctx.stroke();
            ctx.set_fill_style_str(if i == 0 { "#ffffff" } else { "#37474f" });
            ctx.set_font("bold 18px Arial");
            let tw = text_width(&ctx, label);
            let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 6.0);
        }
    }

    pub fn tick(_shared: &mut SharedRef) {
        // Меню статично (облака и пружина обновляются в App::tick)
    }

    pub fn click(shared: &mut SharedRef, x: f64, y: f64) -> Option<Screen> {
        // Подтверждение сброса: Да / Нет
        if *shared.reset_confirm {
            if point_in(x, y, reset_choice_rect(0)) {
                // Сброс: обнуляем счёт и localStorage
                shared.score.total = 0;
                shared.score.spring.value = 1.35;
                shared.score.spring.velocity = 0.0;
                shared.score.spring.set_target(1.0);
                if let Some(window) = web_sys::window() {
                    if let Ok(Some(storage)) = window.local_storage() {
                        let _ = storage.set_item(SCORE_KEY, "0");
                    }
                }
            }
            *shared.reset_confirm = false;
            return None;
        }
        // Кнопка «Сбросить счёт» — запрашивает подтверждение
        if point_in(x, y, reset_btn()) {
            *shared.reset_confirm = true;
            return None;
        }
        if point_in(x, y, card_clock()) {
            let ctx = shared.ctx.clone();
            let mut rng = Rng((js_sys::Date::now() as u32).max(1));
            match clock::ClockApp::new(ctx, &mut rng) {
                Ok(clock_app) => return Some(Screen::Clock(clock_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, y, card_train()) {
            let ctx = shared.ctx.clone();
            match train::TrainApp::new(ctx, shared.score.total) {
                Ok(train_app) => return Some(Screen::Train(train_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, y, card_colors()) {
            let ctx = shared.ctx.clone();
            match colors::ColorsApp::new(ctx) {
                Ok(colors_app) => return Some(Screen::Colors(colors_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, y, card_organs()) {
            let ctx = shared.ctx.clone();
            match organs::OrgansApp::new(ctx) {
                Ok(organs_app) => return Some(Screen::Organs(organs_app)),
                Err(_) => {}
            }
        }
        None
    }

    fn point_in(x: f64, y: f64, rect: (f64, f64, f64, f64)) -> bool {
        let (rx, ry, rw, rh) = rect;
        x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
    }
}

// ---------- Точка входа для JS ----------
#[wasm_bindgen]
pub struct ClockGame;

/// Отладка: состояние игры для автотестов
#[wasm_bindgen]
pub fn debug_state() -> String {
    let mut out = String::new();
    APP.with(|cell| {
        if let Some(app) = cell.borrow().as_ref() {
            match &app.screen {
                Screen::Menu => out.push_str("screen=Menu"),
                Screen::Clock(c) => {
                    out.push_str("screen=Clock|");
                    out.push_str(&c.debug_info());
                }
                Screen::Train(t) => {
                    out.push_str("screen=Train|");
                    out.push_str(&t.debug_info());
                }
                Screen::Colors(c) => {
                    out.push_str("screen=Colors|");
                    out.push_str(&c.debug_info());
                }
                Screen::Organs(o) => {
                    out.push_str("screen=Organs|");
                    out.push_str(&o.debug_info());
                }
            }
            out.push_str(&format!("|total={}", app.score.total));
            out.push_str(&format!("|ticks={}", app.tick_count));
        }
    });
    out
}

#[wasm_bindgen]
impl ClockGame {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas_id: &str) -> Result<ClockGame, JsValue> {
        utils::set_panic_hook();

        let document = web_sys::window()
            .ok_or_else(|| JsValue::from_str("Нет окна"))?
            .document()
            .ok_or_else(|| JsValue::from_str("Нет документа"))?;

        let canvas = document
            .get_element_by_id(canvas_id)
            .ok_or_else(|| JsValue::from_str(&format!("Канвас не найден: {}", canvas_id)))?
            .dyn_into::<HtmlCanvasElement>()?;

        let app = App::new(canvas.clone())?;
        APP.with(|c| *c.borrow_mut() = Some(app));
        with_app(|app| app.draw());

        setup_mouse_events(&canvas)?;
        start_animation_loop();

        Ok(ClockGame)
    }
}

/// Переключение раздела из JS (верхняя навигация в index.html):
/// 0 = Время (часы), 1 = Счёт (паровозик), 2 = Цвета, 3 = Органы.
/// Возвращает true при успехе.
#[wasm_bindgen]
pub fn goto_section(idx: u32) -> bool {
    let mut ok = false;
    with_app(|app| {
        let ctx = app.ctx.clone();
        let new_screen = match idx {
            0 => clock::ClockApp::new(ctx, &mut Rng((js_sys::Date::now() as u32).max(1)))
                .map(Screen::Clock)
                .ok(),
            1 => train::TrainApp::new(ctx, app.score.total)
                .map(Screen::Train)
                .ok(),
            2 => colors::ColorsApp::new(ctx).map(Screen::Colors).ok(),
            3 => organs::OrgansApp::new(ctx).map(Screen::Organs).ok(),
            _ => None,
        };
        if let Some(s) = new_screen {
            app.screen = s;
            app.draw();
            ok = true;
        }
    });
    ok
}

// ---------- Глобальное приложение ----------
thread_local! {
    static APP: std::cell::RefCell<Option<App>> = std::cell::RefCell::new(None);
}

thread_local! {
    static LOOP_FN: std::cell::RefCell<Option<Closure<dyn Fn()>>> =
        std::cell::RefCell::new(None);
}

fn with_app<F: FnOnce(&mut App)>(f: F) {
    APP.with(|cell| {
        if let Some(app) = cell.borrow_mut().as_mut() {
            f(app);
        }
    });
}

fn canvas_coords(canvas: &HtmlCanvasElement, e: &PointerEvent) -> Option<(f64, f64)> {
    let rect = canvas.get_bounding_client_rect();
    // Учитываем CSS-масштабирование канваса (мобильные/адаптивные экраны):
    // переводим клиентские координаты в логические 420x810
    let scale_x = CANVAS_W / rect.width().max(1.0);
    let scale_y = CANVAS_H / rect.height().max(1.0);
    Some(((e.client_x() as f64 - rect.left()) * scale_x, (e.client_y() as f64 - rect.top()) * scale_y))
}

/// Pointer-события: мышь + тачскрин (планшет) через единый API.
fn setup_mouse_events(canvas: &HtmlCanvasElement) -> Result<(), JsValue> {
    let canvas_for_move = canvas.clone();
    let canvas_for_down = canvas.clone();

    let on_move = Closure::wrap(Box::new(move |e: PointerEvent| {
        if let Some((x, y)) = canvas_coords(&canvas_for_move, &e) {
            with_app(|app| app.on_pointer_move(x, y));
        }
    }) as Box<dyn FnMut(PointerEvent)>);

    let on_up = Closure::wrap(Box::new(move |_e: PointerEvent| {
        with_app(|app| app.on_pointer_up());
    }) as Box<dyn FnMut(PointerEvent)>);

    let on_down = Closure::wrap(Box::new(move |e: PointerEvent| {
        let _ = canvas_for_down.set_pointer_capture(e.pointer_id());
        if let Some((x, y)) = canvas_coords(&canvas_for_down, &e) {
            with_app(|app| app.on_pointer_down(x, y));
        }
    }) as Box<dyn FnMut(PointerEvent)>);

    canvas.add_event_listener_with_callback("pointerdown", on_down.as_ref().unchecked_ref())?;
    canvas.add_event_listener_with_callback("pointermove", on_move.as_ref().unchecked_ref())?;
    canvas.add_event_listener_with_callback("pointerup", on_up.as_ref().unchecked_ref())?;
    let document = web_sys::window()
        .ok_or_else(|| JsValue::from_str("Нет окна"))?
        .document()
        .ok_or_else(|| JsValue::from_str("Нет документа"))?;
    document.add_event_listener_with_callback("pointercancel", on_up.as_ref().unchecked_ref())?;

    on_down.forget();
    on_move.forget();
    on_up.forget();
    Ok(())
}

/// Анимационный цикл на requestAnimationFrame
fn start_animation_loop() {
    let closure: Closure<dyn Fn()> = Closure::wrap(Box::new(move || {
        with_app(|app| app.tick());
        if let Some(window) = web_sys::window() {
            LOOP_FN.with(|cell| {
                if let Some(c) = cell.borrow().as_ref() {
                    let _ = window.request_animation_frame(c.as_ref().unchecked_ref());
                }
            });
        }
    }) as Box<dyn Fn()>);

    LOOP_FN.with(|cell| *cell.borrow_mut() = Some(closure));

    if let Some(window) = web_sys::window() {
        LOOP_FN.with(|cell| {
            if let Some(c) = cell.borrow().as_ref() {
                let _ = window.request_animation_frame(c.as_ref().unchecked_ref());
            }
        });
    }
}
