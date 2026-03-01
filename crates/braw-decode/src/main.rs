use anyhow::{Result, anyhow};
use braw_decode::{ColorFormat, Decoder, ffmpeg_args, resolution_scale_from_factor};
use clap::Parser;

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

    #[arg(short = 'c', long = "color-format", default_value = "rgba")]
    color_format: String,

    #[arg(short = 't', long = "threads", default_value_t = 4)]
    threads: u32,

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

fn parse_color_format(s: &str) -> Result<ColorFormat> {
    match s {
        "rgba" => Ok(ColorFormat::Rgba8),
        "bgra" => Ok(ColorFormat::Bgra8),
        "16il" => Ok(ColorFormat::Rgb16Interleaved),
        "16pl" => Ok(ColorFormat::Rgb16Planar),
        "f32s" => Ok(ColorFormat::RgbF32Interleaved),
        "f32p" => Ok(ColorFormat::RgbF32Planar),
        "f32a" => Ok(ColorFormat::BgraF32),
        _ => Err(anyhow!("invalid color format: {s}")),
    }
}

fn main() -> Result<()> {
    let args = Args::parse();

    let color_format = parse_color_format(&args.color_format)?;
    let scale = resolution_scale_from_factor(args.scale)?;

    let mut decoder = Decoder::open(&args.sdk, &args.file, args.threads)?;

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
            print!("-c:v libx264 -pix_fmt yuv420p -tag:v avc1 -movflags +faststart ");
            return Ok(());
        }
    }

    let writer: Box<dyn std::io::Write + Send> = Box::new(std::io::stdout());
    decoder.decode_to_writer(
        writer,
        color_format,
        scale,
        args.frame_in,
        frame_out,
        args.threads as usize,
        args.verbose,
    )?;

    Ok(())
}
