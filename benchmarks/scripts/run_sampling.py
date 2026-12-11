"""Generate native current maps for 100 sampled light-resistance settings."""

import argparse
import os
from pathlib import Path


def main():
    """Run the sampling CLI with the point-lights model and raster inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output_directory", type=Path)
    args = parser.parse_args()
    output = args.output_directory
    if output.exists():
        parser.error(f"Output already exists: {output}")

    repository = Path(__file__).resolve().parent.parent.parent
    scenario = repository / "benchmarks/scenarios/point_lights"
    inputs = scenario / "sampling-inputs"
    cli = repository / "bin/mini-connectivity"

    print("Running sampling benchmark with the following parameters:")
    print(f"  Scenario directory: {scenario}")
    print(f"  Inputs directory: {inputs}")
    print(f"  Output directory: {output}", flush=True)

    os.execv(cli, [
        cli, "full", "--model", scenario / "sampling-model.json",
        "--fixed", inputs / "fixed.tif", "--light", inputs / "light.tif",
        "--source", inputs / "source.tif", "--ground", inputs / "ground.tif",
        "--samples", "100", "--threads", "16", "--seed", "0",
        "--save-samples", "--output-dir", output, "-v",
    ])


if __name__ == "__main__":
    main()
