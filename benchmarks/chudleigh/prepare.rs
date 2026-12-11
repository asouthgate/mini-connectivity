use geojson::{FeatureCollection, GeoJson};
use mini_connectivity::pipeline::{self, ExecutionOptions, Grid, OutputLayer, PipelineData};
use mini_connectivity::raster::downsample_raster;
use mini_connectivity::raster::io::{parse_asc, write_raster, AscGrid, RasterGrid};
use mini_connectivity::raster::rasterize::{rasterize_values, GeoTransform};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const DATA_DIR: &str = "example/public/geodata";
const MODEL_PATH: &str = "example/chudleigh-model.json";
const OUTPUT_DIR: &str = "benchmarks/results/chudleigh";

fn build_resistance(base: &AscGrid, features: &FeatureCollection) -> Result<Vec<f64>, String> {
    let mut model: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(MODEL_PATH).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    // The original profiler uses the base resistance at its stored scale.
    let terrain_scale = model
        .pointer_mut("/nodes/terrain/parameters/scale")
        .ok_or("Chudleigh model has no terrain scale")?;
    *terrain_scale = 1.into();

    let grid = Grid {
        nrows: base.nrows,
        ncols: base.ncols,
        pixel_width: base.cellsize,
    };
    let transform = GeoTransform {
        xmin: base.xllcorner,
        ymax: base.ymax,
        cellsize: base.cellsize,
    };
    let mut inputs = std::collections::HashMap::from([(
        "base".to_owned(),
        PipelineData::raster(base.data.clone()),
    )]);
    for (layer, buffer) in [("roads", 3.0), ("rivers", 4.0), ("buildings", 0.0)] {
        let layer_features = features.features.iter().filter_map(|feature| {
            let properties = feature.properties.as_ref()?;
            if properties.get("layer")?.as_str()? != layer {
                return None;
            }
            let mut feature = feature.clone();
            feature.properties = Some(serde_json::Map::from_iter([("value".into(), 1.into())]));
            Some(feature)
        });
        let collection = GeoJson::from(layer_features.collect::<Vec<_>>());
        let mask = rasterize_values::<f64>(
            &collection.to_string(),
            grid.nrows,
            grid.ncols,
            &transform,
            buffer,
        )?;
        inputs.insert(layer.into(), PipelineData::raster(mask));
    }

    let options = ExecutionOptions {
        samples: 1,
        threads: 1,
        seed: 0,
        all_layers: false,
        statistics: false,
    };
    let mut resistance = None;
    pipeline::execute(&model.to_string(), inputs, grid, options, None, |result| {
        if result.layer == OutputLayer::Resistance {
            let Some(PipelineData::Raster(values)) = result.outputs.get("data") else {
                return Err("Chudleigh model did not return a resistance raster".into());
            };
            resistance = Some(values.to_vec());
        }
        Ok(())
    })?;
    resistance.ok_or_else(|| "Chudleigh model did not return a resistance raster".into())
}

fn downsample_grid(grid: &AscGrid, resolution: usize) -> AscGrid {
    let raster = downsample_raster(
        &grid.data,
        grid.nrows,
        grid.ncols,
        grid.nodata,
        resolution,
        resolution,
    );
    AscGrid {
        data: raster.data,
        nrows: raster.nrows,
        ncols: raster.ncols,
        xllcorner: grid.xllcorner,
        yllcorner: grid.yllcorner,
        ymax: grid.ymax,
        cellsize: grid.cellsize * grid.ncols as f64 / resolution as f64,
        nodata: grid.nodata,
    }
}

fn write_grid(path: impl AsRef<Path>, grid: &AscGrid, data: &[f64]) {
    let path = path.as_ref();
    let grid = RasterGrid {
        nrows: grid.nrows,
        ncols: grid.ncols,
        affine: [
            grid.xllcorner,
            grid.cellsize,
            0.0,
            grid.ymax,
            0.0,
            -grid.cellsize,
        ],
        crs: None,
    };
    write_raster(path, &grid, data)
        .unwrap_or_else(|error| panic!("could not write {}: {error}", path.display()));
}

fn write_resistance(output_dir: &Path, base: &AscGrid, features: &FeatureCollection) {
    let resistance = build_resistance(base, features)
        .unwrap_or_else(|error| panic!("could not prepare Chudleigh resistance: {error}"));
    write_grid(
        output_dir.join(format!("resistance_{}.asc", base.ncols)),
        base,
        &resistance,
    );
}

fn main() {
    let output_dir = env::var_os("CHUDLEIGH_OUTPUT_DIR")
        .map_or_else(|| PathBuf::from(OUTPUT_DIR), PathBuf::from);
    let geojson = fs::read_to_string(format!("{DATA_DIR}/all_features_2000.geojson"))
        .expect("could not read Chudleigh GeoJSON");
    let GeoJson::FeatureCollection(features) = geojson.parse().expect("invalid Chudleigh GeoJSON")
    else {
        panic!("expected a Chudleigh GeoJSON feature collection");
    };
    fs::create_dir_all(&output_dir).expect("could not create Chudleigh output directory");
    for layer in ["base_resistance", "source", "ground"] {
        let grid = parse_asc(format!("{DATA_DIR}/{layer}_2000.asc"));
        assert_eq!(
            (grid.nrows, grid.ncols, grid.data.len()),
            (2000, 2000, 4_000_000),
            "expected a complete 2000 x 2000 {layer} raster"
        );
        for resolution in [500, 1000] {
            let smaller = downsample_grid(&grid, resolution);
            write_grid(
                format!("{DATA_DIR}/{layer}_{resolution}.asc"),
                &smaller,
                &smaller.data,
            );
            if layer == "base_resistance" {
                write_resistance(&output_dir, &smaller, &features);
            }
        }
        if layer == "base_resistance" {
            write_resistance(&output_dir, &grid, &features);
        }
    }
    for resolution in [500, 1000] {
        fs::write(
            format!("{DATA_DIR}/all_features_{resolution}.geojson"),
            &geojson,
        )
        .expect("could not write Chudleigh vector features");
    }
}
