#include <BlackmagicRawAPI.h>

struct Buffer;

extern "C" {

ULONG blackmagic_raw_unknown_add_ref(IUnknown* obj);
ULONG blackmagic_raw_unknown_release(IUnknown* obj);
HRESULT blackmagic_raw_unknown_query_interface(IUnknown* obj, REFIID iid, LPVOID* iface);

IBlackmagicRawFactory* create_blackmagic_raw_factory_instance_from_path(const char* path);
HRESULT blackmagic_raw_factory_create_codec(IBlackmagicRawFactory* factory, IBlackmagicRaw** out);

HRESULT blackmagic_raw_open_clip(IBlackmagicRaw* codec, const char* fileName, IBlackmagicRawClip** out);
HRESULT blackmagic_raw_set_callback(IBlackmagicRaw* codec, IBlackmagicRawCallback* callback);
HRESULT blackmagic_raw_prepare_pipeline(IBlackmagicRaw* codec, BlackmagicRawPipeline pipeline, void* pipelineContext, void* pipelineCommandQueue, void* userData);
HRESULT blackmagic_raw_flush_jobs(IBlackmagicRaw* codec);

HRESULT blackmagic_raw_codec_get_configuration(IBlackmagicRaw* codec, IBlackmagicRawConfiguration** out);
HRESULT blackmagic_raw_codec_get_configuration_ex(IBlackmagicRaw* codec, IBlackmagicRawConfigurationEx** out);
HRESULT blackmagic_raw_configuration_set_pipeline(IBlackmagicRawConfiguration* configuration, BlackmagicRawPipeline pipeline, void* pipelineContext, void* pipelineCommandQueue);
HRESULT blackmagic_raw_configuration_is_pipeline_supported(IBlackmagicRawConfiguration* configuration, BlackmagicRawPipeline pipeline, bool* pipelineSupported);
HRESULT blackmagic_raw_configuration_set_cpu_threads(IBlackmagicRawConfiguration* configuration, uint32_t threadCount);

HRESULT blackmagic_raw_configuration_ex_get_resource_manager(IBlackmagicRawConfigurationEx* configuration, IBlackmagicRawResourceManager** out);

HRESULT blackmagic_raw_resource_manager_get_resource_host_pointer(IBlackmagicRawResourceManager* manager, void* context, void* commandQueue, void* resource, BlackmagicRawResourceType resourceType, void** hostPointer);

HRESULT blackmagic_raw_resource_manager_create_resource(IBlackmagicRawResourceManager* manager, void* context, void* commandQueue, uint32_t sizeBytes, BlackmagicRawResourceType type, BlackmagicRawResourceUsage usage, void** resource);
HRESULT blackmagic_raw_resource_manager_release_resource(IBlackmagicRawResourceManager* manager, void* context, void* commandQueue, void* resource, BlackmagicRawResourceType type);
HRESULT blackmagic_raw_resource_manager_copy_resource(IBlackmagicRawResourceManager* manager, void* context, void* commandQueue, void* source, BlackmagicRawResourceType sourceType, void* destination, BlackmagicRawResourceType destinationType, uint32_t sizeBytes, bool copyAsync);

void* blackmagic_raw_metal_create_command_queue();
void blackmagic_raw_metal_release_command_queue(void* commandQueue);

HRESULT blackmagic_raw_clip_get_width(IBlackmagicRawClip* clip, uint32_t *out);
HRESULT blackmagic_raw_clip_get_height(IBlackmagicRawClip* clip, uint32_t *out);
HRESULT blackmagic_raw_clip_get_frame_rate(IBlackmagicRawClip* clip, float *out);
HRESULT blackmagic_raw_clip_get_frame_count(IBlackmagicRawClip* clip, uint64_t *out);
HRESULT blackmagic_raw_clip_get_metadata_iterator(IBlackmagicRawClip* clip, IBlackmagicRawMetadataIterator** iterator);

HRESULT blackmagic_raw_clip_create_job_read_frame(IBlackmagicRawClip* clip, uint64_t frameIndex, IBlackmagicRawJob** job);
HRESULT blackmagic_raw_clip_create_job_trim(IBlackmagicRawClip* clip, const char* fileName, uint64_t frameIndex, uint64_t frameCount, IBlackmagicRawClipProcessingAttributes* clipProcessingAttributes, IBlackmagicRawFrameProcessingAttributes* frameProcessingAttributes, IBlackmagicRawJob** job);

HRESULT blackmagic_raw_clip_audio_get_format(IBlackmagicRawClipAudio* audio, BlackmagicRawAudioFormat* out);
HRESULT blackmagic_raw_clip_audio_get_bit_depth(IBlackmagicRawClipAudio* audio, uint32_t* out);
HRESULT blackmagic_raw_clip_audio_get_channel_count(IBlackmagicRawClipAudio* audio, uint32_t *out);
HRESULT blackmagic_raw_clip_audio_get_sample_rate(IBlackmagicRawClipAudio* audio, uint32_t *out);
HRESULT blackmagic_raw_clip_audio_get_sample_count(IBlackmagicRawClipAudio* audio, uint64_t *out);
HRESULT blackmagic_raw_clip_audio_get_samples(IBlackmagicRawClipAudio* audio, int64_t sampleFrameIndex, void* buffer, uint32_t bufferSizeBytes, uint32_t maxSampleCount, uint32_t* samplesRead, uint32_t* bytesRead);

HRESULT blackmagic_raw_metadata_iterator_next(IBlackmagicRawMetadataIterator* it);
HRESULT blackmagic_raw_metadata_iterator_get_key(IBlackmagicRawMetadataIterator* it, Buffer** key);
HRESULT blackmagic_raw_metadata_iterator_get_data(IBlackmagicRawMetadataIterator* it, Variant* data);

HRESULT blackmagic_raw_job_submit(IBlackmagicRawJob* job);
HRESULT blackmagic_raw_job_set_user_data(IBlackmagicRawJob* job, void* userData);
HRESULT blackmagic_raw_job_get_user_data(IBlackmagicRawJob* job, void** userData);

HRESULT blackmagic_raw_frame_set_resource_format(IBlackmagicRawFrame* frame, BlackmagicRawResourceFormat format);
HRESULT blackmagic_raw_frame_set_resolution_scale(IBlackmagicRawFrame* frame, BlackmagicRawResolutionScale scale);
HRESULT blackmagic_raw_frame_create_job_decode_and_process_frame(IBlackmagicRawFrame* frame, IBlackmagicRawClipProcessingAttributes* clipProcessingAttributes, IBlackmagicRawFrameProcessingAttributes* frameProcessingAttributes, IBlackmagicRawJob** job);

HRESULT blackmagic_raw_processed_image_get_width(IBlackmagicRawProcessedImage* img, uint32_t* out);
HRESULT blackmagic_raw_processed_image_get_height(IBlackmagicRawProcessedImage* img, uint32_t* out);
HRESULT blackmagic_raw_processed_image_get_resource_format(IBlackmagicRawProcessedImage* img, BlackmagicRawResourceFormat* out);
HRESULT blackmagic_raw_processed_image_get_resource_size_bytes(IBlackmagicRawProcessedImage* img, uint32_t* out);
HRESULT blackmagic_raw_processed_image_get_resource(IBlackmagicRawProcessedImage* img, void** bytes);
HRESULT blackmagic_raw_processed_image_get_resource_type(IBlackmagicRawProcessedImage* img, BlackmagicRawResourceType* out);
HRESULT blackmagic_raw_processed_image_get_resource_context_and_command_queue(IBlackmagicRawProcessedImage* img, void** context, void** commandQueue);

IBlackmagicRawCallback* create_blackmagic_raw_callback(void* implementation);

const void* buffer_data(Buffer* str);
void buffer_release(Buffer* str);

void blackmagic_raw_variant_get_string(Variant* v, Buffer** out);

}
