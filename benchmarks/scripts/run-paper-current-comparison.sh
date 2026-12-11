#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
figures=${1:-docs/paper/figures}
chudleigh_inputs=${CHUDLEIGH_OUTPUT_DIR:-benchmarks/results/chudleigh}
make cli bench-inputs
mkdir -p "$figures"

work_dir=$(mktemp -d)
trap 'rm -rf "$work_dir"' EXIT
CIRCUITSCAPE_OUTPUT="$work_dir/results.out" CIRCUITSCAPE_HABITAT="$chudleigh_inputs/resistance_500.asc" \
  awk '
    /^output_file = / { print "output_file = " ENVIRON["CIRCUITSCAPE_OUTPUT"]; next }
    /^habitat_file = / { print "habitat_file = " ENVIRON["CIRCUITSCAPE_HABITAT"]; next }
    /^write_as_tif = / { print "write_as_tif = False"; next }
    { print }
  ' tests/cs.ini > "$work_dir/cs.ini"
julia --startup-file=no -e 'using Circuitscape; Circuitscape.compute(ARGS[1])' "$work_dir/cs.ini"

bin/mini-connectivity current \
  --resistance "$chudleigh_inputs/resistance_500.asc" \
  --source example/public/geodata/source_500.asc \
  --ground example/public/geodata/ground_500.asc \
  --precision f64 --tol 1e-6 --max-iter 100000 \
  --output "$work_dir/rust_current.asc"

python3 benchmarks/scripts/compare_rasters.py \
  "$work_dir/results_curmap.asc" "$work_dir/rust_current.asc"
python3 benchmarks/scripts/tif2png.py --quantile --colorbar \
  "$work_dir/results_curmap.asc" "$work_dir/rust_current.asc" "$figures"
