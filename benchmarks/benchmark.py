"""Run the native benchmark suite and optionally plot a browser benchmark CSV."""

import argparse
import os
from pathlib import Path
from subprocess import DEVNULL, run
import sys
from tempfile import mkdtemp


BENCHMARK_DIRECTORY = Path(__file__).resolve().parent
SCRIPTS = BENCHMARK_DIRECTORY / "scripts"
GEODATA = Path("example/public/geodata")


def record_residuals(chudleigh, solver, precision, trace_path):
    """Save a native solver trace, including completed solves that miss tolerance."""
    with trace_path.open("w") as trace:
        result = run([
            "target/release/mini-connectivity-profile",
            "--resistance", chudleigh / "resistance_2000.asc",
            "--source", GEODATA / "source_2000.asc",
            "--ground", GEODATA / "ground_2000.asc",
            "--ground-mode", "shunt", "--solver", solver,
            "--precision", precision, "--residuals",
        ], stdout=DEVNULL, stderr=trace)
    if result.returncode == 0:
        return

    trace_text = trace_path.read_text()
    lines = trace_text.splitlines()
    if result.returncode == 1 and lines and lines[-1].startswith("error: solve did not meet tolerance:"):
        return

    print(trace_text, end="", file=sys.stderr)
    result.check_returncode()


def record_memory_profile(chudleigh, solver, profile_path):
    """Save a native memory profile as JSON and plot it beside the JSON file."""
    with profile_path.open("w") as profile:
        run([
            "cargo", "run", "--profile", "release-prof", "--features", "developer",
            "--bin", "mini-connectivity-profile", "--",
            "--resistance", chudleigh / "resistance_500.asc",
            "--source", GEODATA / "source_500.asc",
            "--ground", GEODATA / "ground_500.asc",
            "--solver", solver, "--ground-mode", "shunt",
        ], stdout=profile, check=True)
    run([sys.executable, SCRIPTS / "plot_instrumentation_profile.py", profile_path], check=True)


def main():
    """Prepare inputs and run the benchmark stages in order."""
    parser = argparse.ArgumentParser(prog="benchmark.sh", description=__doc__)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--benchmark-csv", type=Path)
    args = parser.parse_args()

    results = args.output_dir.absolute()
    benchmark_csv = args.benchmark_csv
    if benchmark_csv is not None:
        benchmark_csv = benchmark_csv.absolute()
        if (not benchmark_csv.is_file() or not os.access(benchmark_csv, os.R_OK)
                or benchmark_csv.stat().st_size == 0):
            parser.error(f"Expected a readable, nonempty benchmark CSV: {benchmark_csv}")

    os.chdir(BENCHMARK_DIRECTORY.parent)
    figures = results / "figures"
    figures.mkdir(parents=True, exist_ok=True)
    chudleigh = results / "chudleigh"
    os.environ["CHUDLEIGH_OUTPUT_DIR"] = str(chudleigh)
    python = sys.executable

    run(["make", "bench"], check=True)
    run([python, SCRIPTS / "scenario_metrics.py"], check=True)

    run([python, SCRIPTS / "run_circuitscape_comparison.py", results], check=True)
    run([
        python, SCRIPTS / "plot_circuitscape_vs_rust_time_and_memory.py",
        results / "rust-mixed-precision-low-mem-bench.out",
        results / "rust-lowmem-bench.out",
        results / "cs-julia-bench.out",
        figures / "cs_vs_wasm.png",
    ], check=True)
    run(["bash", SCRIPTS / "run-paper-current-comparison.sh", figures], check=True)

    run(["cargo", "build", "--release", "--features", "developer",
         "--bin", "mini-connectivity-profile"], check=True)
    explicit_trace = results / "chudleigh-explicit.log"
    lowmem_trace = results / "chudleigh-lowmem.log"
    mixed_trace = results / "chudleigh-mixed.log"
    record_residuals(chudleigh, "mg", "f64", explicit_trace)
    record_residuals(chudleigh, "mg-lowmem", "f64", lowmem_trace)
    record_residuals(chudleigh, "mg-lowmem", "mixed", mixed_trace)

    if benchmark_csv is not None:
        run([
            python, SCRIPTS / "plot_browser_solver_metrics_and_cg_traces.py",
            benchmark_csv, explicit_trace, lowmem_trace, mixed_trace,
            "--output", figures / "benchmarking.png",
        ], check=True)

    record_memory_profile(chudleigh, "mg", results / "profile.json")
    record_memory_profile(chudleigh, "mg-lowmem", results / "profile-lowmem.json")

    sampling_run = Path(mkdtemp(prefix="sampling.", dir=results))
    sampling_directory = sampling_run / "samples"
    run(["/usr/bin/time", "-v", python, SCRIPTS / "run_sampling.py", sampling_directory], check=True)
    run([python, SCRIPTS / "postprocess_light_samples.py", sampling_directory], check=True)
    run([
        python, SCRIPTS / "plot_current_sensitivity_to_light_resistance.py",
        "--cache", sampling_directory / "plot_data.npz",
        "--output", figures / "current-standard-deviation.png",
    ], check=True)


if __name__ == "__main__":
    main()
