use anyhow::{Result, anyhow};
use braw_decode::{
    ColorFormat, DecodePipeline, Decoder, ffmpeg_args, resolution_scale_from_factor,
};
use clap::{Parser, ValueEnum};

/// FFmpeg arguments for QuickTime-compatible H.264 output.
const QUICKTIME_H264_FLAGS: &str =
    "-c:v libx264 -pix_fmt yuv420p -tag:v avc1 -movflags +faststart ";

/// Conservative fallback used if `available_parallelism()` is unavailable.
const FALLBACK_PARALLELISM: usize = 4;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CliPipeline {
    Cpu,
    Metal,
}

impl std::fmt::Display for CliPipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            CliPipeline::Cpu => "cpu",
            CliPipeline::Metal => "metal",
        };
        f.write_str(s)
    }
}

impl From<CliPipeline> for DecodePipeline {
    fn from(value: CliPipeline) -> Self {
        match value {
            CliPipeline::Cpu => DecodePipeline::Cpu,
            CliPipeline::Metal => DecodePipeline::Metal,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CliColorFormat {
    #[value(name = "rgba")]
    Rgba,
    #[value(name = "bgra")]
    Bgra,
    #[value(name = "16il")]
    Rgb16Interleaved,
    #[value(name = "16pl")]
    Rgb16Planar,
    #[value(name = "f32s")]
    RgbF32Interleaved,
    #[value(name = "f32p")]
    RgbF32Planar,
    #[value(name = "f32a")]
    BgraF32,
}

impl std::fmt::Display for CliColorFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            CliColorFormat::Rgba => "rgba",
            CliColorFormat::Bgra => "bgra",
            CliColorFormat::Rgb16Interleaved => "16il",
            CliColorFormat::Rgb16Planar => "16pl",
            CliColorFormat::RgbF32Interleaved => "f32s",
            CliColorFormat::RgbF32Planar => "f32p",
            CliColorFormat::BgraF32 => "f32a",
        };
        f.write_str(s)
    }
}

impl From<CliColorFormat> for ColorFormat {
    fn from(value: CliColorFormat) -> Self {
        match value {
            CliColorFormat::Rgba => ColorFormat::Rgba8,
            CliColorFormat::Bgra => ColorFormat::Bgra8,
            CliColorFormat::Rgb16Interleaved => ColorFormat::Rgb16Interleaved,
            CliColorFormat::Rgb16Planar => ColorFormat::Rgb16Planar,
            CliColorFormat::RgbF32Interleaved => ColorFormat::RgbF32Interleaved,
            CliColorFormat::RgbF32Planar => ColorFormat::RgbF32Planar,
            CliColorFormat::BgraF32 => ColorFormat::BgraF32,
        }
    }
}

#[derive(Parser, Debug)]
#[command(name = "braw-decode")]
struct Args {
    #[arg(short = 'n', long = "info")]
    info: bool,

    #[arg(short = 'v', long = "verbose")]
    verbose: bool,

    #[arg(short = 'f', long = "ff-format")]
    ff_format: bool,

    #[arg(long = "ff-quicktime")]
    ff_quicktime: bool,

    #[arg(long = "audio-wav")]
    audio_wav: bool,

    #[arg(short = 'c', long = "color-format", default_value_t = CliColorFormat::Rgba)]
    color_format: CliColorFormat,

    #[arg(short = 't', long = "threads", default_value_t = 0)]
    threads: u32,

    #[arg(long = "pipeline", default_value_t = CliPipeline::Cpu)]
    pipeline: CliPipeline,

    #[arg(short = 'i', long = "in", default_value_t = 0)]
    frame_in: u64,

    #[arg(short = 'o', long = "out", default_value_t = 0)]
    frame_out: u64,

    #[arg(short = 's', long = "scale", default_value_t = 1)]
    scale: u32,

    #[arg(
        long = "sdk",
        default_value = "sdk/blackmagic_raw_5_1/macos/Libraries/"
    )]
    sdk: String,

    #[arg(value_name = "FILE")]
    file: String,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let color_format: ColorFormat = args.color_format.into();
    let scale = resolution_scale_from_factor(args.scale)?;

    let pipeline: DecodePipeline = args.pipeline.into();

    let mut decoder = Decoder::open(&args.sdk, &args.file, args.threads, pipeline)?;

    let clip_info = decoder.clip_info().clone();

    let frame_out = if args.frame_out == 0 {
        clip_info.frame_count
    } else {
        args.frame_out
    };

    if args.frame_in >= frame_out {
        return Err(anyhow!("invalid frame range"));
    }

    if args.audio_wav {
        let writer: Box<dyn std::io::Write + Send> = Box::new(std::io::stdout());
        decoder.extract_audio_wav_to_writer(writer)?;
        return Ok(());
    }

    if args.info || args.ff_format || args.ff_quicktime {
        let (w, h) = decoder.probe_processed_dimensions(color_format, scale)?;

        if args.info {
            println!("Braw Decoder: Alpha");
            println!("File: {}", args.file);
            println!("Resolution: {}x{}", w, h);
            println!("Framerate: {}", clip_info.frame_rate);
            println!("Frame Count: {}", clip_info.frame_count);
            println!("Scale: {}", args.scale);
            return Ok(());
        }

        if args.ff_format {
            let s = ffmpeg_args(color_format, w, h, clip_info.frame_rate)?;
            print!("{s}");
            return Ok(());
        }

        if args.ff_quicktime {
            print!("{QUICKTIME_H264_FLAGS}");
            return Ok(());
        }
    }

    let writer: Box<dyn std::io::Write + Send> = Box::new(std::io::stdout());
    let max_in_flight = if args.threads == 0 {
        match std::thread::available_parallelism() {
            Ok(n) => n.get(),
            Err(_) => FALLBACK_PARALLELISM,
        }
    } else {
        usize::try_from(args.threads).map_err(|_| anyhow!("threads too large"))?
    };
    decoder.decode_to_writer(
        writer,
        color_format,
        scale,
        args.frame_in,
        frame_out,
        max_in_flight,
        args.verbose,
    )?;

    Ok(())
}
