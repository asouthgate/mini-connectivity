"""Run Circuitscape and Rust on the same rasters and save their timing logs and current maps."""

import argparse
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory


SCRIPT_DIRECTORY = Path(__file__).resolve().parent
REPOSITORY_ROOT = SCRIPT_DIRECTORY.parent.parent
SCENARIOS_DIRECTORY = Path("benchmarks/scenarios")
REPETITIONS = 5
CLI = "bin/mini-connectivity"


def write_circuitscape_config(template, config, output):
    """Write a temporary INI with the comparison precision, tolerance, and output path."""
    settings = {
        "precision": "double",
        "output_file": str(output / "circuitscape.out"),
        "residual_tolerance": "1e-4",
    }
    lines = []
    for line in template.read_text().splitlines():
        key = line.partition("=")[0].strip()
        if key in settings:
            lines.append(f"{key} = {settings.pop(key)}")
        else:
            lines.append(line)
    for key, value in settings.items():
        lines.append(f"{key} = {value}")
    config.write_text("\n".join(lines) + "\n")


def record_timed_run(command, log_path, scenario, repetition, solver, precision, tolerance):
    """Append the run details and GNU time output to the solver's log."""
    print(f"{scenario}: run {repetition}/{REPETITIONS}, {solver} {precision}", flush=True)
    with log_path.open("a") as log:
        log.write(f"\nscenario={scenario} run={repetition}\n")
        log.write(f"precision={precision} tol={tolerance}\n")
        log.flush()
        subprocess.run(["/usr/bin/time", "-v", *command], stdout=log,
                       stderr=subprocess.STDOUT, check=True)


def rust_current_command(inputs, output_path, precision, tolerance):
    """Build the Rust low-memory solver command for a comparison run."""
    return [
        CLI, "current",
        "--resistance", inputs / "resistance.asc",
        "--source", inputs / "source.asc",
        "--ground", inputs / "ground.asc",
        "--precision", precision,
        "--coarsenu", "25", "--l0nu", "2", "--l1nu", "5",
        "--coarseomega", "0.4", "--l0omega", "0.95", "--l0postnu", "40",
        "--tol", tolerance, "--max-iter", "100000",
        "--output", output_path,
    ]


def render_current_map(raster):
    """Render a current raster as a PNG beside the input file."""
    subprocess.run([CLI, "png", "-i", raster, "-o", raster.with_suffix(".png")], check=True)


def run_scenario(scenario, output, config, results):
    """Run all solver repetitions for a scenario, then compare the final rasters."""
    inputs = SCENARIOS_DIRECTORY / scenario
    output.mkdir(parents=True, exist_ok=True)
    write_circuitscape_config(inputs / "Circuitscape.ini", config, output)

    circuitscape = [
        "julia", "--startup-file=no", "-e",
        'using Circuitscape; @assert pkgversion(Circuitscape) == v"6.1.0"; Circuitscape.compute(ARGS[1])',
        config,
    ]
    rust_map = output / "rust_current.asc"
    mixed_map = output / "rust_current_mixed.asc"
    rust_f64 = rust_current_command(inputs, rust_map, "f64", "1e-4")
    rust_mixed = rust_current_command(inputs, mixed_map, "mixed", "1e-3")

    for repetition in range(1, REPETITIONS + 1):
        record_timed_run(circuitscape, results / "cs-julia-bench.out",
                         scenario, repetition, "Circuitscape", "f64", "1e-4")
        record_timed_run(rust_f64, results / "rust-lowmem-bench.out",
                         scenario, repetition, "Rust low-memory MG", "f64", "1e-4")
        record_timed_run(rust_mixed, results / "rust-mixed-precision-low-mem-bench.out",
                         scenario, repetition, "Rust low-memory MG", "mixed", "1e-3")

    circuitscape_map = output / "circuitscape_curmap.asc"
    render_current_map(circuitscape_map)
    for rust_current_map in (rust_map, mixed_map):
        render_current_map(rust_current_map)
        subprocess.run([
            sys.executable, SCRIPT_DIRECTORY / "compare_rasters.py",
            "--strict-nodata", circuitscape_map, rust_current_map,
        ], check=True)


def main():
    """Build the CLI and run the comparison on each prepared benchmark scenario."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output_directory", nargs="?", type=Path)
    args = parser.parse_args()

    # The checked-in Circuitscape configs refer to inputs relative to the repository root.
    os.chdir(REPOSITORY_ROOT)
    os.environ["LC_ALL"] = "C"
    subprocess.run(["make", "cli"], check=True)

    results = args.output_directory or Path("benchmarks/results")
    results.mkdir(parents=True, exist_ok=True)
    (results / "cs-julia-bench.out").write_text("")
    (results / "rust-lowmem-bench.out").write_text("")
    (results / "rust-mixed-precision-low-mem-bench.out").write_text("")

    with TemporaryDirectory() as config_directory:
        for scenario in ("point_lights", "dsm", "linear_res"):
            if args.output_directory is None:
                output = SCENARIOS_DIRECTORY / scenario / "output"
            else:
                output = results / "scenarios" / scenario
            config = Path(config_directory) / f"{scenario}.ini"
            run_scenario(scenario, output, config, results)


if __name__ == "__main__":
    main()
