#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
export LC_ALL=C
make cli

config_dir=$(mktemp -d)
trap 'rm -rf "$config_dir"' EXIT
results=${1:-benchmarks/results}
circuitscape_trace="$results/cs-julia-bench.out"
rust_trace="$results/rust-lowmem-bench.out"
mixed_trace="$results/rust-mixed-precision-low-mem-bench.out"
mkdir -p "$results"
for trace in "$circuitscape_trace" "$rust_trace" "$mixed_trace"; do
  : > "$trace"
done

for scenario in point_lights dsm linear_res; do
  if [[ $# -gt 0 ]]; then
    output="$results/scenarios/$scenario"
  else
    output="benchmarks/scenarios/$scenario/output"
  fi
  mkdir -p "$output"
  config="$config_dir/$scenario.ini"
  sed_output=${output//\\/\\\\}
  sed_output=${sed_output//&/\\&}
  sed_output=${sed_output//|/\\|}
  sed -E \
    -e 's/^([[:space:]]*precision[[:space:]]*=).*/\1 double/' \
    -e "s|^([[:space:]]*output_file[[:space:]]*=).*|\1 $sed_output/circuitscape.out|" \
    -e '/^[[:space:]]*residual_tolerance[[:space:]]*=/d' \
    "benchmarks/scenarios/$scenario/Circuitscape.ini" > "$config"
  printf 'residual_tolerance = 1e-4\n' >> "$config"

  for run in {1..5}; do
    echo "$scenario: run $run/5, Circuitscape f64"
    printf '\nscenario=%s run=%s\nprecision=f64 tol=1e-4\n' "$scenario" "$run" >> "$circuitscape_trace"
    /usr/bin/time -v julia --startup-file=no -e \
      'using Circuitscape; @assert pkgversion(Circuitscape) == v"6.1.0"; Circuitscape.compute(ARGS[1])' \
      "$config" >> "$circuitscape_trace" 2>&1

    for precision in f64 mixed; do
      if [[ "$precision" == mixed ]]; then
        trace=$mixed_trace
        suffix=_mixed
        tol=1e-3
      else
        trace=$rust_trace
        suffix=
        tol=1e-4
      fi
      echo "$scenario: run $run/5, Rust low-memory MG $precision"
      printf '\nscenario=%s run=%s\nprecision=%s tol=%s\n' "$scenario" "$run" "$precision" "$tol" >> "$trace"
      /usr/bin/time -v bin/mini-connectivity current \
        --resistance "benchmarks/scenarios/$scenario/resistance.asc" \
        --source "benchmarks/scenarios/$scenario/source.asc" \
        --ground "benchmarks/scenarios/$scenario/ground.asc" \
        --precision "$precision" \
        --coarsenu 25 --l0nu 2 --l1nu 5 \
        --coarseomega 0.4 --l0omega 0.95 --l0postnu 40 \
        --tol "$tol" --max-iter 100000 \
        --output "$output/rust_current$suffix.asc" >> "$trace" 2>&1
    done
  done
  bin/mini-connectivity png -i "$output/circuitscape_curmap.asc" -o "$output/circuitscape_curmap.png"
  for suffix in '' _mixed; do
    bin/mini-connectivity png -i "$output/rust_current$suffix.asc" -o "$output/rust_current$suffix.png"
    python3 benchmarks/scripts/compare_rasters.py --strict-nodata \
      "$output/circuitscape_curmap.asc" "$output/rust_current$suffix.asc"
  done
done
