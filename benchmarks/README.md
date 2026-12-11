# Benchmarks

See the [paper](../docs/paper) for benchmark details and the [data sources](../docs/data-sources.md) for input attribution.

## Build and run with Docker

From the repository root, build the image containing Rust, wasm-pack, Node.js, the Python plotting dependencies, Julia, and Circuitscape 6.1.0.

```sh
docker build -t mini-connectivity-benchmarks -f docker/Dockerfile.benchmarks docker
```

Run the benchmarks from your checkout root and pass `--output-dir PATH`. Choose a directory inside the checkout so the results are available on the host. The runner creates that directory, builds the native CLI and profiling executable, and prepares the scenario inputs.

```sh
docker run --rm --user "$(id -u):$(id -g)" \
  --volume "$PWD:$PWD" --workdir "$PWD" \
  mini-connectivity-benchmarks ./benchmarks/benchmark.sh --output-dir benchmark-output
```

## Optional browser benchmark

Pass `--benchmark-csv PATH` to also generate `docs/paper/figures/benchmarking.png` from a browser export and the Chudleigh residual traces. Manual preparation of this file is required because the benchmarking is run directly in the browser.

To get the CSV, start the browser example in Docker. This builds the Wasm library, prepares the browser inputs, and installs the example dependencies. The example uses the `mini-connectivity` version pinned in its package files.

```sh
docker run --rm --user "$(id -u):$(id -g)" \
  --volume "$PWD:$PWD" --workdir "$PWD" --publish 127.0.0.1:8080:8080 \
  mini-connectivity-benchmarks bash -c \
  'make build bench-inputs && npm ci --prefix example && npm run dev --prefix example -- --host 0.0.0.0 --strictPort'
```

Open [the solver benchmark](http://localhost:8080/benchmark), make sure to navigate to the `solver-benchmark` tab. Enter the number of repetitions. Then, click **Run**, wait for it to finish, and click **Download CSV**. Stop the server and save or move the downloaded file to the checkout root as `benchmark.csv`.

```sh
docker run --rm --user "$(id -u):$(id -g)" \
  --volume "$PWD:$PWD" --workdir "$PWD" \
  mini-connectivity-benchmarks ./benchmarks/benchmark.sh \
  --output-dir benchmark-output --benchmark-csv benchmark.csv
```

## Outputs

- The terminal shows scenario metrics, raster error summaries, and sampling time and memory usage. With a CSV it also shows convergence summaries.
- The selected output directory contains Circuitscape and Rust timing logs, Chudleigh residual traces, and memory profiles as JSON and PNG files.
- Its `chudleigh/` subdirectory contains the prepared Chudleigh resistance rasters, and `scenarios/` contains per-scenario Circuitscape and Rust current maps as ASC and PNG files.
- Its `figures/` subdirectory contains the timing comparison (`cs_vs_wasm.png`), Chudleigh current maps (`circuitscape_current.png` and `rust_low_memory_current.png`), and sensitivity figure (`current-standard-deviation.png`). Passing a CSV also generates `benchmarking.png` there.
- Each run saves its sensitivity samples and plotting cache in a fresh `sampling.*` directory. Use a different output directory to keep the other results from an earlier run.
