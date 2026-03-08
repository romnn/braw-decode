#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types)]
#![allow(
    clippy::unreadable_literal,
    reason = "bindgen-generated constants in bindings.rs"
)]
#![allow(
    clippy::pub_underscore_fields,
    reason = "bindgen-generated COM base fields in bindings.rs"
)]
include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

#[macro_use]
extern crate simple_error;

use std::ffi::{CStr, CString, c_void};
use std::fmt;
use std::os::raw::{c_char, c_float};

#[derive(Debug)]
pub struct Error {
    pub result: HRESULT,
}

pub struct ConfigurationEx {
    implementation: *mut IBlackmagicRawConfigurationEx,
}

unsafe impl Send for ConfigurationEx {}

impl Drop for ConfigurationEx {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl ConfigurationEx {
    pub fn get_resource_manager(&mut self) -> Result<ResourceManager, Error> {
        unsafe {
            let mut out: *mut IBlackmagicRawResourceManager = std::ptr::null_mut();
            void_result(blackmagic_raw_configuration_ex_get_resource_manager(
                self.implementation,
                &raw mut out,
            ))?;
            Ok(ResourceManager {
                implementation: out,
            })
        }
    }
}

pub struct ResourceManager {
    implementation: *mut IBlackmagicRawResourceManager,
}

unsafe impl Send for ResourceManager {}

impl Drop for ResourceManager {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl ResourceManager {
    pub fn get_resource_host_pointer(
        &mut self,
        context: *mut c_void,
        command_queue: *mut c_void,
        resource: *mut c_void,
        resource_type: BlackmagicRawResourceType,
    ) -> Result<*mut c_void, Error> {
        unsafe {
            let mut out: *mut c_void = std::ptr::null_mut();
            void_result(blackmagic_raw_resource_manager_get_resource_host_pointer(
                self.implementation,
                context,
                command_queue,
                resource,
                resource_type,
                &raw mut out,
            ))?;
            Ok(out)
        }
    }

    pub fn create_resource(
        &mut self,
        context: *mut c_void,
        command_queue: *mut c_void,
        size_bytes: u32,
        resource_type: BlackmagicRawResourceType,
        usage: BlackmagicRawResourceUsage,
    ) -> Result<*mut c_void, Error> {
        unsafe {
            let mut out: *mut c_void = std::ptr::null_mut();
            void_result(blackmagic_raw_resource_manager_create_resource(
                self.implementation,
                context,
                command_queue,
                size_bytes,
                resource_type,
                usage,
                &raw mut out,
            ))?;
            Ok(out)
        }
    }

    pub fn release_resource(
        &mut self,
        context: *mut c_void,
        command_queue: *mut c_void,
        resource: *mut c_void,
        resource_type: BlackmagicRawResourceType,
    ) -> Result<(), Error> {
        unsafe {
            void_result(blackmagic_raw_resource_manager_release_resource(
                self.implementation,
                context,
                command_queue,
                resource,
                resource_type,
            ))
        }
    }

    pub fn copy_resource(
        &mut self,
        context: *mut c_void,
        command_queue: *mut c_void,
        source: *mut c_void,
        source_type: BlackmagicRawResourceType,
        destination: *mut c_void,
        destination_type: BlackmagicRawResourceType,
        size_bytes: u32,
        copy_async: bool,
    ) -> Result<(), Error> {
        unsafe {
            void_result(blackmagic_raw_resource_manager_copy_resource(
                self.implementation,
                context,
                command_queue,
                source,
                source_type,
                destination,
                destination_type,
                size_bytes,
                copy_async,
            ))
        }
    }
}

pub struct MetalCommandQueue {
    ptr: *mut c_void,
}

unsafe impl Send for MetalCommandQueue {}
unsafe impl Sync for MetalCommandQueue {}

impl MetalCommandQueue {
    pub fn create() -> Option<Self> {
        let ptr = unsafe { blackmagic_raw_metal_create_command_queue() };
        if ptr.is_null() {
            None
        } else {
            Some(Self {
                ptr: ptr.cast::<c_void>(),
            })
        }
    }

    #[must_use]
    pub fn as_ptr(&self) -> *mut c_void {
        self.ptr
    }
}

impl Drop for MetalCommandQueue {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_metal_release_command_queue(self.ptr.cast::<c_void>());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pipeline(pub u32);

impl Pipeline {
    /// Blackmagic RAW SDK pipeline identifier.
    ///
    /// These values are **SDK-defined FourCC codes** (4 ASCII bytes packed into a `u32`),
    /// not machine-specific IDs and not something discovered at runtime.
    ///
    /// Where they come from:
    /// - In the Blackmagic RAW SDK header `BlackmagicRawAPI.h` you'll find:
    ///   - `typedef uint32_t BlackmagicRawPipeline;`
    ///   - `enum _BlackmagicRawPipeline { blackmagicRawPipelineCPU = /* 'cpub' */ 0x63707562, ... }`
    ///
    /// What the bytes mean:
    /// - `'cpub'` is literally the ASCII string "cpub" (CPU pipeline)
    /// - `'metl'` is literally the ASCII string "metl" (Metal pipeline)
    /// - This "FourCC" pattern is used throughout the SDK (e.g. resource formats like `'bgra'`).
    ///
    /// Why `from_be_bytes`:
    /// - The SDK publishes the constants in the header as `0x63707562` (etc), which corresponds to
    ///   the big-endian packing of the ASCII bytes.
    /// - Using `u32::from_be_bytes(*b"cpub")` makes the intent obvious and yields the same numeric
    ///   value on all platforms.
    ///
    /// How to verify / look up more:
    /// - Check the SDK header at:
    ///   `sdk/blackmagic_raw_5_1/macos/Include/BlackmagicRawAPI.h` (in this repo after unpack).
    /// - Search for `Enum BlackmagicRawPipeline`.
    pub const CPU: Pipeline = Pipeline(u32::from_be_bytes(*b"cpub"));
    pub const METAL: Pipeline = Pipeline(u32::from_be_bytes(*b"metl"));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolutionScale(pub u32);

impl ResolutionScale {
    pub const FULL: ResolutionScale =
        ResolutionScale(_BlackmagicRawResolutionScale_blackmagicRawResolutionScaleFull);
    pub const HALF: ResolutionScale =
        ResolutionScale(_BlackmagicRawResolutionScale_blackmagicRawResolutionScaleHalf);
    pub const QUARTER: ResolutionScale =
        ResolutionScale(_BlackmagicRawResolutionScale_blackmagicRawResolutionScaleQuarter);
    pub const EIGHTH: ResolutionScale =
        ResolutionScale(_BlackmagicRawResolutionScale_blackmagicRawResolutionScaleEighth);
}

/// HRESULT success code defined by COM (`S_OK`).
const S_OK: HRESULT = 0;

/// HRESULT "success with false/none" code defined by COM (`S_FALSE`).
///
/// Blackmagic's `QueryInterface` wrappers use `S_FALSE` to represent an optional
/// interface that is not available (mapped to `Ok(None)` in Rust).
const S_FALSE: HRESULT = 1;

/// SDK interface identifier for `IBlackmagicRawClipAudio`.
///
/// Source of truth: Blackmagic RAW SDK header `BlackmagicRawAPI.h`
/// (interface ID declaration `IID_IBlackmagicRawClipAudio`).
///
/// Canonical GUID string from the SDK:
/// `76D4ACED-E0D6-45BB-B547-56B7435B2A1D`
///
/// Why this is hard-coded:
/// - COM interface IDs are part of the SDK ABI and are stable constants.
/// - They are not machine-specific and are expected to be embedded in client code.
const IID_IBLACKMAGIC_RAW_CLIP_AUDIO: REFIID = REFIID::new([
    0x76, 0xD4, 0xAC, 0xED, 0xE0, 0xD6, 0x45, 0xBB, 0xB5, 0x47, 0x56, 0xB7, 0x43, 0x5B, 0x2A, 0x1D,
]);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "blackmagic raw error: {} (0x{:08X})",
            self.result, self.result as u32
        )
    }
}

impl std::error::Error for Error {}

fn void_result(result: HRESULT) -> Result<(), Error> {
    match result {
        S_OK => Ok(()),
        result => Err(Error { result }),
    }
}

fn void_option_result(result: HRESULT) -> Result<Option<()>, Error> {
    match result {
        S_OK => Ok(Some(())),
        S_FALSE => Ok(None),
        result => Err(Error { result }),
    }
}

impl REFIID {
    const fn new(b: [u8; 16]) -> REFIID {
        REFIID {
            byte0: b[0],
            byte1: b[1],
            byte2: b[2],
            byte3: b[3],
            byte4: b[4],
            byte5: b[5],
            byte6: b[6],
            byte7: b[7],
            byte8: b[8],
            byte9: b[9],
            byte10: b[10],
            byte11: b[11],
            byte12: b[12],
            byte13: b[13],
            byte14: b[14],
            byte15: b[15],
        }
    }
}

pub struct Factory {
    implementation: *mut IBlackmagicRawFactory,
}

unsafe impl Send for Factory {}
unsafe impl Sync for Factory {}

impl Drop for Factory {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl Factory {
    /// Creates a factory instance using a specific SDK installation path.
    ///
    /// # Errors
    /// Returns an error if the path contains an interior NUL byte or if the SDK
    /// cannot create a factory instance.
    pub fn new_from_path(path: &str) -> Result<Factory, Box<dyn std::error::Error>> {
        unsafe {
            let path = CString::new(path)?;
            let iterator = create_blackmagic_raw_factory_instance_from_path(path.as_ptr());
            if iterator.is_null() {
                bail!(
                    "unable to create blackmagic raw factory. the latest drivers may need to be installed"
                );
            }
            Ok(Factory {
                implementation: iterator,
            })
        }
    }

    /// Creates a codec instance.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn create_codec(&self) -> Result<Codec, Error> {
        let mut codec: *mut IBlackmagicRaw = std::ptr::null_mut();
        unsafe {
            void_result(blackmagic_raw_factory_create_codec(
                self.implementation,
                &raw mut codec,
            ))?;
        }
        Ok(Codec {
            implementation: codec,
        })
    }
}

pub struct Codec {
    implementation: *mut IBlackmagicRaw,
}

unsafe impl Send for Codec {}

impl Drop for Codec {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl Codec {
    /// Opens a clip by filesystem path.
    ///
    /// # Errors
    /// Returns an error if the path contains an interior NUL byte or if the SDK
    /// fails to open the clip.
    pub fn open_clip(&mut self, path: &str) -> Result<Clip, Box<dyn std::error::Error>> {
        let path = CString::new(path)?;
        let mut clip: *mut IBlackmagicRawClip = std::ptr::null_mut();
        unsafe {
            void_result(blackmagic_raw_open_clip(
                self.implementation,
                path.as_ptr(),
                &raw mut clip,
            ))?;
        }
        Ok(Clip {
            implementation: clip,
        })
    }

    /// Returns the codec configuration interface.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_configuration(&mut self) -> Result<Configuration, Box<dyn std::error::Error>> {
        unsafe {
            let mut out: *mut IBlackmagicRawConfiguration = std::ptr::null_mut();
            void_result(blackmagic_raw_codec_get_configuration(
                self.implementation,
                &raw mut out,
            ))?;
            Ok(Configuration {
                implementation: out,
            })
        }
    }

    pub fn get_configuration_ex(&mut self) -> Result<ConfigurationEx, Box<dyn std::error::Error>> {
        unsafe {
            let mut out: *mut IBlackmagicRawConfigurationEx = std::ptr::null_mut();
            void_result(blackmagic_raw_codec_get_configuration_ex(
                self.implementation,
                &raw mut out,
            ))?;
            Ok(ConfigurationEx {
                implementation: out,
            })
        }
    }

    /// Runs a closure with a temporarily installed callback.
    ///
    /// # Errors
    /// Returns an error if installing or removing the callback fails.
    pub fn with_callback<'a, T, F, V>(
        &mut self,
        callback: T,
        f: F,
    ) -> Result<V, Box<dyn std::error::Error>>
    where
        T: Callback + Send + 'a,
        F: FnOnce(&mut Codec) -> V,
    {
        let mut callback: Box<dyn Callback + Send + 'a> = Box::new(callback);
        unsafe {
            self.set_callback(Some(&raw mut callback))?;
        }
        let ret = f(self);
        unsafe {
            self.set_callback(None)?;
        }
        Ok(ret)
    }

    /// The caller must ensure that the given callback lives until the callback is unset.
    /// Use `with_callback` for a safer alternative.
    ///
    /// # Safety
    /// If `callback` is `Some`, the pointed-to box must remain valid until the callback is
    /// unset again (via `set_callback(None)`).
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub unsafe fn set_callback<'a>(
        &mut self,
        callback: Option<*mut Box<dyn Callback + Send + 'a>>,
    ) -> Result<(), Error> {
        match callback {
            Some(callback) => {
                let callback = unsafe { create_blackmagic_raw_callback(callback.cast::<c_void>()) };
                let result = void_result(unsafe {
                    blackmagic_raw_set_callback(self.implementation, callback)
                });
                unsafe { blackmagic_raw_unknown_release(callback.cast::<IUnknown>()) };
                result
            }
            None => void_result(unsafe {
                blackmagic_raw_set_callback(self.implementation, std::ptr::null_mut())
            }),
        }
    }

    /// Asynchronously prepares pipeline resources for the currently configured pipeline.
    ///
    /// This can reduce first-frame stalls for GPU pipelines by triggering one-time
    /// setup (e.g. shader/kernel compilation) ahead of decoding.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn prepare_pipeline(
        &mut self,
        pipeline: Pipeline,
        pipeline_context: *mut c_void,
        pipeline_command_queue: *mut c_void,
    ) -> Result<(), Error> {
        unsafe {
            void_result(blackmagic_raw_prepare_pipeline(
                self.implementation,
                pipeline.0,
                pipeline_context,
                pipeline_command_queue,
                std::ptr::null_mut(),
            ))
        }
    }

    /// Blocks until all submitted jobs are processed.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn flush_jobs(&mut self) -> Result<(), Error> {
        unsafe { void_result(blackmagic_raw_flush_jobs(self.implementation)) }
    }
}

pub struct Configuration {
    implementation: *mut IBlackmagicRawConfiguration,
}

unsafe impl Send for Configuration {}

impl Drop for Configuration {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl Configuration {
    pub fn is_pipeline_supported(&mut self, pipeline: Pipeline) -> Result<bool, Error> {
        let mut supported = false;
        unsafe {
            void_result(blackmagic_raw_configuration_is_pipeline_supported(
                self.implementation,
                pipeline.0,
                &raw mut supported,
            ))?;
        }
        Ok(supported)
    }

    pub fn set_pipeline_with_context_and_command_queue(
        &mut self,
        pipeline: Pipeline,
        pipeline_context: *mut c_void,
        pipeline_command_queue: *mut c_void,
    ) -> Result<(), Error> {
        unsafe {
            void_result(blackmagic_raw_configuration_set_pipeline(
                self.implementation,
                pipeline.0,
                pipeline_context,
                pipeline_command_queue,
            ))
        }
    }

    pub fn set_pipeline(&mut self, pipeline: Pipeline) -> Result<(), Error> {
        self.set_pipeline_with_context_and_command_queue(
            pipeline,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    }

    /// Sets the number of CPU threads to use.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn set_cpu_threads(&mut self, thread_count: u32) -> Result<(), Error> {
        unsafe {
            void_result(blackmagic_raw_configuration_set_cpu_threads(
                self.implementation,
                thread_count,
            ))
        }
    }
}

pub struct Clip {
    implementation: *mut IBlackmagicRawClip,
}

unsafe impl Send for Clip {}

impl Drop for Clip {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl Clip {
    unsafe fn new_ref(clip: *mut IBlackmagicRawClip) -> Clip {
        unsafe { blackmagic_raw_unknown_add_ref(clip.cast::<IUnknown>()) };
        Clip {
            implementation: clip,
        }
    }

    /// Returns the clip width in pixels.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_width(&mut self) -> Result<u32, Error> {
        let mut width = 0;
        unsafe {
            void_result(blackmagic_raw_clip_get_width(
                self.implementation,
                &raw mut width,
            ))?;
        }
        Ok(width)
    }

    /// Returns the clip height in pixels.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_height(&mut self) -> Result<u32, Error> {
        let mut height = 0;
        unsafe {
            void_result(blackmagic_raw_clip_get_height(
                self.implementation,
                &raw mut height,
            ))?;
        }
        Ok(height)
    }

    /// Returns the clip frame rate.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_frame_rate(&mut self) -> Result<f32, Error> {
        let mut frame_rate = 0.0;
        unsafe {
            void_result(blackmagic_raw_clip_get_frame_rate(
                self.implementation,
                &raw mut frame_rate,
            ))?;
        }
        Ok(frame_rate)
    }

    /// Returns the total number of frames in the clip.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_frame_count(&mut self) -> Result<u64, Error> {
        let mut frame_count = 0;
        unsafe {
            void_result(blackmagic_raw_clip_get_frame_count(
                self.implementation,
                &raw mut frame_count,
            ))?;
        }
        Ok(frame_count)
    }

    /// Returns an iterator over clip metadata.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_metadata_iterator(&mut self) -> Result<MetadataIterator, Error> {
        let mut iface: *mut IBlackmagicRawMetadataIterator = std::ptr::null_mut();
        unsafe {
            void_result(blackmagic_raw_clip_get_metadata_iterator(
                self.implementation,
                &raw mut iface,
            ))?;
        }
        Ok(MetadataIterator {
            implementation: iface,
        })
    }

    unsafe fn query_interface<T>(&self, iid: REFIID) -> Result<Option<*mut T>, Error> {
        let mut iface: *mut T = std::ptr::null_mut();
        let hr = unsafe {
            blackmagic_raw_unknown_query_interface(
                self.implementation.cast::<IUnknown>(),
                iid,
                (&raw mut iface).cast::<*mut c_void>(),
            )
        };
        Ok(void_option_result(hr)?.map(|()| iface))
    }

    /// Returns an optional interface for accessing embedded audio.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_audio(&mut self) -> Result<Option<ClipAudio>, Error> {
        unsafe {
            Ok(self
                .query_interface::<IBlackmagicRawClipAudio>(IID_IBLACKMAGIC_RAW_CLIP_AUDIO)?
                .map(|audio| ClipAudio {
                    implementation: audio,
                }))
        }
    }

    /// Creates a job for reading a specific frame.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn create_job_read_frame(&mut self, frame: u64) -> Result<Job, Error> {
        let mut job: *mut IBlackmagicRawJob = std::ptr::null_mut();
        unsafe {
            void_result(blackmagic_raw_clip_create_job_read_frame(
                self.implementation,
                frame,
                &raw mut job,
            ))?;
        }
        Ok(Job {
            implementation: job,
        })
    }

    // TODO: support attributes arguments
    /// Creates a trim job.
    ///
    /// # Errors
    /// Returns an error if the file name contains an interior NUL byte or if the SDK call fails.
    pub fn create_job_trim(
        &mut self,
        file_name: String,
        frame_index: u64,
        frame_count: u64,
    ) -> Result<Job, Box<dyn std::error::Error>> {
        let mut job: *mut IBlackmagicRawJob = std::ptr::null_mut();
        let file_name = CString::new(file_name)?;
        unsafe {
            void_result(blackmagic_raw_clip_create_job_trim(
                self.implementation,
                file_name.as_ptr(),
                frame_index,
                frame_count,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut job,
            ))?;
        }
        Ok(Job {
            implementation: job,
        })
    }
}

pub struct ClipAudio {
    implementation: *mut IBlackmagicRawClipAudio,
}

unsafe impl Send for ClipAudio {}

impl Drop for ClipAudio {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl ClipAudio {
    /// Returns the audio sample format.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_format(&mut self) -> Result<BlackmagicRawAudioFormat, Error> {
        let mut ret = 0;
        unsafe {
            void_result(blackmagic_raw_clip_audio_get_format(
                self.implementation,
                &raw mut ret,
            ))?;
        }
        Ok(ret)
    }

    /// Returns the audio bit depth.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_bit_depth(&mut self) -> Result<u32, Error> {
        let mut ret = 0;
        unsafe {
            void_result(blackmagic_raw_clip_audio_get_bit_depth(
                self.implementation,
                &raw mut ret,
            ))?;
        }
        Ok(ret)
    }

    /// Returns the number of audio channels.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_channel_count(&mut self) -> Result<u32, Error> {
        let mut ret = 0;
        unsafe {
            void_result(blackmagic_raw_clip_audio_get_channel_count(
                self.implementation,
                &raw mut ret,
            ))?;
        }
        Ok(ret)
    }

    /// Returns the audio sample rate.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_sample_rate(&mut self) -> Result<u32, Error> {
        let mut ret = 0;
        unsafe {
            void_result(blackmagic_raw_clip_audio_get_sample_rate(
                self.implementation,
                &raw mut ret,
            ))?;
        }
        Ok(ret)
    }

    /// Returns the total number of audio samples.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_sample_count(&mut self) -> Result<u64, Error> {
        let mut ret = 0;
        unsafe {
            void_result(blackmagic_raw_clip_audio_get_sample_count(
                self.implementation,
                &raw mut ret,
            ))?;
        }
        Ok(ret)
    }

    /// Reads PCM audio samples into `buffer`.
    ///
    /// Returns `(samples_read, bytes_read)`.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_samples(
        &mut self,
        sample_frame_index: i64,
        buffer: &mut [u8],
        max_sample_count: u32,
    ) -> Result<(u32, u32), Error> {
        let mut samples_read: u32 = 0;
        let mut bytes_read: u32 = 0;
        let buffer_size_bytes = u32::try_from(buffer.len()).unwrap_or(u32::MAX);

        unsafe {
            void_result(blackmagic_raw_clip_audio_get_samples(
                self.implementation,
                sample_frame_index,
                buffer.as_mut_ptr().cast::<c_void>(),
                buffer_size_bytes,
                max_sample_count,
                &raw mut samples_read,
                &raw mut bytes_read,
            ))?;
        }

        Ok((samples_read, bytes_read))
    }
}

pub struct Job {
    implementation: *mut IBlackmagicRawJob,
}

unsafe impl Send for Job {}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl Job {
    unsafe fn new_ref(job: *mut IBlackmagicRawJob) -> Job {
        unsafe { blackmagic_raw_unknown_add_ref(job.cast::<IUnknown>()) };
        Job {
            implementation: job,
        }
    }

    /// Submits the job to the codec.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn submit(&mut self) -> Result<(), Error> {
        unsafe { void_result(blackmagic_raw_job_submit(self.implementation)) }
    }

    /// Sets user data for the job.
    ///
    /// # Safety
    /// The provided pointer must be valid for the duration the SDK may access it.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub unsafe fn set_user_data(&mut self, user_data: *mut c_void) -> Result<(), Error> {
        void_result(unsafe { blackmagic_raw_job_set_user_data(self.implementation, user_data) })
    }

    /// Gets the user data pointer previously set via `set_user_data`.
    ///
    /// # Safety
    /// The returned pointer is owned by the caller and must be interpreted according
    /// to what was passed to `set_user_data`.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub unsafe fn get_user_data(&mut self) -> Result<*mut c_void, Error> {
        let mut out: *mut c_void = std::ptr::null_mut();
        void_result(unsafe {
            blackmagic_raw_job_get_user_data(self.implementation, &raw mut out)
        })?;
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceFormat(pub u32);

impl ResourceFormat {
    pub const FORMAT_RGBAU8: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatRGBAU8);
    pub const FORMAT_BGRAU8: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatBGRAU8);
    pub const FORMAT_RGBU16: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatRGBU16);
    pub const FORMAT_RGBAU16: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatRGBAU16);
    pub const FORMAT_BGRAU16: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatBGRAU16);
    pub const FORMAT_RGBU16_PLANAR: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatRGBU16Planar);
    pub const FORMAT_RGBF32: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatRGBF32);
    pub const FORMAT_RGBF32_PLANAR: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatRGBF32Planar);
    pub const FORMAT_BGRAF32: ResourceFormat =
        ResourceFormat(_BlackmagicRawResourceFormat_blackmagicRawResourceFormatBGRAF32);
}

pub struct Frame {
    implementation: *mut IBlackmagicRawFrame,
}

unsafe impl Send for Frame {}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl Frame {
    unsafe fn new_ref(frame: *mut IBlackmagicRawFrame) -> Frame {
        unsafe { blackmagic_raw_unknown_add_ref(frame.cast::<IUnknown>()) };
        Frame {
            implementation: frame,
        }
    }

    /// Sets the resource format to be used when decoding.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn set_resource_format(&mut self, format: ResourceFormat) -> Result<(), Error> {
        unsafe {
            void_result(blackmagic_raw_frame_set_resource_format(
                self.implementation,
                format.0,
            ))
        }
    }

    /// Sets the resolution scale to be used when decoding.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn set_resolution_scale(&mut self, scale: ResolutionScale) -> Result<(), Error> {
        unsafe {
            void_result(blackmagic_raw_frame_set_resolution_scale(
                self.implementation,
                scale.0,
            ))
        }
    }

    /// Creates a job that decodes and processes the frame.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn create_job_decode_and_process_frame(
        &mut self,
        clip_processing_attributes: Option<ClipProcessingAttributes>,
        frame_processing_attributes: Option<FrameProcessingAttributes>,
    ) -> Result<Job, Error> {
        let mut job: *mut IBlackmagicRawJob = std::ptr::null_mut();
        unsafe {
            void_result(blackmagic_raw_frame_create_job_decode_and_process_frame(
                self.implementation,
                match clip_processing_attributes {
                    Some(obj) => obj.implementation,
                    None => std::ptr::null_mut(),
                },
                match frame_processing_attributes {
                    Some(obj) => obj.implementation,
                    None => std::ptr::null_mut(),
                },
                &raw mut job,
            ))?;
        }
        Ok(Job {
            implementation: job,
        })
    }
}

pub struct ProcessedImage {
    implementation: *mut IBlackmagicRawProcessedImage,
}

unsafe impl Send for ProcessedImage {}

impl Drop for ProcessedImage {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

impl ProcessedImage {
    unsafe fn new_ref(img: *mut IBlackmagicRawProcessedImage) -> ProcessedImage {
        unsafe { blackmagic_raw_unknown_add_ref(img.cast::<IUnknown>()) };
        ProcessedImage {
            implementation: img,
        }
    }

    /// Returns the image width in pixels.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_width(&mut self) -> Result<u32, Error> {
        let mut out = 0;
        unsafe {
            void_result(blackmagic_raw_processed_image_get_width(
                self.implementation,
                &raw mut out,
            ))?;
        }
        Ok(out)
    }

    /// Returns the image height in pixels.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_height(&mut self) -> Result<u32, Error> {
        let mut out = 0;
        unsafe {
            void_result(blackmagic_raw_processed_image_get_height(
                self.implementation,
                &raw mut out,
            ))?;
        }
        Ok(out)
    }

    /// Returns the pixel format of the underlying resource.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_resource_format(&mut self) -> Result<ResourceFormat, Error> {
        let mut out: BlackmagicRawResourceFormat = 0;
        unsafe {
            void_result(blackmagic_raw_processed_image_get_resource_format(
                self.implementation,
                &raw mut out,
            ))?;
        }
        Ok(ResourceFormat(out))
    }

    /// Returns the size of the underlying resource in bytes.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_resource_size_bytes(&mut self) -> Result<u32, Error> {
        let mut out = 0;
        unsafe {
            void_result(blackmagic_raw_processed_image_get_resource_size_bytes(
                self.implementation,
                &raw mut out,
            ))?;
        }
        Ok(out)
    }

    /// Returns a view into the processed image resource.
    ///
    /// # Errors
    /// Returns an error if the SDK call fails.
    pub fn get_resource_ptr(&mut self) -> Result<*mut c_void, Error> {
        unsafe {
            let mut buf: *mut c_void = std::ptr::null_mut();
            void_result(blackmagic_raw_processed_image_get_resource(
                self.implementation,
                &raw mut buf,
            ))?;
            Ok(buf)
        }
    }

    pub fn get_resource(&mut self) -> Result<&[u8], Error> {
        let len = self.get_resource_size_bytes()?;
        let Ok(len) = usize::try_from(len) else {
            return Ok(&[]);
        };
        let buf = self.get_resource_ptr()?;
        unsafe { Ok(std::slice::from_raw_parts(buf.cast::<u8>(), len)) }
    }

    pub fn get_resource_type(&mut self) -> Result<BlackmagicRawResourceType, Error> {
        let mut out: BlackmagicRawResourceType = 0;
        unsafe {
            void_result(blackmagic_raw_processed_image_get_resource_type(
                self.implementation,
                &raw mut out,
            ))?;
        }
        Ok(out)
    }

    pub fn get_resource_context_and_command_queue(
        &mut self,
    ) -> Result<(*mut c_void, *mut c_void), Error> {
        let mut context: *mut c_void = std::ptr::null_mut();
        let mut command_queue: *mut c_void = std::ptr::null_mut();
        unsafe {
            void_result(
                blackmagic_raw_processed_image_get_resource_context_and_command_queue(
                    self.implementation,
                    &raw mut context,
                    &raw mut command_queue,
                ),
            )?;
        }
        Ok((context, command_queue))
    }
}

pub struct ClipProcessingAttributes {
    implementation: *mut IBlackmagicRawClipProcessingAttributes,
}

unsafe impl Send for ClipProcessingAttributes {}

impl Drop for ClipProcessingAttributes {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

pub struct FrameProcessingAttributes {
    implementation: *mut IBlackmagicRawFrameProcessingAttributes,
}

unsafe impl Send for FrameProcessingAttributes {}

impl Drop for FrameProcessingAttributes {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

pub trait Callback {
    fn read_complete(&mut self, _job: Job, _result: Result<Frame, Error>) {}
    fn decode_complete(&mut self, _job: Job, _result: Result<(), Error>) {}
    fn process_complete(&mut self, _job: Job, _result: Result<ProcessedImage, Error>) {}
    fn trim_progress(&mut self, _job: Job, _progress: f32) {}
    fn trim_complete(&mut self, _job: Job, _result: Result<(), Error>) {}
    fn sidecar_metadata_parse_warning(
        &mut self,
        _clip: Clip,
        _filename: &str,
        _line_number: u32,
        _info: &str,
    ) {
    }
    fn sidecar_metadata_parse_error(
        &mut self,
        _clip: Clip,
        _filename: &str,
        _line_number: u32,
        _info: &str,
    ) {
    }
    fn prepare_pipeline_complete(&mut self, _result: Result<(), Error>) {}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn callback_read_complete(
    implementation: *mut Box<dyn Callback + Send>,
    job: *mut IBlackmagicRawJob,
    result: HRESULT,
    frame: *mut IBlackmagicRawFrame,
) {
    let implementation = unsafe { &mut *implementation };
    implementation.read_complete(
        Job {
            implementation: job,
        },
        void_result(result).map(|()| unsafe { Frame::new_ref(frame) }),
    );
}

#[unsafe(no_mangle)]
unsafe extern "C" fn callback_decode_complete(
    implementation: *mut Box<dyn Callback + Send>,
    job: *mut IBlackmagicRawJob,
    result: HRESULT,
) {
    let implementation = unsafe { &mut *implementation };
    implementation.decode_complete(unsafe { Job::new_ref(job) }, void_result(result));
}

#[unsafe(no_mangle)]
unsafe extern "C" fn callback_process_complete(
    implementation: *mut Box<dyn Callback + Send>,
    job: *mut IBlackmagicRawJob,
    result: HRESULT,
    processed_image: *mut IBlackmagicRawProcessedImage,
) {
    let implementation = unsafe { &mut *implementation };
    implementation.process_complete(
        Job {
            implementation: job,
        },
        void_result(result).map(|()| unsafe { ProcessedImage::new_ref(processed_image) }),
    );
}

#[unsafe(no_mangle)]
unsafe extern "C" fn callback_trim_progress(
    implementation: *mut Box<dyn Callback + Send>,
    job: *mut IBlackmagicRawJob,
    progress: c_float,
) {
    let implementation = unsafe { &mut *implementation };
    implementation.trim_progress(unsafe { Job::new_ref(job) }, progress as _);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn callback_trim_complete(
    implementation: *mut Box<dyn Callback + Send>,
    job: *mut IBlackmagicRawJob,
    result: HRESULT,
) {
    let implementation = unsafe { &mut *implementation };
    implementation.trim_complete(
        Job {
            implementation: job,
        },
        void_result(result),
    );
}

#[unsafe(no_mangle)]
unsafe extern "C" fn callback_sidecar_metadata_parse_warning(
    implementation: *mut Box<dyn Callback + Send>,
    clip: *mut IBlackmagicRawClip,
    filename: *const c_char,
    line_number: u32,
    info: *const c_char,
) {
    let implementation = unsafe { &mut *implementation };
    let filename = unsafe { CStr::from_ptr(filename) }.to_str().unwrap_or("");
    let info = unsafe { CStr::from_ptr(info) }.to_str().unwrap_or("");
    implementation.sidecar_metadata_parse_warning(
        unsafe { Clip::new_ref(clip) },
        filename,
        line_number,
        info,
    );
}

#[unsafe(no_mangle)]
unsafe extern "C" fn callback_sidecar_metadata_parse_error(
    implementation: *mut Box<dyn Callback + Send>,
    clip: *mut IBlackmagicRawClip,
    filename: *const c_char,
    line_number: u32,
    info: *const c_char,
) {
    let implementation = unsafe { &mut *implementation };
    let filename = unsafe { CStr::from_ptr(filename) }.to_str().unwrap_or("");
    let info = unsafe { CStr::from_ptr(info) }.to_str().unwrap_or("");
    implementation.sidecar_metadata_parse_error(
        unsafe { Clip::new_ref(clip) },
        filename,
        line_number,
        info,
    );
}

#[unsafe(no_mangle)]
unsafe extern "C" fn callback_prepare_pipeline_complete(
    implementation: *mut Box<dyn Callback + Send>,
    _user_data: *mut c_void,
    result: HRESULT,
) {
    let implementation = unsafe { &mut *implementation };
    implementation.prepare_pipeline_complete(void_result(result));
}

pub struct MetadataIterator {
    implementation: *mut IBlackmagicRawMetadataIterator,
}

unsafe impl Send for MetadataIterator {}

impl Drop for MetadataIterator {
    fn drop(&mut self) {
        unsafe {
            blackmagic_raw_unknown_release(self.implementation.cast::<IUnknown>());
        }
    }
}

pub enum Value {
    UInt8(u8),
    Int16(i16),
    UInt16(u16),
    Int32(i32),
    UInt32(u32),
    Float(f32),
    String(String),
    Array(Vec<Value>),
}

impl Value {
    unsafe fn new_from_safe_array(arr: *mut SafeArray) -> Result<Option<Value>, Error> {
        let mut t = _BlackmagicRawVariantType_blackmagicRawVariantTypeEmpty;
        void_result(unsafe { SafeArrayGetVartype(arr, &raw mut t) })?;

        let mut u = 0;
        void_result(unsafe { SafeArrayGetUBound(arr, 1, &raw mut u) })?;

        let mut l = 0;
        void_result(unsafe { SafeArrayGetLBound(arr, 1, &raw mut l) })?;

        let Ok(len) = usize::try_from((u - l) + 1) else {
            return Ok(None);
        };

        let mut data: *mut c_void = std::ptr::null_mut();
        void_result(unsafe { SafeArrayAccessData(arr, &raw mut data) })?;

        let ret = match t {
            _BlackmagicRawVariantType_blackmagicRawVariantTypeU8 => {
                let slice = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), len) };
                Some(Value::Array(
                    slice.iter().map(|v| Value::UInt8(*v)).collect(),
                ))
            }
            _BlackmagicRawVariantType_blackmagicRawVariantTypeS16 => {
                let slice = unsafe { std::slice::from_raw_parts(data.cast::<i16>(), len) };
                Some(Value::Array(
                    slice.iter().map(|v| Value::Int16(*v)).collect(),
                ))
            }
            _BlackmagicRawVariantType_blackmagicRawVariantTypeU16 => {
                let slice = unsafe { std::slice::from_raw_parts(data.cast::<u16>(), len) };
                Some(Value::Array(
                    slice.iter().map(|v| Value::UInt16(*v)).collect(),
                ))
            }
            _BlackmagicRawVariantType_blackmagicRawVariantTypeS32 => {
                let slice = unsafe { std::slice::from_raw_parts(data.cast::<i32>(), len) };
                Some(Value::Array(
                    slice.iter().map(|v| Value::Int32(*v)).collect(),
                ))
            }
            _BlackmagicRawVariantType_blackmagicRawVariantTypeU32 => {
                let slice = unsafe { std::slice::from_raw_parts(data.cast::<u32>(), len) };
                Some(Value::Array(
                    slice.iter().map(|v| Value::UInt32(*v)).collect(),
                ))
            }
            _BlackmagicRawVariantType_blackmagicRawVariantTypeFloat32 => {
                let slice = unsafe { std::slice::from_raw_parts(data.cast::<f32>(), len) };
                Some(Value::Array(
                    slice.iter().map(|v| Value::Float(*v)).collect(),
                ))
            }
            _ => None,
        };

        void_result(unsafe { SafeArrayUnaccessData(arr) })?;

        Ok(ret)
    }
}

impl std::iter::Iterator for MetadataIterator {
    type Item = (String, Value);

    fn next(&mut self) -> Option<(String, Value)> {
        let mut value = Variant {
            vt: _BlackmagicRawVariantType_blackmagicRawVariantTypeEmpty,
            __bindgen_anon_1: Variant__bindgen_ty_1 { iVal: 0 },
        };

        loop {
            unsafe {
                match void_option_result(blackmagic_raw_metadata_iterator_next(self.implementation))
                {
                    Ok(Some(())) => {}
                    _ => return None,
                }

                let mut buf: *mut Buffer = std::ptr::null_mut();
                let key = match void_result(blackmagic_raw_metadata_iterator_get_key(
                    self.implementation,
                    &raw mut buf,
                )) {
                    Ok(()) => {
                        let key = std::ffi::CStr::from_ptr(buffer_data(buf).cast::<c_char>())
                            .to_str()
                            .unwrap_or("")
                            .to_string();
                        buffer_release(buf);
                        key
                    }
                    _ => return None,
                };

                VariantInit(&raw mut value);

                match void_result(blackmagic_raw_metadata_iterator_get_data(
                    self.implementation,
                    &raw mut value,
                )) {
                    Ok(()) => {}
                    _ => return None,
                }

                let ret = match value.vt {
                    _BlackmagicRawVariantType_blackmagicRawVariantTypeS16 => {
                        Value::Int16(value.__bindgen_anon_1.iVal)
                    }
                    _BlackmagicRawVariantType_blackmagicRawVariantTypeU16 => {
                        Value::UInt16(value.__bindgen_anon_1.uiVal)
                    }
                    _BlackmagicRawVariantType_blackmagicRawVariantTypeS32 => {
                        Value::Int32(value.__bindgen_anon_1.intVal)
                    }
                    _BlackmagicRawVariantType_blackmagicRawVariantTypeU32 => {
                        Value::UInt32(value.__bindgen_anon_1.uintVal)
                    }
                    _BlackmagicRawVariantType_blackmagicRawVariantTypeFloat32 => {
                        Value::Float(value.__bindgen_anon_1.fltVal)
                    }
                    _BlackmagicRawVariantType_blackmagicRawVariantTypeString => {
                        let mut buf: *mut Buffer = std::ptr::null_mut();
                        blackmagic_raw_variant_get_string(&raw mut value, &raw mut buf);
                        let s = std::ffi::CStr::from_ptr(buffer_data(buf).cast::<c_char>())
                            .to_str()
                            .unwrap_or("")
                            .to_string();
                        buffer_release(buf);
                        Value::String(s)
                    }
                    _BlackmagicRawVariantType_blackmagicRawVariantTypeSafeArray => {
                        match Value::new_from_safe_array(value.__bindgen_anon_1.parray) {
                            Ok(Some(v)) => v,
                            Ok(None) => {
                                VariantClear(&raw mut value);
                                continue;
                            }
                            Err(_) => {
                                VariantClear(&raw mut value);
                                return None;
                            }
                        }
                    }
                    _ => {
                        VariantClear(&raw mut value);
                        continue;
                    }
                };

                VariantClear(&raw mut value);

                return Some((key, ret));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_works() {
        let _ = Factory::new_from_path("/foo");
    }
}
