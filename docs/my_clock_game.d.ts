/* tslint:disable */
/* eslint-disable */

export class ClockGame {
    free(): void;
    [Symbol.dispose](): void;
    constructor(canvas_id: string);
}

/**
 * Отладка: состояние игры для автотестов
 */
export function debug_state(): string;

/**
 * Переключение раздела из JS (верхняя навигация в index.html):
 * 0 = Время (часы), 1 = Счёт (паровозик), 2 = Цвета, 3 = Органы,
 * 4 = Сортировка, 5 = Расписание, 6 = Погода и вещи, 7 = Эмоции,
 * 8 = Карточки просьб, 9 = Что лишнее?, 10 = Понятия, 11 = Раскраска,
 * 12 = Пазлы, 13 = Музыка.
 * Возвращает true при успехе.
 */
export function goto_section(idx: number): boolean;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_clockgame_free: (a: number, b: number) => void;
    readonly clockgame_new: (a: number, b: number) => [number, number, number];
    readonly debug_state: () => [number, number];
    readonly goto_section: (a: number) => number;
    readonly wasm_bindgen_7f194e2201f1b568___convert__closures_____invoke___web_sys_eaf4f1a1a3f44c14___features__gen_WheelEvent__WheelEvent______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_7f194e2201f1b568___convert__closures_____invoke___web_sys_eaf4f1a1a3f44c14___features__gen_WheelEvent__WheelEvent______true__4: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_7f194e2201f1b568___convert__closures_____invoke___web_sys_eaf4f1a1a3f44c14___features__gen_WheelEvent__WheelEvent______true__5: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_7f194e2201f1b568___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly wasm_bindgen_7f194e2201f1b568___convert__closures_____invoke_______true__1_: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
