use super::ascii::parse_asc;
use super::{open_raster_dataset, raster_error, read_raster_values, RasterResult};
use crate::raster::scale::{scale_log1p, scale_quantiles};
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

fn colour_pixel(value: f64) -> image::Rgba<u8> {
    if !value.is_finite() {
        return image::Rgba([0, 0, 0, 0]);
    }
    // Approximate the Jet palette with three piecewise-linear channels.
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
