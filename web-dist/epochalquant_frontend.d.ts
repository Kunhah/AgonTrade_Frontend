/* tslint:disable */
/* eslint-disable */
/**
 * The `ReadableStreamType` enum.
 *
 * *This API requires the following crate features to be activated: `ReadableStreamType`*
 */

type ReadableStreamType = "bytes";

export class IntoUnderlyingByteSource {
  private constructor();
  free(): void;
  [Symbol.dispose](): void;
  pull(controller: ReadableByteStreamController): Promise<any>;
  start(controller: ReadableByteStreamController): void;
  cancel(): void;
  readonly autoAllocateChunkSize: number;
  readonly type: ReadableStreamType;
}

export class IntoUnderlyingSink {
  private constructor();
  free(): void;
  [Symbol.dispose](): void;
  abort(reason: any): Promise<any>;
  close(): Promise<any>;
  write(chunk: any): Promise<any>;
}

export class IntoUnderlyingSource {
  private constructor();
  free(): void;
  [Symbol.dispose](): void;
  pull(controller: ReadableStreamDefaultController): Promise<any>;
  cancel(): void;
}

export class JSOwner {
  private constructor();
  free(): void;
  [Symbol.dispose](): void;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
  readonly memory: WebAssembly.Memory;
  readonly main: (a: number, b: number) => number;
  readonly __wbg_jsowner_free: (a: number, b: number) => void;
  readonly __wbg_intounderlyingsource_free: (a: number, b: number) => void;
  readonly intounderlyingsource_cancel: (a: number) => void;
  readonly intounderlyingsource_pull: (a: number, b: any) => any;
  readonly __wbg_intounderlyingbytesource_free: (a: number, b: number) => void;
  readonly __wbg_intounderlyingsink_free: (a: number, b: number) => void;
  readonly intounderlyingbytesource_autoAllocateChunkSize: (a: number) => number;
  readonly intounderlyingbytesource_cancel: (a: number) => void;
  readonly intounderlyingbytesource_pull: (a: number, b: any) => any;
  readonly intounderlyingbytesource_start: (a: number, b: any) => void;
  readonly intounderlyingbytesource_type: (a: number) => number;
  readonly intounderlyingsink_abort: (a: number, b: any) => any;
  readonly intounderlyingsink_close: (a: number) => any;
  readonly intounderlyingsink_write: (a: number, b: any) => any;
  readonly wasm_bindgen_37a79c60694dbc8f___convert__closures_____invoke___web_sys_134ada991386f9f6___features__gen_Event__Event_____: (a: number, b: number, c: any) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___closure__destroy___dyn_for__a__core_360e5577283b395f___ops__function__Fn____a_web_sys_134ada991386f9f6___features__gen_Event__Event____Output_______: (a: number, b: number) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___convert__closures_____invoke___web_sys_134ada991386f9f6___features__gen_MessageEvent__MessageEvent_____: (a: number, b: number, c: any) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___closure__destroy___dyn_core_360e5577283b395f___ops__function__FnMut__web_sys_134ada991386f9f6___features__gen_MessageEvent__MessageEvent____Output_______: (a: number, b: number) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___convert__closures_____invoke______: (a: number, b: number) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___convert__closures_____invoke_______1_: (a: number, b: number) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___closure__destroy___dyn_core_360e5577283b395f___ops__function__FnMut_____Output_______: (a: number, b: number) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___convert__closures________invoke___web_sys_134ada991386f9f6___features__gen_Event__Event_____: (a: number, b: number, c: any) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___convert__closures_____invoke___wasm_bindgen_37a79c60694dbc8f___JsValue_____: (a: number, b: number, c: any) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___closure__destroy___dyn_core_360e5577283b395f___ops__function__FnMut__wasm_bindgen_37a79c60694dbc8f___JsValue____Output_______: (a: number, b: number) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___convert__closures_____invoke___alloc_9d50a08b0b80cbfd___vec__Vec_u32___js_sys_3a2979e2f1960295___Uint8Array__core_360e5577283b395f___option__Option_alloc_9d50a08b0b80cbfd___vec__Vec_alloc_9d50a08b0b80cbfd___string__String____core_360e5577283b395f___option__Option_alloc_9d50a08b0b80cbfd___vec__Vec_alloc_9d50a08b0b80cbfd___string__String_______: (a: number, b: number, c: number, d: number, e: any, f: number, g: number, h: number, i: number) => void;
  readonly wasm_bindgen_37a79c60694dbc8f___convert__closures_____invoke___wasm_bindgen_37a79c60694dbc8f___JsValue__wasm_bindgen_37a79c60694dbc8f___JsValue_____: (a: number, b: number, c: any, d: any) => void;
  readonly __wbindgen_malloc: (a: number, b: number) => number;
  readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
  readonly __wbindgen_exn_store: (a: number) => void;
  readonly __externref_table_alloc: () => number;
  readonly __wbindgen_externrefs: WebAssembly.Table;
  readonly __wbindgen_free: (a: number, b: number, c: number) => void;
  readonly __externref_drop_slice: (a: number, b: number) => void;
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
