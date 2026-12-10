import {
  pipelineWorkerSource,
  threadedWorkerSource,
} from './mini-connectivity-worker-sources.js';

function createWorkerFromSource(source, wasmUrl) {
  const absoluteWasmUrl = new URL(wasmUrl, document.baseURI).href;
  const script = new Blob([
    `const workerWasmUrl = ${JSON.stringify(absoluteWasmUrl)};\n`,
    source,
  ], { type: 'text/javascript' });
  const workerUrl = URL.createObjectURL(script);
  try {
    const worker = new Worker(workerUrl, { type: 'module' });
    const terminate = worker.terminate.bind(worker);
    worker.terminate = () => {
      terminate();
      URL.revokeObjectURL(workerUrl);
    };
    return worker;
  } catch (error) {
    URL.revokeObjectURL(workerUrl);
    throw error;
  }
}

export function createPipelineWorker(wasmUrl) {
  return createWorkerFromSource(pipelineWorkerSource, wasmUrl);
}

export function createThreadedWorker(wasmUrl) {
  return createWorkerFromSource(threadedWorkerSource, wasmUrl);
}
