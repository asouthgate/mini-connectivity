use super::Result;
use mini_connectivity::{pipeline::ExecutionOptions, raster::io::PngScale};
use std::{
    collections::HashMap,
    io::{self, Write},
    path::PathBuf,
};

pub(super) struct PipelineArguments {
    pub pipeline_json: String,
    pub input_paths: HashMap<String, PathBuf>,
    pub output_directory: PathBuf,
    pub execution_options: ExecutionOptions,
    pub save_samples: bool,
    pub png_scale: Option<PngScale>,
    pub current_source_path: Option<PathBuf>,
    pub current_ground_path: Option<PathBuf>,
    pub verbose: bool,
}

pub(super) fn execute(arguments: PipelineArguments) -> Result<()> {
    if arguments.verbose {
        eprintln!("Evaluating pipeline");
    }
    let mut sample_progress_displayed = false;
    let execution_result = mini_connectivity::pipeline::files::execute_pipeline_from_files_with_png(
        &arguments.pipeline_json,
        &arguments.input_paths,
        &arguments.output_directory,
        arguments.execution_options,
        arguments.save_samples,
        arguments.current_source_path.as_deref(),
        arguments.current_ground_path.as_deref(),
        arguments.verbose,
        arguments.png_scale,
        |completed_samples| {
            if arguments.execution_options.samples > 1 {
                let mut stderr = io::stderr().lock();
                if arguments.verbose {
                    writeln!(
                        stderr,
                        "Completed sample {completed_samples}/{}",
                        arguments.execution_options.samples
                    )?;
                    return Ok(());
                }
                write!(
                    stderr,
                    "\rCompleted sample {completed_samples}/{}",
                    arguments.execution_options.samples
                )?;
                sample_progress_displayed = true;
                stderr.flush()?;
            }
            Ok(())
        },
    );
    if sample_progress_displayed {
        eprintln!();
    }
    let warnings = execution_result?;
    for warning in warnings {
        eprintln!("Warning: {warning}");
    }
    Ok(())
}
