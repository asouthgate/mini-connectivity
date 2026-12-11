"""Plot browser solver metrics alongside native conjugate gradient residuals.

Read solve time, WASM linear memory, and iteration counts from a browser CSV.
Read residuals from explicit, low-memory, and mixed-precision solver logs.
"""

import argparse
from collections import defaultdict
import csv
import math
import matplotlib
from pathlib import Path
from statistics import mean

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import MaxNLocator

RUN_STYLES = {
    "jacobi": ("Jacobi CG", "#444444", "-", "s"),
    "gmg": ("Explicit f64", "#e66101", "-", "x"),
    "gmg-lowmem": ("Low-memory f64", "#008450", "--", "o"),
    "gmg-lowmem-f32": ("Low-memory f32", "purple", ":", "v"),
    "gmg-mixedp-lowmem": ("Low-memory mixed", "purple", "-.", "^"),
}

TRACE_MODES = (
    ("gmg", 1e-4),
    ("gmg-lowmem", 1e-4),
    ("gmg-mixedp-lowmem", 1e-3),
)

METRICS = (
    ("conn_time_s", "Time (s)"),
    ("conn_mem_mb", "WASM linear memory (MiB)"),
    ("total_iters", "CG iterations"),
)

def parse_residual_sample(line):
    """Read the relative residual and optional smoothing sweep from a CG row."""
    # The solver log contains residuals across MG levels as well as at each CG step
    # We extract only the CG step fields

    fields = line.split()
    if (len(fields) < 7 or fields[0].lower() != "profile"
            or not fields[1].isdecimal() or fields[2].lower() != "cg"):
        return None

    step = " ".join(fields[3:5]).lower()
    if step in ("cg initial", "cg update"):
        _, relative_residual = fields[5:7]
        return float(relative_residual), None
    if step == "final post-sweep" and len(fields) >= 8:
        sweep, separator, count = fields[5].partition("/")
        if separator and sweep.isdecimal() and count.isdecimal():
            _, relative_residual = fields[6:8]
            return float(relative_residual), (int(sweep), int(count))
    return None


def read_trace(lines):
    """Return ordered CG residuals, the last smoothing residual, and whether tolerance was met."""
    residuals = []
    final_residual = None
    converged = True
    for line in lines:
        if line.startswith("error: solve did not meet tolerance:"):
            converged = False
            continue

        sample = parse_residual_sample(line)
        if sample is None:
            continue
        residual, smoothing_sweep = sample
        if smoothing_sweep is None:
            residuals.append(residual)
            continue

        sweep, sweep_count = smoothing_sweep
        if sweep == sweep_count:
            final_residual = residual

    if not residuals or final_residual is None:
        raise ValueError("Trace needs CG residuals and a final smoothing residual")
    return residuals, final_residual, converged


def load_benchmarks(csv_path):
    """Group recognized browser CSV samples by raster width and solver mode."""
    samples = defaultdict(list)
    with csv_path.open(newline="") as source:
        for row in csv.DictReader(source):
            run = row["run"]
            if run in RUN_STYLES:
                values = tuple(float(row[column]) for column, _ in METRICS)
                samples[int(row["resolution"]), run].append(values)
    if not samples:
        raise ValueError(f"No recognized benchmark runs in {csv_path}")
    return samples


def summarize_solver_metric(samples, resolutions, run, metric_index):
    """Return the mean and the distances to the minimum and maximum at each resolution."""
    averages = []
    lower_errors = []
    upper_errors = []
    for resolution in resolutions:
        rows = samples.get((resolution, run))
        if not rows:
            averages.append(math.nan)
            lower_errors.append(math.nan)
            upper_errors.append(math.nan)
            continue

        values = [row[metric_index] for row in rows]
        average = mean(values)
        averages.append(average)
        lower_errors.append(average - min(values))
        upper_errors.append(max(values) - average)
    return averages, [lower_errors, upper_errors]


def plot_resolution_metrics(axes, samples):
    """Plot mean solve time, memory, and iteration counts with min-to-max bars."""
    resolutions = sorted({resolution for resolution, _ in samples})
    solver_modes = {run for _, run in samples}
    for metric_index, (_, ylabel) in enumerate(METRICS):
        axis = axes[metric_index]
        for run, (label, color, linestyle, marker) in RUN_STYLES.items():
            if run not in solver_modes:
                continue
            averages, errors = summarize_solver_metric(samples, resolutions, run, metric_index)
            axis.errorbar(resolutions, averages, yerr=errors, label=label,
                          color=color, linestyle=linestyle, marker=marker, capsize=4)
        axis.set_xticks(resolutions)
        axis.tick_params(axis="x", labelrotation=45)
        axis.set_xlabel("Raster width (pixels)", fontsize=15, labelpad=12)
        axis.set_ylabel(ylabel, fontsize=15, labelpad=12)
        if metric_index < 2:
            axis.set_ylim(bottom=0)
    axes[2].yaxis.set_major_locator(MaxNLocator(integer=True))
    axes[0].legend(fontsize=12)


def plot_convergence(axis, trace_file_paths):
    """Plot CG residuals and mark the final smoothed residual for each solver.

    trace_file_paths must contain three Path objects for native solver logs
    in this order: explicit f64, low-memory f64, and low-memory mixed precision.

    Example:
        plot_convergence(axis, (
            Path("benchmark-output/chudleigh-explicit.log"),
            Path("benchmark-output/chudleigh-lowmem.log"),
            Path("benchmark-output/chudleigh-mixed.log"),
        ))
    """
    for trace_file_path, (run, tolerance) in zip(trace_file_paths, TRACE_MODES):
        label, color, linestyle, marker = RUN_STYLES[run]
        with trace_file_path.open() as trace:
            residuals, final_residual, converged = read_trace(trace)
        iterations = len(residuals) - 1
        print(f"{label}: {iterations} iterations, final relative residual {final_residual:.6e}, "
              f"tolerance {tolerance:.0e} {'met' if converged else 'missed'}")
        axis.semilogy(residuals, linestyle=linestyle, color=color, label=label,
                      marker=marker, markersize=9 if marker == "o" else 5,
                      markerfacecolor="none" if marker == "o" else color,
                      nonpositive="mask")
        axis.plot(iterations, final_residual, marker="o", linestyle="none",
                  markerfacecolor="none", color=color)
    axis.plot([], [], "ko", markerfacecolor="none", label="After final smoothing")
    axis.set_xlabel("CG iteration", fontsize=15, labelpad=12)
    axis.set_ylabel("Relative residual", fontsize=15, labelpad=12)
    axis.xaxis.set_major_locator(MaxNLocator(integer=True))
    axis.legend(fontsize=12)


def main():
    """Read the browser CSV and three trace files and save the combined figure."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("benchmark_csv", type=Path)
    parser.add_argument("explicit_trace", type=Path)
    parser.add_argument("low_memory_trace", type=Path)
    parser.add_argument("mixed_trace", type=Path)
    parser.add_argument("--output", type=Path, required=True, help="Path for the plot")
    args = parser.parse_args()

    fig, axes = plt.subplots(2, 2, figsize=(12.8, 9.6), layout="constrained", subplot_kw={"box_aspect": 0.7})
    time_axis, memory_axis, iterations_axis, convergence_axis = axes.flat
    
    plot_resolution_metrics(
        (time_axis, memory_axis, iterations_axis),
        load_benchmarks(args.benchmark_csv)
    )
    
    plot_convergence(
        convergence_axis,
        (args.explicit_trace, args.low_memory_trace, args.mixed_trace)
    )
    
    for panel_label, axis in zip(("a)", "b)", "c)", "d)"), axes.flat):
        axis.set_title(panel_label, loc="left", fontsize=15)
        axis.tick_params(labelsize=12)
        axis.grid(axis="y", alpha=0.3)
        
    args.output.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(args.output, dpi=120)
    print(f"Saved {args.output}")


if __name__ == "__main__":
    main()
