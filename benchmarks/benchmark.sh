#!/usr/bin/env bash
set -euo pipefail

record_residuals() {
    local solver=$1 precision=$2 trace=$3
    local status=0
    target/release/mini-connectivity-profile \
        --resistance "$results/chudleigh/resistance_2000.asc" \
        --source example/public/geodata/source_2000.asc \
        --ground example/public/geodata/ground_2000.asc \
        --ground-mode shunt --solver "$solver" --precision "$precision" --residuals \
        > /dev/null 2> "$trace" || status=$?

    # The convergence plot can report a completed solve that missed its tolerance.
    if [[ "$status" -ne 0 ]] &&
        ! [[ "$status" -eq 1 && "$(tail -n 1 "$trace")" == "error: solve did not meet tolerance:"* ]]; then
        cat "$trace" >&2
        return "$status"
    fi
}

record_memory_profile() {
    local solver=$1 profile=$2
    cargo run --profile release-prof --features developer --bin mini-connectivity-profile -- \
        --resistance "$results/chudleigh/resistance_500.asc" \
        --source example/public/geodata/source_500.asc \
        --ground example/public/geodata/ground_500.asc \
        --solver "$solver" --ground-mode shunt > "$profile"
    python3 "$scripts/plot_instrumentation_profile.py" "$profile"
}

usage() {
    printf 'Usage: %s --output-dir PATH [--benchmark-csv PATH]\n' "$0" >&2
    exit 1
}

results=
benchmark_csv=
while [[ $# -gt 0 ]]; do
    [[ $# -ge 2 && -n "$2" && "$2" != --* ]] || usage
    case "$1" in
        --output-dir) results=$2 ;;
        --benchmark-csv) benchmark_csv=$2 ;;
        *) usage ;;
    esac
    shift 2
done
[[ -n "$results" ]] || usage
if [[ "$results" != /* ]]; then
    results="$PWD/$results"
fi
if [[ -n "$benchmark_csv" ]]; then
    if [[ "$benchmark_csv" != /* ]]; then
        benchmark_csv="$PWD/$benchmark_csv"
    fi
    if [[ ! -f "$benchmark_csv" || ! -r "$benchmark_csv" || ! -s "$benchmark_csv" ]]; then
        printf 'Expected a readable, nonempty benchmark CSV: %s\n' "$benchmark_csv" >&2
        exit 1
    fi
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."
scripts=benchmarks/scripts
figures="$results/figures"
export CHUDLEIGH_OUTPUT_DIR="$results/chudleigh"

mkdir -p "$figures"
make bench
python3 "$scripts/scenario_metrics.py"

bash "$scripts/run-cs-comparison.sh" "$results"
python3 "$scripts/plot_circuitscape_vs_rust_time_and_memory.py" \
    "$results/rust-mixed-precision-low-mem-bench.out" \
    "$results/rust-lowmem-bench.out" "$results/cs-julia-bench.out" \
    "$figures/cs_vs_wasm.png"
bash "$scripts/run-paper-current-comparison.sh" "$figures"

cargo build --release --features developer --bin mini-connectivity-profile
record_residuals mg f64 "$results/chudleigh-explicit.log"
record_residuals mg-lowmem f64 "$results/chudleigh-lowmem.log"
record_residuals mg-lowmem mixed "$results/chudleigh-mixed.log"
if [[ -n "$benchmark_csv" ]]; then
    python3 "$scripts/plot_browser_solver_metrics_and_cg_traces.py" "$benchmark_csv" \
        "$results/chudleigh-explicit.log" "$results/chudleigh-lowmem.log" \
        "$results/chudleigh-mixed.log" --output "$figures/benchmarking.png"
fi

record_memory_profile mg "$results/profile.json"
record_memory_profile mg-lowmem "$results/profile-lowmem.json"

sampling_run=$(mktemp -d "$results/sampling.XXXXXX")
sampling_directory="$sampling_run/samples"
/usr/bin/time -v bash "$scripts/run-sampling.sh" "$sampling_directory"
python3 "$scripts/postprocess_light_samples.py" "$sampling_directory"
python3 "$scripts/plot_current_sensitivity_to_light_resistance.py" \
    --cache "$sampling_directory/plot_data.npz" --output "$figures/current-standard-deviation.png"
