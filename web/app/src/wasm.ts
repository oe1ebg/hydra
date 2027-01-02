// The wasm module of the page: one function, `show`. It takes the bytes of one file and the flag `shared` and returns the JSON text.
import init, { show } from './module/hydra_web.js';
import type { ShowResult } from './adapter';

/** Load the module once and give the function that parses its JSON. */
export async function loadShow(): Promise<(bytes: Uint8Array, shared: boolean) => ShowResult> {
  await init();
  return (bytes, shared) => JSON.parse(show(bytes, shared)) as ShowResult;
}
