use super::{open_raster_dataset, raster_error, read_raster_values, RasterResult};
use crate::raster::scale::{scale_log1p, scale_quantiles};
use std::{num::NonZeroUsize, path::Path};

#[derive(Clone, Copy)]
pub enum PngScale {
    Quantile(NonZeroUsize),
    Log1p,
}

fn colour_pixel(value: f64) -> image::Rgba<u8> {
    if !value.is_finite() {
        return image::Rgba([0, 0, 0, 0]);
    }
    // Approximate the Jet palette with three piecewise-linear channels.
    let channel =
        |centre: f64| ((1.5 - (4.0 * value - centre).abs()).clamp(0.0, 1.0) * 255.0).round() as u8;
    image::Rgba([channel(3.0), channel(2.0), channel(1.0), 255])
}

fn refer_to_same_file(input: &Path, output: &Path) -> bool {
    if let (Ok(input_path), Ok(output_path)) = (input.canonicalize(), output.canonicalize()) {
        if input_path == output_path {
            return true;
        }
    }
    #[cfg(unix)]
    if let (Ok(input_file), Ok(output_file)) = (input.metadata(), output.metadata()) {
        use std::os::unix::fs::MetadataExt;
        return input_file.dev() == output_file.dev() && input_file.ino() == output_file.ino();
    }
    false
}

pub fn write_raster_png(input: &Path, output: &Path, scale: PngScale) -> RasterResult<()> {
    let (dataset, driver) = open_raster_dataset(input)?;
    if refer_to_same_file(input, output) {
        return Err(raster_error(format!(
            "PNG output {} refers to the input raster {}. Choose a different output file.",
            output.display(),
            input.display()
        ))
        .into());
    }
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
