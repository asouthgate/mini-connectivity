use std::{io, num::NonZeroUsize};

pub(super) fn scale_quantiles(values: &mut [f64], classes: NonZeroUsize) {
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

pub(super) fn scale_log1p(values: &mut [f64]) -> io::Result<()> {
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
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "log1p requires finite raster values greater than -1",
        ));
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
