import * as bindings from './mini-connectivity-single.js';
import wasmUrl from './mini-connectivity-single_bg.wasm?url';
import { startWorker } from './worker-runtime.js';

startWorker(bindings, wasmUrl);
