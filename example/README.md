# Browser example

This directory contains an example 
ReactJS application using the connectivity solver.
This is intended as an example to be run locally, not as a
production application.

## Build and run

Run these commands from the repository root. The first command prepares the
example data.

```sh
make bench
make build
cd example
npm ci
WASM_THREADS=1 npm run dev
```

See [data sources and attribution](../docs/data-sources.md) for the bundled inputs.
