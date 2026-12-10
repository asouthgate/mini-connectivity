import { writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const workerEntries = {
  pipelineWorkerSource: 'worker.js',
  threadedWorkerSource: 'worker-threaded.js',
};
const workerWasmUrl = {
  name: 'worker-wasm-url',
  setup(builder) {
    builder.onResolve({ filter: /_bg\.wasm\?url$/ }, () => ({
      path: 'wasm-url',
      namespace: 'worker-wasm-url',
    }));
    builder.onLoad({ filter: /^wasm-url$/, namespace: 'worker-wasm-url' }, () => ({
      contents: 'export default workerWasmUrl;',
    }));
  },
};

const workerExports = await Promise.all(Object.entries(workerEntries).map(async ([name, filename]) => {
  const { outputFiles: [bundle] } = await build({
    entryPoints: [fileURLToPath(new URL(filename, import.meta.url))],
    bundle: true,
    format: 'esm',
    write: false,
    plugins: [workerWasmUrl],
  });
  return `export const ${name} = ${JSON.stringify(bundle.text)};\n`;
}));

await writeFile(new URL('mini-connectivity-worker-sources.js', import.meta.url), workerExports.join(''));
