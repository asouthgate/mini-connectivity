use super::ascii::parse_asc;
use super::{open_raster_dataset, raster_error, read_raster_values, RasterResult};
use std::{num::NonZeroUsize, path::Path};

pub fn asc_to_png<P: AsRef<Path>, Q: AsRef<Path>>(asc_path: P, png_path: Q) {
    let grid = parse_asc(&asc_path);
    let n = grid.data.len();

    let mut min_val = f64::MAX;
    let mut max_val = f64::MIN;
    for &v in &grid.data {
        if v.is_finite() && v != grid.nodata {
            min_val = min_val.min(v);
            max_val = max_val.max(v);
        }
    }
    if max_val <= min_val {
        max_val = min_val + 1.0;
    }

    let scale = 255.0 / (max_val - min_val);
    let mut pixels = vec![0u8; n];
    for i in 0..n {
        let v = grid.data[i];
        if v.is_finite() && v != grid.nodata {
            let scaled = ((v - min_val) * scale).round() as u32;
            pixels[i] = scaled.min(255) as u8;
        }
    }

    let mut img = image::GrayImage::new(grid.ncols as u32, grid.nrows as u32);
    for row in 0..grid.nrows {
        for col in 0..grid.ncols {
            img.put_pixel(
                col as u32,
                row as u32,
                image::Luma([pixels[row * grid.ncols + col]]),
            );
        }
    }
    img.save(&png_path).unwrap();
    eprintln!("wrote {}", png_path.as_ref().display());
}

pub enum PngScale {
    Quantile(NonZeroUsize),
    Log1p,
}

pub const DEFAULT_PNG_QUANTILE_CLASSES: NonZeroUsize = NonZeroUsize::new(100).unwrap();

fn scale_quantiles(values: &mut [f64], classes: NonZeroUsize) {
    let mut sorted: Vec<f64> = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect();
    if sorted.is_empty() {
        return;
    }
    sorted.sort_unstable_by(f64::total_cmp);
    let classes = classes.get() as f64;
    for value in values.iter_mut().filter(|value| value.is_finite()) {
        if classes == 1.0 || sorted[0] == sorted[sorted.len() - 1] {
            *value = 0.5;
        } else {
            // Use the middle rank of tied cells so equal values get the same colour.
            let first = sorted.partition_point(|sample| sample < value);
            let end = sorted.partition_point(|sample| sample <= value);
            let rank = (first as f64 + (end - 1) as f64) / 2.0;
            let fraction = rank / (sorted.len() - 1) as f64;
            let class = (fraction * classes).floor().min(classes - 1.0);
            *value = class / (classes - 1.0);
        }
    }
}

fn scale_log1p(values: &mut [f64]) -> RasterResult<()> {
    let mut minimum = f64::INFINITY;
    let mut maximum = f64::NEG_INFINITY;
    for value in values.iter_mut() {
        if value.is_finite() && *value > -1.0 {
            *value = value.ln_1p();
            minimum = minimum.min(*value);
            maximum = maximum.max(*value);
        } else {
            *value = f64::NAN;
        }
    }
    if !minimum.is_finite() {
        return Err(raster_error("log1p requires finite raster values greater than -1").into());
    }
    for value in values.iter_mut().filter(|value| value.is_finite()) {
        *value = if maximum == minimum {
            0.5
        } else {
            (*value - minimum) / (maximum - minimum)
        };
    }
    Ok(())
}

fn colour_pixel(value: f64) -> image::Rgba<u8> {
    if !value.is_finite() {
        return image::Rgba([0, 0, 0, 0]);
    }
    // Jet colour scale, as used by the benchmark raster plots.
    let channel =
        |centre: f64| ((1.5 - (4.0 * value - centre).abs()).clamp(0.0, 1.0) * 255.0).round() as u8;
    image::Rgba([channel(3.0), channel(2.0), channel(1.0), 255])
}

pub fn write_raster_png(input: &Path, output: &Path, scale: PngScale) -> RasterResult<()> {
    let (dataset, driver) = open_raster_dataset(input)?;
    let (width, height) = dataset.raster_size();
    let width = u32::try_from(width)?;
    let height = u32::try_from(height)?;
    let mut values: Vec<f64> = read_raster_values(input, &dataset, driver)?;
    match scale {
        PngScale::Quantile(classes) => scale_quantiles(&mut values, classes),
        PngScale::Log1p => scale_log1p(&mut values)?,
    }
    let mut image = image::RgbaImage::new(width, height);
    for (pixel, value) in image.pixels_mut().zip(values) {
        *pixel = colour_pixel(value);
    }
    image
        .save_with_format(output, image::ImageFormat::Png)
        .map_err(|error| raster_error(format!("cannot write PNG {}: {error}", output.display())))?;
    Ok(())
}
