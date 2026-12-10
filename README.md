# mini-connectivity: Low-memory Biological Connectivity Analysis

This software provides an implementation of connectivity analysis suitable for use in a memory-constrained environment (such as a Wasm/browser or high-throughput applications),
using a geometric multigrid conjugate gradient solver.
This can enable certain kinds of  interactive connectivity modelling for biological systems,
such as ecological mapping.
It can also be used to enable greater parallelism, such as in sampling algorithms.

## Quick-Start

To build and use the command-line application:

```sh
make cli
```

Use `mini-connectivity resistance` to generate a resistance raster,
`mini-connectivity current` to solve an existing
resistance raster, or `mini-connectivity full` to generate resistance and solve current in one run.
See `mini-connectivity --help` and `mini-connectivity <command> --help` for options.

To run the `mini-connectivity current` solver on the Chudleigh example,
first prepare the benchmarking example input rasters with `make bench`.

```sh
make bench
```

Then, run:

```sh
./bin/mini-connectivity current \
  --resistance benchmarks/results/chudleigh/resistance_500.asc \
  --source example/public/geodata/source_500.asc \
  --ground example/public/geodata/ground_500.asc \
  --precision mixed \
  --output current.asc
```

To visualise a result, convert an ASCII raster or GeoTIFF to PNG. The default
uses 100 quantile colour classes. Set `--quantile` to choose a different count:

```sh
./bin/mini-connectivity png --quantile 50 -i current.asc -o current.png
```

For logarithmic scaling, use `--log1p`:

```sh
./bin/mini-connectivity png --log1p -i current.asc -o current-log.png
```

To run a resistance pipeline, see the [the Greater Horseshoe example](example/horseshoe-bat-model.json). 
We use a simple DAG system to define configurable process pipelines specified via JSON.
See [Resistance pipeline JSON specification](docs/pipeline-json-spec.md) for an example.

```sh
./bin/mini-connectivity resistance \
  --threads 4 \
  --model example/horseshoe-bat-model.json \
  --dtm example/data/resistance/dtm.tif \
  --dsm example/data/resistance/dsm.tif \
  --landcover example/data/resistance/lcm.tif \
  --buildings example/data/resistance/buildings.gpkg \
  --roads example/data/resistance/roads.geojson \
  --rivers example/data/resistance/empty.geojson \
  --generic example/data/resistance/empty.geojson \
  --lamps example/data/resistance/empty.geojson \
  --all-layers \
  --output-dir results/
```

See `mini-connectivity resistance --help` for command-line flags.

To run the `mini-connectivity current` solver on the outputted resistance map in low-memory mixed-precision mode:

```sh
./bin/mini-connectivity current \
  --resistance results/total_resistance.tif \
  --source example/data/resistance/source.tif \
  --ground example/data/resistance/ground.tif \
  --precision mixed \
  --output current.tif
```

See `mini-connectivity current --help` for command-line flags.

### Sampling resistance and current

In order to run the full resistance and current pipeline with sampling of parameters, 
the JSON model must be updated. In this example, we will sample
road resistance parameters. Firstly, copy the example pipeline.

```sh
cp example/horseshoe-bat-model.json sampled-model.json
```

In `sampled-model.json`, replace the entire `nodes.road_res` object with:

```json
{
  "input": "inputs.roads",
  "operations": [
    {
      "op": "distance",
      "parameters": {
        "units": "metres",
        "when_empty": "infinity"
      }
    },
    {
      "op": "power_response",
      "parameters": {
        "input_range": [0, 10],
        "base_range": [1, 0],
        "exponent": 1,
        "scale": { "sample": { "log_uniform": [10, 1000000] } },
        "offset": 0,
        "above": 0
      }
    }
  ]
}
```

In this example, we chain together a distance operation, which computes the distance
of a pixel from the nearest feature, with a power response function. In the power
response, we sample the log scale uniformly. 
Each sample draws a peak road resistance between 10 and 1,000,000, with equal
probability across powers of ten.

Run five samples, calculating current from each resistance map and
saving every sample:

```sh
./bin/mini-connectivity full \
  --threads 4 \
  --model sampled-model.json \
  --dtm example/data/resistance/dtm.tif \
  --dsm example/data/resistance/dsm.tif \
  --landcover example/data/resistance/lcm.tif \
  --buildings example/data/resistance/buildings.gpkg \
  --roads example/data/resistance/roads.geojson \
  --rivers example/data/resistance/empty.geojson \
  --generic example/data/resistance/empty.geojson \
  --lamps example/data/resistance/empty.geojson \
  --source example/data/resistance/source.tif \
  --ground example/data/resistance/ground.tif \
  --samples 5 --seed 42 --save-samples \
  --output-dir results-sampled/
```

See `results-sampled` for the results.

For the same five samples and summary maps without saving individual samples,
use the same seed and omit `--save-samples`:

```sh
./bin/mini-connectivity full \
  --threads 4 \
  --model sampled-model.json \
  --dtm example/data/resistance/dtm.tif \
  --dsm example/data/resistance/dsm.tif \
  --landcover example/data/resistance/lcm.tif \
  --buildings example/data/resistance/buildings.gpkg \
  --roads example/data/resistance/roads.geojson \
  --rivers example/data/resistance/empty.geojson \
  --generic example/data/resistance/empty.geojson \
  --lamps example/data/resistance/empty.geojson \
  --source example/data/resistance/source.tif \
  --ground example/data/resistance/ground.tif \
  --samples 5 --seed 42 \
  --output-dir results-summary/
```

The second run avoids storing individual maps on disk, accumulating pipeline results during sampling.

## Prerequisites

- CLI and library: [Rust](https://rustup.rs)
- CLI GIS input/output: GDAL development libraries and `pkg-config` (e.g. `sudo apt install libgdal-dev pkg-config` on Debian/Ubuntu).
- Wasm integration: [wasm-pack](https://rustwasm.github.io/wasm-pack/installer/) and the nightly Rust toolchain pinned in the Makefile, with `rust-src` and the `wasm32-unknown-unknown` target. `make build` generates both single-threaded and threaded Wasm artifacts.
- Browser example: [Node.js](https://nodejs.org)

## Build

This repository contains both a Rust library, CLI utilities, examples, and benchmarking and evaluation codes.

To build the entire project with `make`: 

```
make build
```

To build the CLI utiliies:

```
make cli
```

To also build the scenario/benchmark extras (the `mini-connectivity` executable and
the prepared scenario rasters), run:

```
make bench
```

### Run the CLI with Docker

With Docker installed, build the image from the repository root:

```sh
docker build -f docker/Dockerfile -t mini-connectivity .
docker run --rm mini-connectivity --help
```

```sh
docker run --rm --volume "$PWD:$PWD" --workdir "$PWD" mini-connectivity png \
  --input example/public/geodata/base_resistance_500.asc \
  --output base_resistance_500.png
```

### Build Wasm with Docker

From the repository root, build the Wasm builder image and mount the checkout:

```sh
docker build -f docker/Dockerfile.wasm -t mini-connectivity-wasm-builder .
docker run --rm --user "$(id -u):$(id -g)" \
  -v "$PWD:/workspace" mini-connectivity-wasm-builder
```

The container runs `make build` and writes the generated files to `pkg/` and
`lib/` in the checkout.

## Example frontend

```
make serve
```

## Tests

To run the tests:

```sh
make test
```

## Documentation

- [Resistance pipeline JSON specification](docs/pipeline-json-spec.md)
- [Benchmarks](benchmarks/README.md)
- [JavaScript API](lib/README.md)
- [Example](example/README.md)
- [Paper](docs/paper/README.md)
- [Architecture](docs/architecture.md)
- [Data sources and attribution](docs/data-sources.md)
- [License](COPYING.md)

## Cargo features

The Rust crate here has a few feature flags. 

- `bin`: compiles the main CLI executables. 
- `developer`: enables the `mini-connectivity-profile` executable.
- `instrumentation-profile`: enables solver memory instrumentation in the library.
