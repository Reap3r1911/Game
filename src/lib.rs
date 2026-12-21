//! Мои часы и Весёлый паровозик — мини-игра для обучения счёту времени.
//! Структура: common.rs (общее), clock.rs (часы), train.rs (паровозик).

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, PointerEvent};
use crate::common::point_in_rect;

mod utils;
mod common;
mod clock;
mod train;
mod colors;
mod organs;
mod sorting;
mod schedule;
mod wardrobe;
mod emotions;
mod pecs;
mod odd_one_out;
mod concepts;
mod coloring;
mod puzzles;
mod music;

use common::{Assets, Cloud, Rng, Settings, Spring, CANVAS_H, CANVAS_W};

/// Экраны приложения: главное меню и обучающие разделы
pub enum Screen {
    Menu,
    Clock(clock::ClockApp),
    Train(train::TrainApp),
    Colors(colors::ColorsApp),
    Organs(organs::OrgansApp),
    Sorting(sorting::SortingApp),
    Schedule(schedule::ScheduleApp),
    Wardrobe(wardrobe::WardrobeApp),
    Emotions(emotions::EmotionsApp),
    /// «Карточки просьб» — упрощённый PECS-коммуникатор (Блок B ROADMAP)
    Pecs(pecs::PecsApp),
    /// «Что лишнее?» — когнитивный тренажёр (Блок C ROADMAP)
    OddOne(odd_one_out::OddOneOutApp),
    /// «Понятия и сравнение» — базовые понятия и противоположности (Блок C ч.2)
    Concepts(concepts::ConceptsApp),
    /// «Раскраска» — спокойная творческая зона (котята, овечки, динозаврики)
    Coloring(coloring::ColoringApp),
    /// «Пазлы» — спокойный пазл без фрустрации (встроенные картинки + своё фото)
    Puzzles(puzzles::PuzzlesApp),
    /// «Музыка» — радужный металлофон и игра «Повтори мелодию»
    Music(music::MusicApp),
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
    pub settings: &'a mut Settings,
    /// Вертикальная прокрутка списка карточек главного меню (px). Используется
    /// только в menu::draw/menu::click; в играх равна 0.0.
    pub menu_scroll_y: f64,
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
    /// Настройки: тихий режим и озвучка (Блок A ROADMAP)
    pub settings: Settings,
    /// Вертикальная прокрутка списка карточек главного меню (px, 0..max_scroll).
    /// Обновляется перетаскиванием пальцем/мышью 1:1 за пальцем (порог 10px,
    /// hypot(dx, dy) > 10.0) и колёсиком мыши; после отпуска — инерция.
    pub menu_scroll_y: f64,
    /// Состояние жеста прокрутки меню: (нажато, стартовый Y указателя,
    /// scroll на момент нажатия, флаг «был свайп», стартовый X указателя)
    pub menu_drag: Option<(bool, f64, f64, bool, f64)>,
    /// Скорость инерции прокрутки меню после отпуска пальца, px/сек.
    /// Обновляется из pointermove; затухает в App::tick (momentum scroll).
    pub menu_scroll_vel: f64,
    /// Предыдущая позиция Y и время (мс) последнего pointermove меню —
    /// для расчёта скорости инерции без скачков на iOS (ретрейсинг).
    pub menu_last_move_y: f64,
    pub menu_last_move_ms: f64,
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
            settings: Settings::load(),
            menu_scroll_y: 0.0,
            menu_drag: None,
            menu_scroll_vel: 0.0,
            menu_last_move_y: 0.0,
            menu_last_move_ms: 0.0,
            clouds: vec![
                Cloud { x: 90.0, y: 78.0, speed: 4.0, scale: 1.0 },
                Cloud { x: 300.0, y: 118.0, speed: 6.0, scale: 0.75 },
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

        // Инерция прокрутки меню (momentum scroll): только в меню и только
        // когда палец отпущен; скорость затухает экспоненциально, у границ
        // (0 / max_scroll) гасится — как нативный список iOS.
        if matches!(self.screen, Screen::Menu) && self.menu_drag.is_none() && self.menu_scroll_vel.abs() > 25.0 {
            let new_scroll = (self.menu_scroll_y + self.menu_scroll_vel * dt).clamp(0.0, menu::max_scroll());
            if new_scroll == 0.0 || new_scroll == menu::max_scroll() {
                self.menu_scroll_vel = 0.0;
            }
            self.menu_scroll_y = new_scroll;
            self.menu_scroll_vel *= (-3.0 * dt).exp();
        }

        // Синхронизируем снимок настроек для модулей игр (озвучка/тихий режим)
        SETTINGS_SNAPSHOT.with(|c| c.set((self.settings.quiet_mode, self.settings.sound_enabled)));
        // Снимок общего счёта: похвала «серия из 5 шагов» читает его без APP.borrow()
        SCORE_SNAPSHOT.with(|c| c.set(self.score.total));

        // Тихий режим («Сенсорное спокойствие»): облака стоят, погода не
        // меняется — чистый статичный пастельный фон без визуального шума.
        if !self.settings.quiet_mode {
            // Живая погода: плавная смена состояний каждые ~25 секунд
            self.weather.tick(dt);

            // Облака плывут на всех экранах
            for cloud in self.clouds.iter_mut() {
                cloud.x += cloud.speed * dt;
                if cloud.x > CANVAS_W + 50.0 {
                    cloud.x = -50.0;
                }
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
                Screen::Sorting(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Schedule(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Wardrobe(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Emotions(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Pecs(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::OddOne(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Concepts(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Coloring(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Puzzles(app) => {
                    if app.score_bump_requested {
                        app.score_bump_requested = false;
                        self.score.bump();
                    }
                    if app.menu_requested {
                        app.menu_requested = false;
                        go_menu = true;
                    }
                }
                Screen::Music(app) => {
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
            // Останавливаем озвучку при выходе в меню: голос не должен
            // продолжать говорить фразы игры на другом экране (РАС-стандарт)
            crate::common::stop_speech();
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
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Clock(app) => clock_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Train(app) => train_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Colors(app) => colors_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Organs(app) => organs_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Sorting(app) => sorting_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Schedule(app) => schedule_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Wardrobe(app) => wardrobe_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Emotions(app) => emotions_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Pecs(app) => pecs_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::OddOne(app) => odd_one_out_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Concepts(app) => concepts_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Coloring(app) => coloring_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Puzzles(app) => puzzles_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Music(app) => music_tick(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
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
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Clock(app) => clock_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Train(app) => train_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Colors(app) => colors_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Organs(app) => organs_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Sorting(app) => sorting_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Schedule(app) => schedule_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Wardrobe(app) => wardrobe_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Emotions(app) => emotions_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Pecs(app) => pecs_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::OddOne(app) => odd_one_out_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Concepts(app) => concepts_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Coloring(app) => coloring_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Puzzles(app) => puzzles_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
                Screen::Music(app) => music_draw(app, &mut SharedRef {
                    ctx: &mut *ctx_ptr,
                    assets: &mut *assets_ptr,
                    clouds: &mut *clouds_ptr,
                    score: &mut *score_ptr,
                    reset_confirm: &mut self.reset_confirm,
                    weather: &mut self.weather,
                    settings: &mut self.settings,
                    menu_scroll_y: self.menu_scroll_y,
                }),
            }
        }
    }

    /// Клик по меню по экранным координатам (таб/карточки/настройки).
    /// Вызывается ТОЛЬКО из on_pointer_up, когда жест оказался тапом
    /// (свайп <8px не дошёл до pointerdown-клика — иначе любой drag по
    /// карточке открывал игру до порога свайпа, аудит 22.12.2026).
    fn menu_click_at(&mut self, x: f64, y: f64) -> Option<Screen> {
        let ctx_ptr: *mut CanvasRenderingContext2d = &mut self.ctx;
        let assets_ptr: *mut Assets = &mut self.assets;
        let clouds_ptr: *mut Vec<Cloud> = &mut self.clouds;
        let score_ptr: *mut Score = &mut self.score;
        let scroll = self.menu_scroll_y;
        unsafe {
            menu::click(&mut SharedRef {
                ctx: &mut *ctx_ptr,
                assets: &mut *assets_ptr,
                clouds: &mut *clouds_ptr,
                score: &mut *score_ptr,
                reset_confirm: &mut self.reset_confirm,
                weather: &mut self.weather,
                settings: &mut self.settings,
                menu_scroll_y: scroll,
            }, x, y, scroll)
        }
    }

    fn on_pointer_down(&mut self, x: f64, y: f64) {
        // Снимок общего счёта обновляем при каждом нажатии: события внутри
        // игр (озвучка похвалы «серия из 5 шагов») читают его через
        // shared_score_total() — без APP.borrow() (иначе RefCell-панника)
        SCORE_SNAPSHOT.with(|c| c.set(self.score.total));
        // Кнопка мгновенного стопа/переключения звука в App Bar
        // (x=310..354, y=16..60) — ДО передачи клика в текущий экран:
        // тишина наступает мгновенно (stop_speech + stop_sound), затем
        // переключаем sound_enabled. При выключении подтверждение НЕ
        // озвучиваем (иначе ребёнок услышит фразу после «выключения»).
        {
            let (sx, sy, sw, sh) = crate::common::stop_button_rect();
            if point_in_rect(x, y, sx, sy, sw, sh) {
                crate::common::stop_speech();
                crate::common::stop_sound();
                self.settings.sound_enabled = !self.settings.sound_enabled;
                self.settings.save();
                SETTINGS_SNAPSHOT.with(|c| c.set((self.settings.quiet_mode, self.settings.sound_enabled)));
                if self.settings.sound_enabled {
                    crate::common::speak("Звук включён", true);
                }
                self.draw();
                return;
            }
        }
        let mut new_screen = None;
        let mut need_redraw = false;
        {
            let screen_ref = &mut self.screen;
            match screen_ref {
                Screen::Menu => {
                    // Старт жеста прокрутки меню: запоминаем стартовые X/Y и
                    // текущую прокрутку. Клик НЕ выполняем на pointerdown —
                    // ждём pointerup: тап (<10px по hypot) откроет игру, свайп
                    // только прокрутит список (иначе drag по карточке открывал
                    // игру). Инерция сбрасывается — новый жест начинает с нуля.
                    self.menu_drag = Some((true, y, self.menu_scroll_y, false, x));
                    self.menu_scroll_vel = 0.0;
                    self.menu_last_move_y = y;
                    self.menu_last_move_ms = js_sys::Date::now();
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
                Screen::Sorting(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Schedule(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Wardrobe(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Emotions(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Pecs(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::OddOne(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Concepts(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Coloring(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Puzzles(app) => {
                    app.on_mouse_down(x, y);
                    if app.menu_requested {
                        app.menu_requested = false;
                        new_screen = Some(Screen::Menu);
                    } else {
                        self.draw();
                    }
                }
                Screen::Music(app) => {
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
            // Прокрутка меню перетаскиванием: порог 10.0 логических пикселей
            // по hypot(dx, dy) отделяет свайп от тапа. Движение 1:1 за пальцем:
            // scroll += prev_y - current_y (палец вверх dy<0 → список едет вверх,
            // scroll растёт) — без инверсии и без скачков. Обе оси: системный
            // жест «назад» Android — горизонтальный свайп от края экрана.
            Screen::Menu => {
                if let Some((_, start_y, _, was_swipe, start_x)) = self.menu_drag.as_mut() {
                    let dx = x - *start_x;
                    let dy = y - *start_y;
                    if !*was_swipe && (dx * dx + dy * dy).sqrt() > 10.0 {
                        *was_swipe = true;
                    }
                    if *was_swipe {
                        let now_ms = js_sys::Date::now();
                        let step = self.menu_last_move_y - y; // 1:1 за пальцем
                        let dt_s = ((now_ms - self.menu_last_move_ms) / 1000.0).max(0.001);
                        // Скорость инерции: сглаженный замер (не сырой последний
                        // прыжок — на iOS retargeting даёт неравномерные интервалы)
                        let instant_vel = step / dt_s;
                        self.menu_scroll_vel = if self.menu_scroll_vel.abs() > 0.0 {
                            0.65 * self.menu_scroll_vel + 0.35 * instant_vel
                        } else {
                            instant_vel
                        };
                        self.menu_last_move_y = y;
                        self.menu_last_move_ms = now_ms;
                        self.menu_scroll_y = (self.menu_scroll_y + step).clamp(0.0, menu::max_scroll());
                        self.draw();
                    }
                }
            }
            Screen::Clock(app) => app.on_mouse_move(x, y),
            Screen::Train(app) => app.on_mouse_move(x, y),
            Screen::Colors(app) => app.on_mouse_move(x, y),
            Screen::Organs(app) => app.on_mouse_move(x, y),
            Screen::Sorting(app) => app.on_mouse_move(x, y),
            Screen::Schedule(app) => app.on_mouse_move(x, y),
            Screen::Wardrobe(app) => app.on_mouse_move(x, y),
            Screen::Emotions(app) => app.on_mouse_move(x, y),
            Screen::Pecs(app) => app.on_mouse_move(x, y),
            Screen::OddOne(app) => app.on_mouse_move(x, y),
            Screen::Concepts(app) => app.on_mouse_move(x, y),
            Screen::Coloring(app) => app.on_mouse_move(x, y),
            Screen::Puzzles(app) => app.on_mouse_move(x, y),
            Screen::Music(app) => app.on_mouse_move(x, y),
        }
    }

    fn on_pointer_up(&mut self) {
        match &mut self.screen {
            // Завершение жеста прокрутки меню: тап — выполнить клик
            // (pointerdown только стартовал жест), свайп — не открывать игру
            Screen::Menu => {
                if let Some((_, start_y, _, was_swipe, start_x)) = self.menu_drag.take() {
                    if was_swipe {
                        // Скорость оставляем — App::tick докрутит список инерцией
                        self.draw();
                    } else {
                        self.menu_scroll_vel = 0.0;
                        if let Some(s) = self.menu_click_at(start_x, start_y) {
                            self.goto(s);
                        } else {
                            self.draw();
                        }
                    }
                }
            }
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
            Screen::Sorting(app) => app.on_mouse_up(),
            Screen::Schedule(app) => app.on_mouse_up(),
            Screen::Wardrobe(app) => app.on_mouse_up(),
            Screen::Emotions(app) => app.on_mouse_up(),
            Screen::Pecs(app) => app.on_mouse_up(),
            Screen::OddOne(app) => app.on_mouse_up(),
            Screen::Concepts(app) => app.on_mouse_up(),
            Screen::Coloring(app) => app.on_mouse_up(),
            Screen::Puzzles(app) => app.on_mouse_up(),
            Screen::Music(app) => app.on_mouse_up(),
        }
    }

    /// pointercancel: система прервала жест (например, свайп «назад» Android
    /// от края экрана или подтягивание системной панели). В меню — отменяем
    /// прокрутку БЕЗ открытия карточки (клик не должен срабатывать на
    /// отменённом жесте); в играх — завершаем перетаскивание как при
    /// pointerup (все сценарии отпуска безопасны: стрелка доводится пружиной
    /// до сетки, орган/предмет просто снимаются с удержания).
    fn on_pointer_cancel(&mut self) {
        if matches!(self.screen, Screen::Menu) {
            if self.menu_drag.take().is_some() {
                self.menu_scroll_vel = 0.0;
                self.draw();
            }
        } else {
            self.on_pointer_up();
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

fn sorting_draw(sorting_app: &mut sorting::SortingApp, shared: &mut SharedRef) {
    sorting_app.draw_with(shared);
}

fn sorting_tick(sorting_app: &mut sorting::SortingApp, shared: &mut SharedRef) {
    sorting_app.tick_with(shared);
}

fn schedule_draw(schedule_app: &mut schedule::ScheduleApp, shared: &mut SharedRef) {
    schedule_app.draw_with(shared);
}

fn schedule_tick(schedule_app: &mut schedule::ScheduleApp, shared: &mut SharedRef) {
    schedule_app.tick_with(shared);
}

fn wardrobe_draw(wardrobe_app: &mut wardrobe::WardrobeApp, shared: &mut SharedRef) {
    wardrobe_app.draw_with(shared);
}

fn wardrobe_tick(wardrobe_app: &mut wardrobe::WardrobeApp, shared: &mut SharedRef) {
    wardrobe_app.tick_with(shared);
}

fn emotions_draw(emotions_app: &mut emotions::EmotionsApp, shared: &mut SharedRef) {
    emotions_app.draw_with(shared);
}

fn emotions_tick(emotions_app: &mut emotions::EmotionsApp, shared: &mut SharedRef) {
    emotions_app.tick_with(shared);
}

fn pecs_draw(pecs_app: &mut pecs::PecsApp, shared: &mut SharedRef) {
    pecs_app.draw_with(shared);
}

fn pecs_tick(pecs_app: &mut pecs::PecsApp, shared: &mut SharedRef) {
    pecs_app.tick_with(shared);
}

fn odd_one_out_draw(app: &mut odd_one_out::OddOneOutApp, shared: &mut SharedRef) {
    app.draw_with(shared);
}

fn odd_one_out_tick(app: &mut odd_one_out::OddOneOutApp, shared: &mut SharedRef) {
    app.tick_with(shared);
}

fn concepts_draw(app: &mut concepts::ConceptsApp, shared: &mut SharedRef) {
    app.draw_with(shared);
}

fn concepts_tick(app: &mut concepts::ConceptsApp, shared: &mut SharedRef) {
    app.tick_with(shared);
}

fn coloring_draw(app: &mut coloring::ColoringApp, shared: &mut SharedRef) {
    app.draw_with(shared);
}

fn coloring_tick(app: &mut coloring::ColoringApp, shared: &mut SharedRef) {
    app.tick_with(shared);
}

fn puzzles_draw(app: &mut puzzles::PuzzlesApp, shared: &mut SharedRef) {
    app.draw_with(shared);
}

fn puzzles_tick(app: &mut puzzles::PuzzlesApp, shared: &mut SharedRef) {
    app.tick_with(shared);
}

fn music_draw(app: &mut music::MusicApp, shared: &mut SharedRef) {
    app.draw_with(shared);
}

fn music_tick(app: &mut music::MusicApp, shared: &mut SharedRef) {
    app.tick_with(shared);
}

// ---------- Модуль меню ----------
mod menu {
    use super::*;
    use crate::common::{round_rect, text_width, draw_star, draw_tactile_card, score_badge_rect, draw_wrapped_text};

    /// Вид векторной иконки карточки игры в меню
    #[derive(Clone, Copy)]
    enum CardIcon {
        Clock,
        Train,
        Palette,
        Heart,
        Sorting,
        Schedule,
        Weather,
        Emotion,
        /// «Карточки просьб» — речеваяbubble с точками (PECS)
        Speech,
        /// «Что лишнее?» — лупа над знаком вопроса (поиск лишнего предмета)
        OddOne,
        /// «Понятия» — два контрастных круга со стрелками (сравнение)
        Concepts,
        /// «Раскраска» — кисточка с каплей краски (творческая зона)
        Coloring,
        /// «Пазлы» — пазл из четырёх кусочков (собери картинку)
        Puzzles,
        /// «Музыка» — радужный металлофон (ноты До..До²)
        Music,
    }

    /// Прямоугольники карточек-игр в меню: широкие карточки в 2 колонки
    /// (14 разделов, ровно по 7/7 в колонке). x=16/216, w=188, h=98,
    /// шаг Y=108, старт y=114. Колонка/ряд: col*7+row. Список прокручивается
    /// вертикально (menu_scroll_y), координаты хитбоксов учитывают прокрутку.
    fn card_rect(idx: usize) -> (f64, f64, f64, f64) {
        let col = idx / 7;
        let row = idx % 7;
        let x = 16.0 + col as f64 * 200.0;
        (x, 114.0 + row as f64 * 108.0, 188.0, 98.0)
    }

    /// Максимальная прокрутка списка карточек: нижний ряд (конец y=866 в
    /// непрокрученном состоянии) поднимается выше холмов травы (~y=640).
    pub fn max_scroll() -> f64 {
        238.0
    }

    /// Кнопки-переключатели настроек в главном меню — строка под App Bar
    /// (y=68..102). Слева «Тихий фон», справа «Озвучка».
    pub fn quiet_toggle_rect() -> (f64, f64, f64, f64) {
        (16.0, 68.0, 188.0, 34.0)
    }

    pub fn sound_toggle_rect() -> (f64, f64, f64, f64) {
        (216.0, 68.0, 188.0, 34.0)
    }

    /// Кнопка «Сбросить счёт» в единой верхней панели App Bar (слева от бейджа ⭐,
    /// требует подтверждения)
    pub fn reset_btn() -> (f64, f64, f64, f64) {
        (216.0, 16.0, 90.0, 44.0)
    }

    /// Кнопки подтверждения сброса: Да (0) / Нет (1)
    pub fn reset_choice_rect(i: usize) -> (f64, f64, f64, f64) {
        match i {
            0 => (70.0, 400.0, 130.0, 52.0),
            _ => (220.0, 400.0, 130.0, 52.0),
        }
    }

    pub fn draw(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        // Небо — динамический цвет по текущей погоде (мягкие пастельные тона)
        ctx.set_fill_style_str(crate::common::sky_color(shared.weather.current));
        ctx.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
        // Мягкий двухслойный холм травы внизу
        crate::common::draw_grass_hills(&ctx);

        // Живая погода + облака (в меню — только 2 разноразмерных полупрозрачных
        // облака на разной высоте, медленно плывут; без визуального шума)
        draw_clouds(shared);

        // Заголовок в единой верхней панели App Bar (y=16..60), выровнен
        // по левому краю сетки — не наезжает на кнопку «Сбросить» (x=216)
        ctx.set_fill_style_str("#263238");
        ctx.set_font("bold 21px Arial");
        let _ = ctx.fill_text("Учимся играя", 16.0, 44.0);

        // Бейдж общего счёта звёзд (справа вверху, как в играх)
        draw_score_badge(shared);

        // Кнопка мгновенного стопа/переключения звука (x=310..354, y=16..60)
        crate::common::draw_stop_button(&ctx, shared.settings.sound_enabled);

        // Кнопка сброса счёта (плашка подтверждения рисуется поверх карточек в конце)
        draw_reset_button(shared);

        // Строка настроек под App Bar: тактильные кнопки-переключатели
        // «Тихий фон» и «Озвучка» (Блок A ROADMAP — сенсорный комфорт).
        // Закреплены сверху поверх прокручиваемого списка карточек.
        draw_settings_toggles(shared);

        // Список карточек: клипируется областью y=108..810 и смещается
        // вертикальной прокруткой (menu_scroll_y). Шапка App Bar и строка
        // настроек остаются закреплёнными сверху.
        ctx.save();
        let _ = ctx.begin_path();
        ctx.rect(0.0, 108.0, CANVAS_W, CANVAS_H - 108.0);
        ctx.clip();
        let scroll = shared.menu_scroll_y;
        let _ = ctx.translate(0.0, -scroll);

        // Сетка 2 колонки × 5 рядов: широкие карточки 188×98 с горизонтальной
        // компоновкой (иконка слева, текст справа)
        draw_card(ctx.clone(), card_rect(0), "#e8f5e9", "#2e7d32", CardIcon::Clock, "Мои часы", "Учим время");
        draw_card(ctx.clone(), card_rect(1), "#fff3e0", "#e65100", CardIcon::Train, "Паровозик", "Плюс и минус");
        draw_card(ctx.clone(), card_rect(2), "#fce4ec", "#c2185b", CardIcon::Palette, "Цвета", "Оттенки и смеси");
        draw_card(ctx.clone(), card_rect(3), "#e3f2fd", "#1565c0", CardIcon::Heart, "Органы тела", "Как мы устроены");
        draw_card(ctx.clone(), card_rect(4), "#ede7f6", "#5e35b1", CardIcon::Sorting, "Сортировка", "По корзинам");
        draw_card(ctx.clone(), card_rect(5), "#e0f7fa", "#00838f", CardIcon::Schedule, "Расписание", "Сначала и потом");
        draw_card(ctx.clone(), card_rect(6), "#fffde7", "#f9a825", CardIcon::Weather, "Погода и вещи", "Одежда и рюкзак");
        draw_card(ctx.clone(), card_rect(7), "#f3e5f5", "#7b1fa2", CardIcon::Emotion, "Эмоции", "Чувства и помощь");
        draw_card(ctx.clone(), card_rect(8), "#e8f5e9", "#00695c", CardIcon::Speech, "Карточки просьб", "Сказать что нужно");
        draw_card(ctx.clone(), card_rect(9), "#fff8e1", "#ef6c00", CardIcon::OddOne, "Что лишнее?", "Найди лишний предмет");
        draw_card(ctx.clone(), card_rect(10), "#e8eaf6", "#303f9f", CardIcon::Concepts, "Понятия", "Большой и маленький");
        draw_card(ctx.clone(), card_rect(11), "#fce4ec", "#ad1457", CardIcon::Coloring, "Раскраска", "Котята и динозавры");
        draw_card(ctx.clone(), card_rect(12), "#e0f2f1", "#00695c", CardIcon::Puzzles, "Пазлы", "Собери картинку");
        draw_card(ctx.clone(), card_rect(13), "#fff3e0", "#ef6c00", CardIcon::Music, "Музыка", "Металлофон и ноты");

        ctx.restore();

        // Диагностика синтеза речи выводится ТОЛЬКО DOM-оверлеем #tts-status
        // в docs/index.html (иначе строка дублируется: и в canvas, и в DOM)

        // Плашка «Точно сбросить?» — поверх карточек, чтобы их не перекрывала
        if *shared.reset_confirm {
            draw_reset_confirm(shared);
        }
    }

    /// Вид векторной иконки карточки (canvas-рисование, без эмодзи —
    /// одинаково на iPhone, Android и ПК). Горизонтальная компоновка:
    /// круг r=20 слева, заголовок и подзаголовок справа от иконки.
    fn draw_card(ctx: CanvasRenderingContext2d, rect: (f64, f64, f64, f64), bg: &str, accent: &str, icon: CardIcon, title: &str, subtitle: &str) {
        let (x, y, w, h) = rect;
        // Тактильная карточка без серой рамки: мягкий нижний бортик-тень
        draw_tactile_card(&ctx, x, y, w, h, 16.0, bg, "#b0bec5");

        // Векторная иконка в круглой плашке слева по вертикали карточки
        let icon_cx = x + 34.0;
        let icon_cy = y + h / 2.0;
        ctx.begin_path();
        let _ = ctx.arc(icon_cx, icon_cy, 20.0, 0.0, std::f64::consts::PI * 2.0);
        ctx.set_fill_style_str("#ffffff");
        ctx.fill();
        ctx.set_stroke_style_str(accent);
        ctx.set_line_width(2.0);
        ctx.stroke();
        match icon {
            CardIcon::Clock => {
                // Часы: циферблат со стрелками
                ctx.set_stroke_style_str("#2e7d32");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                let _ = ctx.arc(icon_cx, icon_cy, 12.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(icon_cx, icon_cy);
                ctx.line_to(icon_cx, icon_cy - 8.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(icon_cx, icon_cy);
                ctx.line_to(icon_cx + 6.0, icon_cy + 3.0);
                ctx.stroke();
            }
            CardIcon::Train => {
                // Паровозик: корпус, кабина, колёса, дым
                ctx.set_fill_style_str("#e65100");
                ctx.begin_path();
                round_rect(&ctx, icon_cx - 13.0, icon_cy - 2.0, 20.0, 9.0, 2.0);
                ctx.fill();
                ctx.begin_path();
                round_rect(&ctx, icon_cx + 3.0, icon_cy - 8.0, 9.0, 15.0, 2.0);
                ctx.fill();
                ctx.set_fill_style_str("#4e342e");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 8.0, icon_cy + 8.0, 3.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(icon_cx + 5.0, icon_cy + 8.0, 3.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Дым
                ctx.set_fill_style_str("#90a4ae");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 9.0, icon_cy - 8.0, 3.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 5.0, icon_cy - 11.0, 2.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
            CardIcon::Palette => {
                // Палитра: круг с цветными точками
                ctx.set_stroke_style_str("#c2185b");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                let _ = ctx.arc(icon_cx, icon_cy, 12.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                let dots: [(&str, f64, f64); 4] = [
                    ("#e53935", -5.0, -4.0),
                    ("#1e88e5", 5.0, -4.0),
                    ("#fdd835", -5.0, 5.0),
                    ("#43a047", 5.0, 5.0),
                ];
                for (color, dx, dy) in dots.iter() {
                    ctx.set_fill_style_str(color);
                    ctx.begin_path();
                    let _ = ctx.arc(icon_cx + *dx, icon_cy + *dy, 3.5, 0.0, std::f64::consts::PI * 2.0);
                    ctx.fill();
                }
            }
            CardIcon::Heart => {
                // Красное сердце (векторное, без эмодзи 🫀)
                ctx.set_fill_style_str("#c62828");
                let hx = icon_cx;
                let hy = icon_cy - 1.0;
                ctx.begin_path();
                let _ = ctx.arc(hx - 4.0, hy - 2.0, 5.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(hx + 4.0, hy - 2.0, 5.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                ctx.move_to(hx - 8.5, hy - 0.5);
                ctx.line_to(hx, hy + 9.0);
                ctx.line_to(hx + 8.5, hy - 0.5);
                ctx.close_path();
                ctx.fill();
            }
            CardIcon::Sorting => {
                // Две корзины: предмет перекладывается из левой в правую
                ctx.set_stroke_style_str("#5e35b1");
                ctx.set_line_width(2.0);
                // Левая (исходная) корзина — контур
                ctx.begin_path();
                round_rect(&ctx, icon_cx - 13.0, icon_cy - 2.0, 11.0, 11.0, 2.0);
                ctx.stroke();
                // Правая (целевая) корзина — залитая
                ctx.set_fill_style_str("#5e35b1");
                ctx.begin_path();
                round_rect(&ctx, icon_cx + 2.0, icon_cy - 2.0, 11.0, 11.0, 2.0);
                ctx.fill();
                // Предмет-шарик над левой корзиной
                ctx.set_fill_style_str("#ffb300");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 7.5, icon_cy - 8.0, 3.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
            CardIcon::Schedule => {
                // Расписание: календарь с галочкой
                ctx.set_stroke_style_str("#00838f");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                round_rect(&ctx, icon_cx - 11.0, icon_cy - 9.0, 22.0, 19.0, 3.0);
                ctx.stroke();
                // Линия-заголовок календаря
                ctx.begin_path();
                ctx.move_to(icon_cx - 11.0, icon_cy - 3.0);
                ctx.line_to(icon_cx + 11.0, icon_cy - 3.0);
                ctx.stroke();
                // Галочка внутри
                ctx.set_stroke_style_str("#43a047");
                ctx.set_line_width(2.5);
                ctx.begin_path();
                ctx.move_to(icon_cx - 5.0, icon_cy + 3.0);
                ctx.line_to(icon_cx - 1.0, icon_cy + 7.0);
                ctx.line_to(icon_cx + 6.0, icon_cy - 1.0);
                ctx.stroke();
            }
            CardIcon::Weather => {
                // Погода и вещи: солнце + облако
                ctx.set_fill_style_str("#fdd835");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 4.0, icon_cy - 5.0, 6.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Лучики
                ctx.set_stroke_style_str("#fdd835");
                ctx.set_line_width(1.5);
                for i in 0..8 {
                    let a = i as f64 * std::f64::consts::PI / 4.0;
                    ctx.begin_path();
                    ctx.move_to(icon_cx - 4.0 + a.cos() * 7.5, icon_cy - 5.0 + a.sin() * 7.5);
                    ctx.line_to(icon_cx - 4.0 + a.cos() * 10.0, icon_cy - 5.0 + a.sin() * 10.0);
                    ctx.stroke();
                }
                // Облако снизу
                ctx.set_fill_style_str("#90caf9");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx + 2.0, icon_cy + 5.0, 6.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(icon_cx + 8.0, icon_cy + 6.0, 4.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
            CardIcon::Emotion => {
                // Эмоция: улыбающееся лицо (векторное)
                ctx.set_fill_style_str("#ffb300");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx, icon_cy, 12.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Глазки
                ctx.set_fill_style_str("#5d4037");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 4.5, icon_cy - 3.0, 1.8, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                ctx.begin_path();
                let _ = ctx.arc(icon_cx + 4.5, icon_cy - 3.0, 1.8, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Улыбка
                ctx.set_stroke_style_str("#5d4037");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                let _ = ctx.arc(icon_cx, icon_cy + 1.0, 6.0, 0.3, std::f64::consts::PI - 0.3);
                ctx.stroke();
            }
            CardIcon::Speech => {
                // Карточки просьб: речевой пузырь с тремя точками (векторный)
                ctx.set_fill_style_str("#00695c");
                ctx.begin_path();
                round_rect(&ctx, icon_cx - 12.0, icon_cy - 10.0, 24.0, 16.0, 5.0);
                ctx.fill();
                // Хвостик пузыря
                ctx.begin_path();
                ctx.move_to(icon_cx - 4.0, icon_cy + 6.0);
                ctx.line_to(icon_cx - 8.0, icon_cy + 12.0);
                ctx.line_to(icon_cx + 1.0, icon_cy + 6.0);
                ctx.close_path();
                ctx.fill();
                // Три точки внутри
                ctx.set_fill_style_str("#ffffff");
                for dx in [-6.0f64, 0.0, 6.0] {
                    ctx.begin_path();
                    let _ = ctx.arc(icon_cx + dx, icon_cy - 2.0, 1.8, 0.0, std::f64::consts::PI * 2.0);
                    ctx.fill();
                }
            }
            CardIcon::OddOne => {
                // «Что лишнее?»: лупа над знаком вопроса (векторная)
                ctx.set_stroke_style_str("#ef6c00");
                ctx.set_line_width(2.5);
                // Линза
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 3.0, icon_cy - 3.0, 9.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.stroke();
                // Ручка лупы
                ctx.begin_path();
                ctx.move_to(icon_cx + 3.5, icon_cy + 3.5);
                ctx.line_to(icon_cx + 10.0, icon_cy + 10.0);
                ctx.stroke();
                // Знак вопроса внутри линзы
                ctx.set_font("bold 12px Arial");
                let qw = text_width(&ctx, "?");
                let _ = ctx.fill_text("?", icon_cx - 3.0 - qw / 2.0, icon_cy + 1.5);
            }
            CardIcon::Concepts => {
                // «Понятия»: два контрастных круга (большой и маленький)
                // со стрелками сравнения между ними (векторная)
                ctx.set_fill_style_str("#303f9f");
                // Большой круг слева
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 7.0, icon_cy, 8.0, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Маленький круг справа
                ctx.begin_path();
                let _ = ctx.arc(icon_cx + 8.0, icon_cy + 3.0, 4.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Стрелки сравнения между кругами (↔)
                ctx.set_stroke_style_str("#7986cb");
                ctx.set_line_width(1.8);
                ctx.begin_path();
                ctx.move_to(icon_cx - 2.0, icon_cy - 8.0);
                ctx.line_to(icon_cx + 4.0, icon_cy - 8.0);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(icon_cx + 4.0, icon_cy - 8.0);
                ctx.line_to(icon_cx + 1.5, icon_cy - 10.5);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(icon_cx + 4.0, icon_cy - 8.0);
                ctx.line_to(icon_cx + 1.5, icon_cy - 5.5);
                ctx.stroke();
            }
            CardIcon::Coloring => {
                // «Раскраска»: кисточка с каплей краски (векторная)
                ctx.set_stroke_style_str("#ad1457");
                ctx.set_line_width(2.5);
                // Ручка кисточки (диагональ)
                ctx.begin_path();
                ctx.move_to(icon_cx - 9.0, icon_cy + 9.0);
                ctx.line_to(icon_cx + 3.0, icon_cy - 3.0);
                ctx.stroke();
                // Ворс кисточки (треугольник на конце)
                ctx.set_fill_style_str("#ad1457");
                ctx.begin_path();
                ctx.move_to(icon_cx + 3.0, icon_cy - 3.0);
                ctx.line_to(icon_cx + 10.0, icon_cy - 6.0);
                ctx.line_to(icon_cx + 6.0, icon_cy + 1.0);
                ctx.close_path();
                ctx.fill();
                // Капля краски (кружок рядом)
                ctx.begin_path();
                let _ = ctx.arc(icon_cx - 6.0, icon_cy - 6.0, 3.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
            CardIcon::Puzzles => {
                // «Пазлы»: квадрат пазла с вырезом-пазом (векторная)
                ctx.set_fill_style_str("#00695c");
                ctx.begin_path();
                round_rect(&ctx, icon_cx - 11.0, icon_cy - 11.0, 22.0, 22.0, 3.0);
                ctx.fill();
                // Вырез-паз сверху (полукруг)
                ctx.set_fill_style_str("#ffffff");
                ctx.begin_path();
                let _ = ctx.arc(icon_cx, icon_cy - 11.0, 4.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // Вырез-паз справа (полукруг)
                ctx.begin_path();
                let _ = ctx.arc(icon_cx + 11.0, icon_cy + 2.0, 4.5, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
            CardIcon::Music => {
                // «Музыка»: скрипичный ключ упрощённо — нота с флажком (векторная)
                ctx.set_fill_style_str("#ef6c00");
                // головка ноты (oval под наклоном)
                ctx.begin_path();
                let _ = ctx.ellipse(icon_cx - 4.0, icon_cy + 6.0, 5.5, 4.0, -0.4, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                // ножка ноты
                ctx.set_stroke_style_str("#ef6c00");
                ctx.set_line_width(2.2);
                ctx.begin_path();
                ctx.move_to(icon_cx + 1.0, icon_cy + 5.0);
                ctx.line_to(icon_cx + 1.0, icon_cy - 9.0);
                ctx.stroke();
                // флажок ноты
                ctx.begin_path();
                ctx.move_to(icon_cx + 1.0, icon_cy - 9.0);
                ctx.quadratic_curve_to(icon_cx + 7.0, icon_cy - 6.0, icon_cx + 5.0, icon_cy - 1.0);
                ctx.stroke();
            }
        }

        // Заголовок и подзаголовок: справа от иконки (горизонтальная
        // компоновка широкой карточки 188×98); длинные слова переносятся
        // на две строки (умный перенос)
        let text_x = x + 66.0;
        let text_w = w - 78.0;
        ctx.set_fill_style_str(accent);
        ctx.set_font("bold 14px Arial");
        draw_wrapped_text(&ctx, title, text_x + text_w / 2.0, y + h / 2.0 - 10.0, text_w, 15.0);
        ctx.set_font("11px Arial");
        ctx.set_fill_style_str("#546e7a");
        draw_wrapped_text(&ctx, subtitle, text_x + text_w / 2.0, y + h / 2.0 + 16.0, text_w, 13.0);
    }

    /// Живая погода (общая): солнце/облака/дождик/снег с плавной сменой состояний.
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
                // Тихий дождик: редкие тонкие диагональные штрихи падают на траву
                ctx.save();
                ctx.set_global_alpha(0.25 * t);
                ctx.set_stroke_style_str("rgba(100, 149, 237, 0.25)");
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
            crate::common::Weather::Snowy => {
                // Нежный снег: редкие мягко падающие снежинки (полупрозрачные круги)
                ctx.save();
                ctx.set_global_alpha(0.75 * t);
                ctx.set_fill_style_str("rgba(255, 255, 255, 0.75)");
                for i in 0..16 {
                    let seed_x = 24.0 + (i as f64 * 53.0) % 372.0;
                    let phase = (now * 0.35 + i as f64 * 0.41) % 1.0;
                    let flake_y = 110.0 + phase * 500.0;
                    // Лёгкое покачивание в стороны — очень плавно
                    let sway = (now * 0.8 + i as f64) % std::f64::consts::PI;
                    let flake_x = seed_x + sway.sin() * 6.0;
                    let r = 2.5 + (i as f64 * 7.0) % 3.0;
                    ctx.begin_path();
                    let _ = ctx.arc(flake_x, flake_y, r, 0.0, std::f64::consts::PI * 2.0);
                    ctx.fill();
                }
                ctx.restore();
            }
        }
    }

    /// Облака (общие): рисуются на всех экранах вместе с живой погодой.
    /// В меню — только 2 разноразмерных мягких полупрозрачных облака
    /// (rgba(255,255,255,0.55)) на разной высоте, медленно плывут.
    /// В тихом режиме («Сенсорное спокойствие») дождь, снег и вращение
    /// лучей солнца отключаются — остаётся чистый спокойный пастельный фон.
    pub fn draw_clouds(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        // Живая погода (солнце/дождик/снег) рисуется под облаками
        if !shared.settings.quiet_mode {
            draw_weather(shared);
        }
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
                "rgba(255,255,255,0.55)"
            };
            ctx.set_fill_style_str(fill);
            for (dx, dy, r) in circles.iter() {
                ctx.begin_path();
                let _ = ctx.arc(cloud.x + dx, cloud.y + dy, *r, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
        }
    }

    /// Бейдж «⭐ N» с пружинной анимацией — общий для всех экранов.
    /// Единая верхняя панель (App Bar): тактильная капсула справа на линии y=16..60.
    pub fn draw_score_badge(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        let (bx, by, bw, bh) = score_badge_rect();
        let scale = shared.score.spring.value.clamp(0.8, 1.6);
        let cx = bx + bw / 2.0;
        let cy = by + bh / 2.0;
        ctx.save();
        let _ = ctx.translate(cx, cy);
        let _ = ctx.scale(scale, scale);
        // Тактильная капсула без серой рамки: тёплый бортик-тень снизу
        draw_tactile_card(&ctx, -bw / 2.0, -bh / 2.0, bw, bh, 14.0, "#fff8e1", "#f9a825");
        let num = format!("{}", shared.score.total);
        // Узкая капсула (w=42): шрифт/звезда уменьшаются при 3+ цифрах,
        // чтобы «⭐ 999» не вылезало за край экрана
        let (font_px, star_r, gap) = if num.len() <= 2 { (20.0, 8.0, 6.0) } else { (16.0, 7.0, 4.0) };
        ctx.set_font(&format!("bold {}px Arial", font_px));
        let nw = text_width(&ctx, &num);
        let total_w = star_r * 2.0 + gap + nw;
        let start_x = -total_w / 2.0;
        draw_star(&ctx, start_x + star_r, 0.0, star_r);
        ctx.set_fill_style_str("#e65100");
        let _ = ctx.fill_text(&num, start_x + star_r * 2.0 + gap, 7.0);
        ctx.restore();
    }

    /// Кнопка «Сбросить счёт» в единой верхней панели App Bar (тактильная,
    /// без серой рамки: тёплый бортик-тень снизу)
    fn draw_reset_button(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        let (bx, by, bw, bh) = reset_btn();
        draw_tactile_card(&ctx, bx, by, bw, bh, 14.0, "#ffebee", "#ef9a9a");
        ctx.set_fill_style_str("#c62828");
        ctx.set_font("bold 13px Arial");
        let label = "Сбросить";
        let tw = text_width(&ctx, label);
        let _ = ctx.fill_text(label, bx + (bw - tw) / 2.0, by + bh / 2.0 + 5.0);
    }

    /// Строка настроек под App Bar: две тактильные кнопки-переключателя.
    /// Слева — «Тихий фон» (спокойный режим без анимаций), справа —
    /// «Озвучка» (Web Speech API, ru-RU). При включении озвучки
    /// произносится подтверждение «Озвучка включена».
    fn draw_settings_toggles(shared: &mut SharedRef) {
        let ctx = shared.ctx.clone();
        // Слева: Тихий фон / Анимации
        let (qx, qy, qw, qh) = quiet_toggle_rect();
        let quiet_label = if shared.settings.quiet_mode { "🌿 Тихий фон: Вкл" } else { "☁️ Анимации: Вкл" };
        draw_tactile_card(&ctx, qx, qy, qw, qh, 12.0, "#e8f5e9", "#a5d6a7");
        ctx.set_fill_style_str("#2e7d32");
        ctx.set_font("bold 14px Arial");
        let tw = text_width(&ctx, quiet_label);
        let _ = ctx.fill_text(quiet_label, qx + (qw - tw) / 2.0, qy + qh / 2.0 + 5.0);
        // Справа: Озвучка
        let (sx, sy, sw, sh) = sound_toggle_rect();
        let sound_label = if shared.settings.sound_enabled { "🔊 Озвучка: Вкл" } else { "🔇 Озвучка: Выкл" };
        draw_tactile_card(&ctx, sx, sy, sw, sh, 12.0, "#e3f2fd", "#90caf9");
        ctx.set_fill_style_str("#1565c0");
        ctx.set_font("bold 14px Arial");
        let tw = text_width(&ctx, sound_label);
        let _ = ctx.fill_text(sound_label, sx + (sw - tw) / 2.0, sy + sh / 2.0 + 5.0);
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

    pub fn click(shared: &mut SharedRef, x: f64, y: f64, scroll: f64) -> Option<Screen> {
        // Закреплённые элементы (App Bar, настройки, плашка сброса) тестируются
        // по экранным координатам; карточки списка — в координатах контента
        // (экранная Y + прокрутка).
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
        // Переключатель «Тихий фон» (спокойный режим) — сохраняет настройку
        if point_in(x, y, quiet_toggle_rect()) {
            shared.settings.quiet_mode = !shared.settings.quiet_mode;
            shared.settings.save();
            return None;
        }
        // Переключатель «Озвучка» — сохраняет настройку; при включении
        // произносит подтверждение через Web Speech API (ru-RU)
        if point_in(x, y, sound_toggle_rect()) {
            shared.settings.sound_enabled = !shared.settings.sound_enabled;
            shared.settings.save();
            if shared.settings.sound_enabled {
                crate::common::speak("Озвучка включена", true);
            }
            return None;
        }
        // Хитбоксы карточек в координатах контента: экранная Y + прокрутка
        let cy = y + scroll;
        if point_in(x, cy, card_rect(0)) {
            let ctx = shared.ctx.clone();
            let mut rng = Rng((js_sys::Date::now() as u32).max(1));
            match clock::ClockApp::new(ctx, &mut rng) {
                Ok(clock_app) => return Some(Screen::Clock(clock_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, cy, card_rect(1)) {
            let ctx = shared.ctx.clone();
            match train::TrainApp::new(ctx, shared.score.total) {
                Ok(train_app) => return Some(Screen::Train(train_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, cy, card_rect(2)) {
            let ctx = shared.ctx.clone();
            match colors::ColorsApp::new(ctx) {
                Ok(colors_app) => return Some(Screen::Colors(colors_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, cy, card_rect(3)) {
            let ctx = shared.ctx.clone();
            match organs::OrgansApp::new(ctx) {
                Ok(organs_app) => return Some(Screen::Organs(organs_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, cy, card_rect(4)) {
            let ctx = shared.ctx.clone();
            match sorting::SortingApp::new(ctx) {
                Ok(sorting_app) => return Some(Screen::Sorting(sorting_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, cy, card_rect(5)) {
            let ctx = shared.ctx.clone();
            match schedule::ScheduleApp::new(ctx) {
                Ok(schedule_app) => return Some(Screen::Schedule(schedule_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, cy, card_rect(6)) {
            let ctx = shared.ctx.clone();
            match wardrobe::WardrobeApp::new(ctx) {
                Ok(wardrobe_app) => return Some(Screen::Wardrobe(wardrobe_app)),
                Err(_) => {}
            }
            return None;
        }
        if point_in(x, cy, card_rect(7)) {
            let ctx = shared.ctx.clone();
            match emotions::EmotionsApp::new(ctx) {
                Ok(emotions_app) => return Some(Screen::Emotions(emotions_app)),
                Err(_) => {}
            }
        }
        if point_in(x, cy, card_rect(8)) {
            let ctx = shared.ctx.clone();
            match pecs::PecsApp::new(ctx) {
                Ok(pecs_app) => return Some(Screen::Pecs(pecs_app)),
                Err(_) => {}
            }
        }
        if point_in(x, cy, card_rect(9)) {
            let ctx = shared.ctx.clone();
            match odd_one_out::OddOneOutApp::new(ctx) {
                Ok(app) => return Some(Screen::OddOne(app)),
                Err(_) => {}
            }
        }
        if point_in(x, cy, card_rect(10)) {
            let ctx = shared.ctx.clone();
            match concepts::ConceptsApp::new(ctx) {
                Ok(app) => return Some(Screen::Concepts(app)),
                Err(_) => {}
            }
        }
        if point_in(x, cy, card_rect(11)) {
            let ctx = shared.ctx.clone();
            match coloring::ColoringApp::new(ctx) {
                Ok(app) => return Some(Screen::Coloring(app)),
                Err(_) => {}
            }
        }
        if point_in(x, cy, card_rect(12)) {
            let ctx = shared.ctx.clone();
            match puzzles::PuzzlesApp::new(ctx) {
                Ok(app) => return Some(Screen::Puzzles(app)),
                Err(_) => {}
            }
        }
        if point_in(x, cy, card_rect(13)) {
            let ctx = shared.ctx.clone();
            match music::MusicApp::new(ctx) {
                Ok(app) => return Some(Screen::Music(app)),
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
                Screen::Sorting(s) => {
                    out.push_str("screen=Sorting|");
                    out.push_str(&s.debug_info());
                }
                Screen::Schedule(sc) => {
                    out.push_str("screen=Schedule|");
                    out.push_str(&sc.debug_info());
                }
                Screen::Wardrobe(w) => {
                    out.push_str("screen=Wardrobe|");
                    out.push_str(&w.debug_info());
                }
                Screen::Emotions(e) => {
                    out.push_str("screen=Emotions|");
                    out.push_str(&e.debug_info());
                }
                Screen::Pecs(p) => {
                    out.push_str("screen=Pecs|");
                    out.push_str(&p.debug_info());
                }
                Screen::OddOne(o) => {
                    out.push_str("screen=OddOne|");
                    out.push_str(&o.debug_info());
                }
                Screen::Concepts(c) => {
                    out.push_str("screen=Concepts|");
                    out.push_str(&c.debug_info());
                }
                Screen::Coloring(c) => {
                    out.push_str("screen=Coloring|");
                    out.push_str(&c.debug_info());
                }
                Screen::Puzzles(p) => {
                    out.push_str("screen=Puzzles|");
                    out.push_str(&p.debug_info());
                }
                Screen::Music(m) => {
                    out.push_str("screen=Music|");
                    out.push_str(&m.debug_info());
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
/// 0 = Время (часы), 1 = Счёт (паровозик), 2 = Цвета, 3 = Органы,
/// 4 = Сортировка, 5 = Расписание, 6 = Погода и вещи, 7 = Эмоции,
/// 8 = Карточки просьб, 9 = Что лишнее?, 10 = Понятия, 11 = Раскраска,
/// 12 = Пазлы, 13 = Музыка.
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
            4 => sorting::SortingApp::new(ctx).map(Screen::Sorting).ok(),
            5 => schedule::ScheduleApp::new(ctx).map(Screen::Schedule).ok(),
            6 => wardrobe::WardrobeApp::new(ctx).map(Screen::Wardrobe).ok(),
            7 => emotions::EmotionsApp::new(ctx).map(Screen::Emotions).ok(),
            8 => pecs::PecsApp::new(ctx).map(Screen::Pecs).ok(),
            9 => odd_one_out::OddOneOutApp::new(ctx).map(Screen::OddOne).ok(),
            10 => concepts::ConceptsApp::new(ctx).map(Screen::Concepts).ok(),
            11 => coloring::ColoringApp::new(ctx).map(Screen::Coloring).ok(),
            12 => puzzles::PuzzlesApp::new(ctx).map(Screen::Puzzles).ok(),
            13 => music::MusicApp::new(ctx).map(Screen::Music).ok(),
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

// Снимок настроек (quiet_mode, sound_enabled) для модулей игр: обновляется
// каждый кадр в App::tick. События (клик по ответу, новый раунд) читают его
// через app_settings(), не удерживая заимствование App (иначе RefCell-панника).
thread_local! {
    static SETTINGS_SNAPSHOT: std::cell::Cell<(bool, bool)> =
        const { std::cell::Cell::new((false, false)) };
}

// Снимок общего счёта звёзд: обновляется каждый кадр в App::tick и при каждом
// нажатии в App::on_pointer_down. Модули игр читают его через
// shared_score_total() — без APP.borrow() внутри with_app (именно этот borrow
// вызывал RefCell-панника «already mutably borrowed» и вешал интерфейс).
thread_local! {
    static SCORE_SNAPSHOT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Текущий снимок настроек: (quiet_mode, sound_enabled)
pub fn app_settings() -> (bool, bool) {
    SETTINGS_SNAPSHOT.with(|c| c.get())
}

/// Общий счёт звёзд (для похвалы «серия из 5 шагов» в модулях игр).
/// Читается из SCORE_SNAPSHOT — без обращения к APP.borrow() (иначе
/// RefCell-панника при вызове внутри on_pointer_down).
pub fn shared_score_total() -> u32 {
    SCORE_SNAPSHOT.with(|c| c.get())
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
        // ВАЖНО: set_pointer_capture НЕ вызываем — на мобильных браузерах
        // (Android Chrome / iOS Safari) захват указателя блокирует стандартные
        // события click/touchend, а именно из них мобильный TTS получает
        // доверенный жест активации для speechSynthesis.speak().
        if let Some((x, y)) = canvas_coords(&canvas_for_down, &e) {
            with_app(|app| app.on_pointer_down(x, y));
        }
    }) as Box<dyn FnMut(PointerEvent)>);

    canvas.add_event_listener_with_callback("pointerdown", on_down.as_ref().unchecked_ref())?;
    canvas.add_event_listener_with_callback("pointermove", on_move.as_ref().unchecked_ref())?;
    canvas.add_event_listener_with_callback("pointerup", on_up.as_ref().unchecked_ref())?;

    // Мобильная озвучка (iOS Safari / Android Chrome): speak() из pointerdown
    // часто блокируется — на доверенных жестах touchend/click вызываем JS-
    // разблокировщик и повтор последней отложенной фразы (__ttsRetry).
    let on_tts_retry = Closure::wrap(Box::new(move |_e: web_sys::Event| {
        if let Some(window) = web_sys::window() {
            if let Ok(f) = js_sys::Reflect::get(&window, &js_sys::JsString::from("__ttsRetry")) {
                if f.is_function() {
                    let f: js_sys::Function = f.into();
                    let _ = f.call0(&window);
                }
            }
        }
    }) as Box<dyn FnMut(web_sys::Event)>);
    canvas.add_event_listener_with_callback("touchend", on_tts_retry.as_ref().unchecked_ref())?;
    canvas.add_event_listener_with_callback("click", on_tts_retry.as_ref().unchecked_ref())?;

    // Прокрутка меню колёсиком мыши (wheel): delta_y в пикселях прокрутки
    let on_wheel = Closure::wrap(Box::new(move |e: web_sys::WheelEvent| {
        let dy = e.delta_y();
        with_app(|app| {
            if matches!(app.screen, Screen::Menu) {
                app.menu_scroll_vel = 0.0; // инерция не нужна после колёсика
                app.menu_scroll_y = (app.menu_scroll_y + dy).clamp(0.0, menu::max_scroll());
                app.draw();
            }
        });
    }) as Box<dyn FnMut(web_sys::WheelEvent)>);
    canvas.add_event_listener_with_callback("wheel", on_wheel.as_ref().unchecked_ref())?;

    let document = web_sys::window()
        .ok_or_else(|| JsValue::from_str("Нет окна"))?
        .document()
        .ok_or_else(|| JsValue::from_str("Нет документа"))?;
    // pointercancel — отдельный обработчик: прерванный системой жест не
    // должен открывать карточку меню (финальное QA 22.12.2026)
    let on_cancel = Closure::wrap(Box::new(move |_e: PointerEvent| {
        with_app(|app| app.on_pointer_cancel());
    }) as Box<dyn FnMut(PointerEvent)>);
    document.add_event_listener_with_callback("pointercancel", on_cancel.as_ref().unchecked_ref())?;

    on_down.forget();
    on_move.forget();
    on_up.forget();
    on_tts_retry.forget();
    on_wheel.forget();
    on_cancel.forget();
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
