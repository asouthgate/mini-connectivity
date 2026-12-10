import * as bindings from './mini-connectivity-threaded.js';
import wasmUrl from './mini-connectivity-threaded_bg.wasm?url';
import { startWorker } from './worker-runtime.js';

startWorker(bindings, wasmUrl);
