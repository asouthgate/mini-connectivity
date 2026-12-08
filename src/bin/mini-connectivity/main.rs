mod arguments;
mod current;
mod pipeline;

use mini_connectivity::raster::io::{write_raster_png, PngScale};
use std::path::PathBuf;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

enum SubcommandArguments {
    Resistance(pipeline::PipelineArguments),
    Current(current::CurrentArguments),
    Full(pipeline::PipelineArguments),
    Png {
        input: PathBuf,
        output: PathBuf,
        scale: PngScale,
    },
}

fn main() {
    let arguments = std::env::args_os().collect();
    let subcommand_arguments = arguments::parse(arguments).unwrap_or_else(|error| error.exit());
    let result = match subcommand_arguments {
        SubcommandArguments::Resistance(arguments) | SubcommandArguments::Full(arguments) => {
            pipeline::execute(arguments)
        }
        SubcommandArguments::Current(arguments) => current::execute(arguments),
        SubcommandArguments::Png {
            input,
            output,
            scale,
        } => write_raster_png(&input, &output, scale),
    };
    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests;
