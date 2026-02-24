use anyhow::{anyhow, Result};
use blackmagic_raw_sys::{Callback, Clip, Codec, Factory, Frame, Job, ProcessedImage, ResolutionScale, ResourceFormat};
use std::ffi::c_void;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn box_err(e: &(dyn std::error::Error + 'static)) -> anyhow::Error {
    anyhow!(e.to_string())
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
            ColorFormat::RgbF32Interleaved | ColorFormat::RgbF32Planar | ColorFormat::BgraF32 => None,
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
pub fn ffmpeg_args(color_format: ColorFormat, width: u32, height: u32, framerate: f32) -> Result<String> {
    let pix_fmt = color_format
        .ffmpeg_pixel_format()
        .ok_or_else(|| anyhow!("FFmpeg pixel format unknown for: {color_format:?}"))?;

    let mut s = format!(
        "-f rawvideo -pixel_format {pix_fmt} -s {width}x{height} -r {framerate} -i pipe:0 "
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

pub struct Decoder {
    codec: Codec,
    clip: Clip,
    clip_info: ClipInfo,
}

impl Decoder {
    /// Opens a clip for decoding.
    ///
    /// # Errors
    /// Returns an error if the SDK factory/codec/clip cannot be created or the clip cannot be opened.
    pub fn open(sdk_path: &str, clip_path: &str, cpu_threads: u32) -> Result<Self> {
        let factory = Factory::new_from_path(sdk_path).map_err(|e| box_err(&*e))?;
        let mut codec = factory.create_codec()?;

        if cpu_threads != 0 {
            let mut config = codec.get_configuration()?;
            config.set_cpu_threads(cpu_threads)?;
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
        })
    }

    #[must_use]
    pub fn clip_info(&self) -> &ClipInfo {
        &self.clip_info
    }

    /// Probes the processed output dimensions for a single frame.
    ///
    /// # Errors
    /// Returns an error if jobs cannot be created/submitted or if the callback fails to report dimensions.
    pub fn probe_processed_dimensions(&mut self, color_format: ColorFormat, scale: ResolutionScale) -> Result<(u32, u32)> {
        let state = Arc::new(DecodeState {
            verbose: false,
            in_flight: AtomicUsize::new(0),
            max_in_flight: 1,
            info_pass: AtomicBool::new(true),
            done: AtomicBool::new(false),
            color_format,
            scale,
            processed_width: Mutex::new(None),
            output: None,
        });

        let callback = FrameProcessor { state: state.clone() };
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
    #[allow(clippy::too_many_arguments, reason = "public API; changing signature would be a breaking change")]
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
        let state = Arc::new(DecodeState {
            verbose,
            in_flight: AtomicUsize::new(0),
            max_in_flight: max_in_flight.max(1),
            info_pass: AtomicBool::new(false),
            done: AtomicBool::new(false),
            color_format,
            scale,
            processed_width: Mutex::new(None),
            output: Some(Mutex::new(writer)),
        });

        let callback = FrameProcessor { state: state.clone() };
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
    output: Option<Mutex<Box<dyn Write + Send>>>,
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
        let expected = (w as usize)
            .checked_mul(h as usize)
            .and_then(|v| v.checked_mul(pixel_size))
            .ok_or_else(|| anyhow!("image size overflow"))?;

        let resource = img.get_resource()?;
        if resource.len() < expected {
            return Err(anyhow!("processed image buffer too small"));
        }

        if let Some(out) = state.output.as_ref() {
            let mut out = out.lock().map_err(|_| anyhow!("output mutex poisoned"))?;
            match out.write_all(&resource[..expected]) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                    state.done.store(true, Ordering::Release);
                }
                Err(e) => return Err(e.into()),
            }
        }

        Ok(())
    }
}

impl Callback for FrameProcessor {
    fn read_complete(&mut self, mut job: Job, result: std::result::Result<Frame, blackmagic_raw_sys::Error>) {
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

        if frame.set_resource_format(state.color_format.to_resource_format()).is_err() {
            Self::finish_frame(&state);
            return;
        }

        if frame.set_resolution_scale(state.scale).is_err() {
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
            let _ = Self::write_image(&state, &mut img);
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
