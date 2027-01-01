// The wasm module of the page: one function, `show`. It takes the bytes of one file and returns the JSON text.
import init, { show } from './module/hydra_web.js';
import type { ShowResult } from './adapter';

/** Load the module once and give the function that parses its JSON. */
export async function loadShow(): Promise<(bytes: Uint8Array) => ShowResult> {
  await init();
  return (bytes) => JSON.parse(show(bytes)) as ShowResult;
}
