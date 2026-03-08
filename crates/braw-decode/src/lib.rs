use anyhow::{Result, anyhow};
use blackmagic_raw_sys::{
    Callback, Clip, Codec, Factory, Frame, Job, ProcessedImage, ResolutionScale, ResourceFormat,
};
use std::ffi::c_void;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn box_err(e: &(dyn std::error::Error + 'static)) -> anyhow::Error {
    anyhow!(e.to_string())
}

fn write_wav_header(
    writer: &mut dyn Write,
    channels: u16,
    sample_rate: u32,
    byte_rate: u32,
    block_align: u16,
    bits_per_sample: u16,
    data_size: u32,
) -> Result<()> {
    let riff_chunk_size = 36u32
        .checked_add(data_size)
        .ok_or_else(|| anyhow!("invalid WAV RIFF chunk size"))?;

    writer
        .write_all(b"RIFF")
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&riff_chunk_size.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(b"WAVE")
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(b"fmt ")
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&16u32.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&1u16.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&channels.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&sample_rate.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&byte_rate.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&block_align.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&bits_per_sample.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(b"data")
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;
    writer
        .write_all(&data_size.to_le_bytes())
        .map_err(|e| anyhow!("failed writing WAV header: {e}"))?;

    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorFormat {
    Rgba8,
    Bgra8,
    Rgb16Interleaved,
    Rgb16Planar,
    RgbF32Interleaved,
    RgbF32Planar,
    BgraF32,
}

impl ColorFormat {
    #[must_use]
    pub fn to_resource_format(self) -> ResourceFormat {
        match self {
            ColorFormat::Rgba8 => ResourceFormat::FORMAT_RGBAU8,
            ColorFormat::Bgra8 => ResourceFormat::FORMAT_BGRAU8,
            ColorFormat::Rgb16Interleaved => ResourceFormat::FORMAT_RGBU16,
            ColorFormat::Rgb16Planar => ResourceFormat::FORMAT_RGBU16_PLANAR,
            ColorFormat::RgbF32Interleaved => ResourceFormat::FORMAT_RGBF32,
            ColorFormat::RgbF32Planar => ResourceFormat::FORMAT_RGBF32_PLANAR,
            ColorFormat::BgraF32 => ResourceFormat::FORMAT_BGRAF32,
        }
    }

    #[must_use]
    pub fn ffmpeg_pixel_format(self) -> Option<&'static str> {
        match self {
            ColorFormat::Rgba8 => Some("rgba"),
            ColorFormat::Bgra8 => Some("bgra"),
            ColorFormat::Rgb16Interleaved => Some("rgb48le"),
            ColorFormat::Rgb16Planar => Some("gbrp16le"),
            ColorFormat::RgbF32Interleaved | ColorFormat::RgbF32Planar | ColorFormat::BgraF32 => {
                None
            }
        }
    }

    #[must_use]
    pub fn needs_planar_channel_fix(self) -> bool {
        matches!(self, ColorFormat::Rgb16Planar)
    }
}

/// Converts a resolution scale factor into a `ResolutionScale`.
///
/// # Errors
/// Returns an error if `scale` is not one of `1`, `2`, `4`, `8`.
pub fn resolution_scale_from_factor(scale: u32) -> Result<ResolutionScale> {
    match scale {
        1 => Ok(ResolutionScale::FULL),
        2 => Ok(ResolutionScale::HALF),
        4 => Ok(ResolutionScale::QUARTER),
        8 => Ok(ResolutionScale::EIGHTH),
        _ => Err(anyhow!("invalid scale: {scale}")),
    }
}

#[must_use]
pub fn pixel_size_bytes(resource_format: ResourceFormat) -> usize {
    match resource_format.0 {
        x if x == ResourceFormat::FORMAT_RGBAU8.0 => 4,
        x if x == ResourceFormat::FORMAT_BGRAU8.0 => 4,
        x if x == ResourceFormat::FORMAT_RGBU16.0 => 6,
        x if x == ResourceFormat::FORMAT_RGBU16_PLANAR.0 => 6,
        x if x == ResourceFormat::FORMAT_RGBAU16.0 => 8,
        x if x == ResourceFormat::FORMAT_BGRAU16.0 => 8,
        x if x == ResourceFormat::FORMAT_RGBF32.0 => 12,
        x if x == ResourceFormat::FORMAT_RGBF32_PLANAR.0 => 12,
        x if x == ResourceFormat::FORMAT_BGRAF32.0 => 16,
        _ => 4,
    }
}

/// Returns the `FFmpeg` commandline arguments for piping raw frames.
///
/// # Errors
/// Returns an error if `FFmpeg` pixel format is unknown for `color_format`.
pub fn ffmpeg_args(
    color_format: ColorFormat,
    width: u32,
    height: u32,
    framerate: f32,
) -> Result<String> {
    let pix_fmt = color_format
        .ffmpeg_pixel_format()
        .ok_or_else(|| anyhow!("FFmpeg pixel format unknown for: {color_format:?}"))?;

    let mut s = format!(
        "-f rawvideo -pix_fmt {pix_fmt} -video_size {width}x{height} -framerate {framerate} -i pipe:0 "
    );

    if color_format.needs_planar_channel_fix() {
        s.push_str("-filter:v colorchannelmixer=0:1:0:0:0:0:1:0:1:0:0:0 ");
    }

    Ok(s)
}

#[derive(Clone, Debug)]
pub struct ClipInfo {
    pub frame_count: u64,
    pub frame_rate: f32,
    pub clip_width: u32,
    pub clip_height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodePipeline {
    Cpu,
    Metal,
}

pub struct Decoder {
    codec: Codec,
    clip: Clip,
    clip_info: ClipInfo,
    _metal_command_queue: Option<blackmagic_raw_sys::MetalCommandQueue>,
    pipeline: DecodePipeline,
}

impl Decoder {
    /// Opens a clip for decoding.
    ///
    /// # Errors
    /// Returns an error if the SDK factory/codec/clip cannot be created or the clip cannot be opened.
    pub fn open(
        sdk_path: &str,
        clip_path: &str,
        cpu_threads: u32,
        pipeline: DecodePipeline,
    ) -> Result<Self> {
        let factory = Factory::new_from_path(sdk_path).map_err(|e| box_err(&*e))?;
        let mut codec = factory.create_codec()?;

        let mut metal_command_queue = None;

        // NOTE: The SDK reads configuration properties on first OpenClip().
        // Any configuration that must take effect for the clip must be set before opening it.
        {
            let mut config = codec
                .get_configuration()
                .map_err(|e| anyhow!(e.to_string()))?;

            if cpu_threads != 0 {
                config
                    .set_cpu_threads(cpu_threads)
                    .map_err(|e| anyhow!(e.to_string()))?;
            }

            let pipeline = match pipeline {
                DecodePipeline::Cpu => (blackmagic_raw_sys::Pipeline::CPU, std::ptr::null_mut()),
                DecodePipeline::Metal => {
                    if !cfg!(feature = "metal") {
                        return Err(anyhow!(
                            "metal pipeline support is disabled; rebuild with -F braw-decode/metal"
                        ));
                    }
                    if !cfg!(target_os = "macos") {
                        return Err(anyhow!("metal pipeline is only available on macOS"));
                    }

                    let queue = blackmagic_raw_sys::MetalCommandQueue::create()
                        .ok_or_else(|| anyhow!("unable to create Metal command queue"))?;
                    let ptr = queue.as_ptr();
                    metal_command_queue = Some(queue);
                    (blackmagic_raw_sys::Pipeline::METAL, ptr)
                }
            };

            let supported = config
                .is_pipeline_supported(pipeline.0)
                .map_err(|e| anyhow!(e.to_string()))?;
            if !supported {
                return Err(anyhow!("pipeline not supported by installed SDK/hardware"));
            }

            config
                .set_pipeline_with_context_and_command_queue(
                    pipeline.0,
                    std::ptr::null_mut(),
                    pipeline.1,
                )
                .map_err(|e| anyhow!(e.to_string()))?;

            // SDK guide section 4.3: pipelines can be prepared asynchronously to avoid
            // first-use stalls (e.g. GPU kernel compilation). Keep this best-effort so
            // decode behavior remains unchanged if preparation is unavailable.
            drop(config);
            if pipeline.0 == blackmagic_raw_sys::Pipeline::METAL {
                let _ = codec.prepare_pipeline(pipeline.0, std::ptr::null_mut(), pipeline.1);
            }
        }

        let mut clip = codec.open_clip(clip_path).map_err(|e| box_err(&*e))?;

        let clip_width = clip.get_width()?;
        let clip_height = clip.get_height()?;
        let frame_rate = clip.get_frame_rate()?;
        let frame_count = clip.get_frame_count()?;

        Ok(Self {
            codec,
            clip,
            clip_info: ClipInfo {
                frame_count,
                frame_rate,
                clip_width,
                clip_height,
            },
            _metal_command_queue: metal_command_queue,
            pipeline,
        })
    }

    #[must_use]
    pub fn clip_info(&self) -> &ClipInfo {
        &self.clip_info
    }

    pub fn extract_audio_wav_to_writer(&mut self, mut writer: Box<dyn Write + Send>) -> Result<()> {
        let mut audio = self
            .clip
            .get_audio()
            .map_err(|e| anyhow!(e.to_string()))?
            .ok_or_else(|| anyhow!("clip has no embedded audio"))?;

        let _format = audio.get_format().map_err(|e| anyhow!(e.to_string()))?;
        let bit_depth = audio.get_bit_depth().map_err(|e| anyhow!(e.to_string()))?;
        let channel_count = audio
            .get_channel_count()
            .map_err(|e| anyhow!(e.to_string()))?;
        let sample_rate = audio
            .get_sample_rate()
            .map_err(|e| anyhow!(e.to_string()))?;
        let sample_count = audio
            .get_sample_count()
            .map_err(|e| anyhow!(e.to_string()))?;

        if bit_depth == 0 || bit_depth % 8 != 0 {
            return Err(anyhow!("unsupported audio bit depth: {bit_depth}"));
        }

        let channels: u16 = channel_count
            .try_into()
            .map_err(|_| anyhow!("channel count too large: {channel_count}"))?;
        let bits_per_sample: u16 = bit_depth
            .try_into()
            .map_err(|_| anyhow!("bit depth too large: {bit_depth}"))?;
        let bytes_per_sample: u16 = bits_per_sample / 8;
        let block_align: u16 = channels
            .checked_mul(bytes_per_sample)
            .ok_or_else(|| anyhow!("invalid audio block align"))?;
        let byte_rate: u32 = sample_rate
            .checked_mul(u32::from(block_align))
            .ok_or_else(|| anyhow!("invalid audio byte rate"))?;
        let data_size: u64 = sample_count
            .checked_mul(u64::from(block_align))
            .ok_or_else(|| anyhow!("invalid audio data size"))?;

        let data_size_u32: u32 = data_size
            .try_into()
            .map_err(|_| anyhow!("audio too large for WAV container"))?;

        write_wav_header(
            &mut writer,
            channels,
            sample_rate,
            byte_rate,
            block_align,
            bits_per_sample,
            data_size_u32,
        )?;

        let mut sample_frame_index: i64 = 0;
        let mut remaining: u64 = sample_count;
        let frames_per_chunk: u32 = 4096;
        let mut buf = vec![0u8; frames_per_chunk as usize * block_align as usize];

        while remaining != 0 {
            let max_frames: u32 = u32::try_from(remaining.min(u64::from(frames_per_chunk)))
                .map_err(|_| anyhow!("invalid remaining audio frame count"))?;
            let want_bytes = max_frames as usize * block_align as usize;

            let (samples_read, bytes_read) = audio
                .get_samples(sample_frame_index, &mut buf[..want_bytes], max_frames)
                .map_err(|e| anyhow!(e.to_string()))?;

            if samples_read == 0 || bytes_read == 0 {
                return Err(anyhow!("failed to read audio samples from clip"));
            }

            match writer.write_all(&buf[..bytes_read as usize]) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                    return Ok(());
                }
                Err(e) => {
                    return Err(anyhow!("failed writing audio WAV data: {e}"));
                }
            }

            sample_frame_index = sample_frame_index
                .checked_add(i64::from(samples_read))
                .ok_or_else(|| anyhow!("audio sample index overflow"))?;
            remaining = remaining
                .checked_sub(u64::from(samples_read))
                .ok_or_else(|| anyhow!("audio sample count underflow"))?;
        }

        Ok(())
    }

    /// Probes the processed output dimensions for a single frame.
    ///
    /// # Errors
    /// Returns an error if jobs cannot be created/submitted or if the callback fails to report dimensions.
    pub fn probe_processed_dimensions(
        &mut self,
        color_format: ColorFormat,
        scale: ResolutionScale,
    ) -> Result<(u32, u32)> {
        let state = Arc::new(DecodeState {
            verbose: false,
            in_flight: AtomicUsize::new(0),
            max_in_flight: 1,
            info_pass: AtomicBool::new(true),
            done: AtomicBool::new(false),
            color_format,
            scale,
            processed_width: Mutex::new(None),
            error: Mutex::new(None),
            output: None,
            resource_manager: None,
            scratch: Mutex::new(Vec::new()),
        });

        let callback = FrameProcessor {
            state: state.clone(),
        };
        let mut callback_err: Option<anyhow::Error> = None;

        self.codec
            .with_callback(callback, |codec| {
                let frame_index = 0u64;
                let mut read_job = match self.clip.create_job_read_frame(frame_index) {
                    Ok(j) => j,
                    Err(e) => {
                        callback_err = Some(e.into());
                        return;
                    }
                };
                let ud = Box::new(JobUserData {
                    state: state.clone(),
                    frame_index,
                });
                let ud_ptr = Box::into_raw(ud);
                unsafe {
                    if let Err(e) = read_job.set_user_data(ud_ptr.cast::<c_void>()) {
                        drop(Box::from_raw(ud_ptr));
                        callback_err = Some(e.into());
                        return;
                    }
                }

                match read_job.submit() {
                    Ok(()) => {
                        state.in_flight.fetch_add(1, Ordering::AcqRel);
                        std::mem::forget(read_job);
                    }
                    Err(e) => unsafe {
                        drop(Box::from_raw(ud_ptr));
                        callback_err = Some(e.into());
                    },
                }

                if let Err(e) = codec.flush_jobs() {
                    callback_err = Some(e.into());
                }
            })
            .map_err(|e| box_err(&*e))?;

        if let Some(e) = callback_err {
            return Err(e);
        }

        let dims = state
            .processed_width
            .lock()
            .map_err(|_| anyhow!("processed_width mutex poisoned"))?
            .ok_or_else(|| anyhow!("failed to probe frame dimensions"))?;
        Ok(dims)
    }

    /// Decodes a frame range and writes the raw pixel data to `writer`.
    ///
    /// # Errors
    /// Returns an error if job creation/submission fails, if writing fails (except `BrokenPipe`),
    /// or if `flush_jobs` fails.
    #[allow(
        clippy::too_many_arguments,
        reason = "public API; changing signature would be a breaking change"
    )]
    pub fn decode_to_writer(
        &mut self,
        writer: Box<dyn Write + Send>,
        color_format: ColorFormat,
        scale: ResolutionScale,
        frame_in: u64,
        frame_out: u64,
        max_in_flight: usize,
        verbose: bool,
    ) -> Result<()> {
        let resource_manager = if self.pipeline == DecodePipeline::Metal {
            let mut config_ex = self
                .codec
                .get_configuration_ex()
                .map_err(|e| anyhow!(e.to_string()))?;
            let manager = config_ex
                .get_resource_manager()
                .map_err(|e| anyhow!(e.to_string()))?;
            Some(Mutex::new(manager))
        } else {
            None
        };

        let state = Arc::new(DecodeState {
            verbose,
            in_flight: AtomicUsize::new(0),
            max_in_flight: max_in_flight.max(1),
            info_pass: AtomicBool::new(false),
            done: AtomicBool::new(false),
            color_format,
            scale,
            processed_width: Mutex::new(None),
            error: Mutex::new(None),
            output: Some(Mutex::new(writer)),
            resource_manager,
            scratch: Mutex::new(Vec::new()),
        });

        let callback = FrameProcessor {
            state: state.clone(),
        };
        let mut callback_err: Option<anyhow::Error> = None;

        self.codec
            .with_callback(callback, |codec| {
                let mut frame_index = frame_in;
                while frame_index < frame_out {
                    if state.done.load(Ordering::Acquire) {
                        break;
                    }
                    while state.in_flight.load(Ordering::Acquire) >= state.max_in_flight {
                        if state.done.load(Ordering::Acquire) {
                            break;
                        }
                        std::thread::sleep(Duration::from_micros(50));
                    }

                    if state.done.load(Ordering::Acquire) {
                        break;
                    }

                    let Ok(mut read_job) = self.clip.create_job_read_frame(frame_index) else {
                        break;
                    };

                    let ud = Box::new(JobUserData {
                        state: state.clone(),
                        frame_index,
                    });

                    let ud_ptr = Box::into_raw(ud);
                    unsafe {
                        if let Err(e) = read_job.set_user_data(ud_ptr.cast::<c_void>()) {
                            drop(Box::from_raw(ud_ptr));
                            callback_err = Some(e.into());
                            break;
                        }
                    }

                    match read_job.submit() {
                        Ok(()) => {
                            state.in_flight.fetch_add(1, Ordering::AcqRel);
                            std::mem::forget(read_job);
                        }
                        Err(e) => unsafe {
                            drop(Box::from_raw(ud_ptr));
                            callback_err = Some(e.into());
                        },
                    }
                    frame_index += 1;
                }

                while state.in_flight.load(Ordering::Acquire) != 0 {
                    std::thread::sleep(Duration::from_micros(50));
                }

                if let Err(e) = codec.flush_jobs() {
                    callback_err = Some(e.into());
                }
            })
            .map_err(|e| box_err(&*e))?;

        if let Some(e) = callback_err {
            return Err(e);
        }

        if let Some(e) = state
            .error
            .lock()
            .map_err(|_| anyhow!("error mutex poisoned"))?
            .take()
        {
            return Err(e);
        }

        Ok(())
    }
}

struct DecodeState {
    verbose: bool,
    in_flight: AtomicUsize,
    max_in_flight: usize,
    info_pass: AtomicBool,
    done: AtomicBool,
    color_format: ColorFormat,
    scale: ResolutionScale,
    processed_width: Mutex<Option<(u32, u32)>>,
    error: Mutex<Option<anyhow::Error>>,
    output: Option<Mutex<Box<dyn Write + Send>>>,
    resource_manager: Option<Mutex<blackmagic_raw_sys::ResourceManager>>,
    scratch: Mutex<Vec<u8>>,
}

struct JobUserData {
    state: Arc<DecodeState>,
    frame_index: u64,
}

struct FrameProcessor {
    state: Arc<DecodeState>,
}

impl FrameProcessor {
    unsafe fn get_user_data(job: &mut Job) -> Option<*mut JobUserData> {
        match unsafe { job.get_user_data() } {
            Ok(ptr) if !ptr.is_null() => Some(ptr.cast::<JobUserData>()),
            _ => None,
        }
    }

    fn finish_frame(state: &DecodeState) {
        state.in_flight.fetch_sub(1, Ordering::AcqRel);
    }

    fn write_output_bytes(state: &DecodeState, bytes: &[u8]) -> Result<()> {
        if let Some(out) = state.output.as_ref() {
            let mut out = out.lock().map_err(|_| anyhow!("output mutex poisoned"))?;
            match out.write_all(bytes) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                    state.done.store(true, Ordering::Release);
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    fn write_packed_image_from_ptr(
        state: &DecodeState,
        src: *const u8,
        resource_size: usize,
        width: u32,
        height: u32,
        pixel_size: usize,
    ) -> Result<()> {
        let packed_row_bytes = (width as usize)
            .checked_mul(pixel_size)
            .ok_or_else(|| anyhow!("image row size overflow"))?;
        let expected = packed_row_bytes
            .checked_mul(height as usize)
            .ok_or_else(|| anyhow!("image size overflow"))?;

        if resource_size < expected {
            return Err(anyhow!(
                "processed image buffer too small: got {resource_size} bytes, need at least {expected}"
            ));
        }

        if resource_size == expected {
            let bytes = unsafe { std::slice::from_raw_parts(src, expected) };
            return Self::write_output_bytes(state, bytes);
        }

        let height_usize = height as usize;
        if height_usize == 0 {
            return Ok(());
        }

        // Some SDK backends (notably GPU pipelines) may allocate a buffer that has:
        // - per-row padding (row stride > packed row bytes), and
        // - *tail padding* at the end of the buffer for alignment.
        //
        // In that case `resource_size` is not necessarily divisible by `height`, but the
        // first `row_stride * height` bytes still contain the image.
        let required_min_row_stride = packed_row_bytes;
        let mut row_stride: Option<usize> = None;

        // Try common alignment sizes for row bytes.
        for alignment in [16usize, 32, 64, 128, 256, 512, 1024, 2048, 4096] {
            let candidate = required_min_row_stride.div_ceil(alignment) * alignment;
            if candidate
                .checked_mul(height_usize)
                .is_some_and(|need| need <= resource_size)
            {
                row_stride = Some(candidate);
                break;
            }
        }

        // Fallback: assume tail padding only, estimate row stride by ceiling division.
        // This may be wrong for some layouts, but it is better than hard-failing.
        let row_stride = row_stride.unwrap_or_else(|| resource_size.div_ceil(height_usize));
        if row_stride < packed_row_bytes {
            return Err(anyhow!(
                "processed image row-stride too small: stride={row_stride}, packed_row_bytes={packed_row_bytes}"
            ));
        }

        let mut scratch = state
            .scratch
            .lock()
            .map_err(|_| anyhow!("scratch mutex poisoned"))?;
        scratch.resize(expected, 0);

        for row in 0..height_usize {
            let src_row = unsafe { src.add(row * row_stride) };
            let dst_row = unsafe { scratch.as_mut_ptr().add(row * packed_row_bytes) };
            unsafe {
                std::ptr::copy_nonoverlapping(src_row, dst_row, packed_row_bytes);
            }
        }

        Self::write_output_bytes(state, &scratch[..expected])
    }

    fn write_image(state: &DecodeState, img: &mut ProcessedImage) -> Result<()> {
        if state.info_pass.load(Ordering::Acquire) {
            let w = img.get_width()?;
            let h = img.get_height()?;
            *state
                .processed_width
                .lock()
                .map_err(|_| anyhow!("processed_width mutex poisoned"))? = Some((w, h));
            return Ok(());
        }

        let w = img.get_width()?;
        let h = img.get_height()?;
        let fmt = img.get_resource_format()?;
        let pixel_size = pixel_size_bytes(fmt);
        let resource_size_u32 = img
            .get_resource_size_bytes()
            .map_err(|e| anyhow!(e.to_string()))?;
        let resource_size: usize = resource_size_u32
            .try_into()
            .map_err(|_| anyhow!("processed image size does not fit usize"))?;

        let (context, command_queue) = img
            .get_resource_context_and_command_queue()
            .map_err(|e| anyhow!(e.to_string()))?;

        if !command_queue.is_null() {
            let Some(manager) = state.resource_manager.as_ref() else {
                return Err(anyhow!(
                    "processed image is GPU-backed but no resource manager is available"
                ));
            };

            let resource_type = img
                .get_resource_type()
                .map_err(|e| anyhow!(e.to_string()))?;
            let resource = img.get_resource_ptr().map_err(|e| anyhow!(e.to_string()))?;
            let mut manager = manager
                .lock()
                .map_err(|_| anyhow!("resource_manager mutex poisoned"))?;
            let host_ptr = manager
                .get_resource_host_pointer(context, command_queue, resource, resource_type)
                .map_err(|e| anyhow!(e.to_string()))?;

            if !host_ptr.is_null() {
                Self::write_packed_image_from_ptr(
                    state,
                    host_ptr.cast::<u8>(),
                    resource_size,
                    w,
                    h,
                    pixel_size,
                )?;
            } else {
                let staging_resource_type =
                    blackmagic_raw_sys::_BlackmagicRawResourceType_blackmagicRawResourceTypeBufferMetal;
                let staging_usage =
                    blackmagic_raw_sys::_BlackmagicRawResourceUsage_blackmagicRawResourceUsageReadCPUWriteGPU;

                let mut staging_resource: *mut c_void = std::ptr::null_mut();

                let op_result: Result<()> = (|| {
                    staging_resource = manager
                        .create_resource(
                            context,
                            command_queue,
                            resource_size_u32,
                            staging_resource_type,
                            staging_usage,
                        )
                        .map_err(|e| anyhow!(e.to_string()))?;

                    manager
                        .copy_resource(
                            context,
                            command_queue,
                            resource,
                            resource_type,
                            staging_resource,
                            staging_resource_type,
                            resource_size_u32,
                            false,
                        )
                        .map_err(|e| anyhow!(e.to_string()))?;

                    let host_ptr = manager
                        .get_resource_host_pointer(
                            context,
                            command_queue,
                            staging_resource,
                            staging_resource_type,
                        )
                        .map_err(|e| anyhow!(e.to_string()))?;
                    if host_ptr.is_null() {
                        return Err(anyhow!(
                            "failed to map Metal resource to host pointer (readback)"
                        ));
                    }

                    Self::write_packed_image_from_ptr(
                        state,
                        host_ptr.cast::<u8>(),
                        resource_size,
                        w,
                        h,
                        pixel_size,
                    )?;
                    Ok(())
                })();

                // Always attempt to release the staging resource, even if mapping/copy fails.
                if !staging_resource.is_null() {
                    let _ = manager.release_resource(
                        context,
                        command_queue,
                        staging_resource,
                        staging_resource_type,
                    );
                }

                op_result?;
            }
        } else {
            let resource = img.get_resource().map_err(|e| anyhow!(e.to_string()))?;
            Self::write_packed_image_from_ptr(
                state,
                resource.as_ptr(),
                resource.len(),
                w,
                h,
                pixel_size,
            )?;
        }

        Ok(())
    }
}

impl Callback for FrameProcessor {
    fn read_complete(
        &mut self,
        mut job: Job,
        result: std::result::Result<Frame, blackmagic_raw_sys::Error>,
    ) {
        let state = self.state.clone();
        let ud_ptr = unsafe { Self::get_user_data(&mut job) };

        if let Some(ud_ptr) = ud_ptr {
            unsafe {
                let _ = (*ud_ptr).frame_index;
                let _ = Arc::as_ptr(&(*ud_ptr).state);
            }
        }

        let Ok(mut frame) = result else {
            if ud_ptr.is_some() {
                Self::finish_frame(&state);
            }
            return;
        };

        if let Err(e) = frame.set_resource_format(state.color_format.to_resource_format()) {
            let _ = state.error.lock().map(|mut err| {
                if err.is_none() {
                    *err = Some(e.into());
                }
            });
            state.done.store(true, Ordering::Release);
            Self::finish_frame(&state);
            return;
        }

        if let Err(e) = frame.set_resolution_scale(state.scale) {
            let _ = state.error.lock().map(|mut err| {
                if err.is_none() {
                    *err = Some(e.into());
                }
            });
            state.done.store(true, Ordering::Release);
            Self::finish_frame(&state);
            return;
        }

        let Ok(mut decode_job) = frame.create_job_decode_and_process_frame(None, None) else {
            Self::finish_frame(&state);
            return;
        };

        if let Some(ud_ptr) = ud_ptr {
            unsafe {
                let _ = decode_job.set_user_data(ud_ptr.cast::<c_void>());
            }
        }

        if decode_job.submit().is_err() {
            if let Some(ud_ptr) = ud_ptr {
                unsafe {
                    drop(Box::from_raw(ud_ptr));
                }
            }
            Self::finish_frame(&state);
        } else {
            std::mem::forget(decode_job);
        }
    }

    fn process_complete(
        &mut self,
        mut job: Job,
        result: std::result::Result<ProcessedImage, blackmagic_raw_sys::Error>,
    ) {
        let ud_ptr = unsafe { Self::get_user_data(&mut job) };
        let state = self.state.clone();

        if state.verbose {
            let in_flight = state.in_flight.load(Ordering::Acquire);
            eprint!("\rBRAW threads [{in_flight}] ");
        }

        if let Ok(mut img) = result {
            if let Err(e) = Self::write_image(&state, &mut img) {
                let _ = state.error.lock().map(|mut err| {
                    if err.is_none() {
                        *err = Some(e);
                    }
                });
                state.done.store(true, Ordering::Release);
            }
        } else if let Err(e) = result {
            let _ = state.error.lock().map(|mut err| {
                if err.is_none() {
                    *err = Some(e.into());
                }
            });
            state.done.store(true, Ordering::Release);
        }

        if let Some(ud_ptr) = ud_ptr {
            unsafe {
                drop(Box::from_raw(ud_ptr));
            }
        }

        Self::finish_frame(&state);

        if state.info_pass.load(Ordering::Acquire) {
            state.done.store(true, Ordering::Release);
        }
    }
}
