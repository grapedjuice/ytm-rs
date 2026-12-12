#import <AVFoundation/AVFoundation.h>
#import <CoreMedia/CoreMedia.h>
#import <Foundation/Foundation.h>
#import <dispatch/dispatch.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>

typedef size_t (*YtmSpatialFillFn)(void *ctx, float *out_samples, size_t sample_count);
typedef void (*YtmSpatialLostFn)(void *ctx);

@interface YtmSpatialSinkObj : NSObject
@property (nonatomic, strong) AVSampleBufferAudioRenderer *renderer;
@property (nonatomic, strong) AVSampleBufferRenderSynchronizer *synchronizer;
@property (nonatomic, strong) dispatch_queue_t queue;
@property (nonatomic, strong) id flushObserver;
@property (nonatomic, assign) CMAudioFormatDescriptionRef formatDesc;
@property (nonatomic, assign) YtmSpatialFillFn fillFn;
@property (nonatomic, assign) YtmSpatialLostFn lostFn;
@property (nonatomic, assign) void *ctx;
@property (nonatomic, assign) uint32_t sampleRate;
@property (nonatomic, assign) uint16_t channels;
@property (nonatomic, assign) int64_t framesEnqueued;
@end

@implementation YtmSpatialSinkObj {
    atomic_bool _stopped;
}

- (instancetype)init {
    self = [super init];
    if (self) {
        atomic_init(&_stopped, false);
    }
    return self;
}

- (BOOL)isStopped {
    return atomic_load(&_stopped);
}

- (void)markStopped {
    atomic_store(&_stopped, true);
}

- (void)enqueueAvailable {
    const uint32_t kFramesPerChunk = 1024;
    AVSampleBufferAudioRenderer *renderer = self.renderer;
    if (!renderer || !self.formatDesc) {
        return;
    }

    while (![self isStopped] && renderer.isReadyForMoreMediaData) {
        if (renderer.status == AVQueuedSampleBufferRenderingStatusFailed) {
            if (self.lostFn) {
                self.lostFn(self.ctx);
            }
            break;
        }

        size_t sampleCount = (size_t)kFramesPerChunk * (size_t)self.channels;
        size_t byteSize = sampleCount * sizeof(float);

        CMBlockBufferRef blockBuf = NULL;
        OSStatus status = CMBlockBufferCreateWithMemoryBlock(
            kCFAllocatorDefault,
            NULL,
            byteSize,
            kCFAllocatorDefault,
            NULL,
            0,
            byteSize,
            kCMBlockBufferAssureMemoryNowFlag,
            &blockBuf
        );
        if (status != kCMBlockBufferNoErr || blockBuf == NULL) {
            break;
        }

        char *dataPtr = NULL;
        status = CMBlockBufferGetDataPointer(blockBuf, 0, NULL, NULL, &dataPtr);
        if (status != kCMBlockBufferNoErr || dataPtr == NULL) {
            CFRelease(blockBuf);
            break;
        }

        if (self.fillFn) {
            self.fillFn(self.ctx, (float *)dataPtr, sampleCount);
        } else {
            memset(dataPtr, 0, byteSize);
        }

        CMTime pts = CMTimeMake(self.framesEnqueued, (int32_t)self.sampleRate);
        CMSampleBufferRef sampleBuf = NULL;
        status = CMAudioSampleBufferCreateReadyWithPacketDescriptions(
            kCFAllocatorDefault,
            blockBuf,
            self.formatDesc,
            (CMItemCount)kFramesPerChunk,
            pts,
            NULL,
            &sampleBuf
        );
        CFRelease(blockBuf);

        if (status != noErr || sampleBuf == NULL) {
            break;
        }

        [renderer enqueueSampleBuffer:sampleBuf];
        CFRelease(sampleBuf);
        self.framesEnqueued += (int64_t)kFramesPerChunk;
    }
}

- (void)dealloc {
    if (_formatDesc) {
        CFRelease(_formatDesc);
        _formatDesc = NULL;
    }
}

@end

void *ytm_spatial_open(
    uint32_t sample_rate,
    uint16_t channels,
    const char *device_uid,
    YtmSpatialFillFn fill_fn,
    YtmSpatialLostFn lost_fn,
    void *ctx
) {
    @autoreleasepool {
        if (sample_rate == 0 || channels == 0 || fill_fn == NULL) {
            return NULL;
        }

        AudioStreamBasicDescription asbd;
        memset(&asbd, 0, sizeof(asbd));
        asbd.mSampleRate = (Float64)sample_rate;
        asbd.mFormatID = kAudioFormatLinearPCM;
        asbd.mFormatFlags = kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked;
        asbd.mBytesPerPacket = channels * (uint32_t)sizeof(float);
        asbd.mFramesPerPacket = 1;
        asbd.mBytesPerFrame = channels * (uint32_t)sizeof(float);
        asbd.mChannelsPerFrame = channels;
        asbd.mBitsPerChannel = 32;

        AudioChannelLayout layout;
        memset(&layout, 0, sizeof(layout));
        const AudioChannelLayout *layoutPtr = NULL;
        size_t layoutSize = 0;
        if (channels == 2) {
            layout.mChannelLayoutTag = kAudioChannelLayoutTag_Stereo;
            layoutPtr = &layout;
            layoutSize = sizeof(layout);
        } else if (channels == 1) {
            layout.mChannelLayoutTag = kAudioChannelLayoutTag_Mono;
            layoutPtr = &layout;
            layoutSize = sizeof(layout);
        }

        CMAudioFormatDescriptionRef formatDesc = NULL;
        OSStatus status = CMAudioFormatDescriptionCreate(
            kCFAllocatorDefault,
            &asbd,
            layoutSize,
            layoutPtr,
            0,
            NULL,
            NULL,
            &formatDesc
        );
        if (status != noErr || formatDesc == NULL) {
            return NULL;
        }

        YtmSpatialSinkObj *obj = [[YtmSpatialSinkObj alloc] init];
        obj.formatDesc = formatDesc;
        obj.fillFn = fill_fn;
        obj.lostFn = lost_fn;
        obj.ctx = ctx;
        obj.sampleRate = sample_rate;
        obj.channels = channels;
        obj.framesEnqueued = 0;

        AVSampleBufferAudioRenderer *renderer = [[AVSampleBufferAudioRenderer alloc] init];
        if (!renderer) {
            return NULL;
        }

        if (@available(macOS 12.0, *)) {
            renderer.allowedAudioSpatializationFormats =
                AVAudioSpatializationFormatMonoStereoAndMultichannel;
        }

        if (device_uid != NULL && device_uid[0] != '\0') {
            NSString *uid = [NSString stringWithUTF8String:device_uid];
            if (uid.length > 0) {
                renderer.audioOutputDeviceUniqueID = uid;
            }
        }

        AVSampleBufferRenderSynchronizer *synchronizer = [[AVSampleBufferRenderSynchronizer alloc] init];
        if (!synchronizer) {
            return NULL;
        }

        dispatch_queue_attr_t attr = dispatch_queue_attr_make_with_qos_class(
            DISPATCH_QUEUE_SERIAL,
            QOS_CLASS_USER_INTERACTIVE,
            0
        );
        dispatch_queue_t queue = dispatch_queue_create("io.github.grapedjuice.ytm-rs.spatial-audio", attr);

        obj.renderer = renderer;
        obj.synchronizer = synchronizer;
        obj.queue = queue;

        [synchronizer addRenderer:renderer];

        __weak YtmSpatialSinkObj *weakObj = obj;
        obj.flushObserver = [[NSNotificationCenter defaultCenter]
            addObserverForName:AVSampleBufferAudioRendererWasFlushedAutomaticallyNotification
                        object:renderer
                         queue:nil
                    usingBlock:^(NSNotification *note) {
                        YtmSpatialSinkObj *strong = weakObj;
                        if (!strong || [strong isStopped]) {
                            return;
                        }
                        NSValue *flushVal = note.userInfo[AVSampleBufferAudioRendererFlushTimeKey];
                        CMTime flushTime = flushVal ? [flushVal CMTimeValue] : kCMTimeInvalid;
                        dispatch_async(strong.queue, ^{
                            if ([strong isStopped]) {
                                return;
                            }
                            if (strong.renderer.status == AVQueuedSampleBufferRenderingStatusFailed) {
                                if (strong.lostFn) {
                                    strong.lostFn(strong.ctx);
                                }
                                return;
                            }
                            if (CMTIME_IS_VALID(flushTime)) {
                                CMTime converted = CMTimeConvertScale(
                                    flushTime,
                                    (int32_t)strong.sampleRate,
                                    kCMTimeRoundingMethod_RoundHalfAwayFromZero
                                );
                                strong.framesEnqueued = converted.value;
                            }
                            [strong enqueueAvailable];
                        });
                    }];

        [renderer requestMediaDataWhenReadyOnQueue:queue usingBlock:^{
            YtmSpatialSinkObj *strong = weakObj;
            if (!strong || [strong isStopped]) {
                return;
            }
            [strong enqueueAvailable];
        }];

        [synchronizer setRate:1.0f time:kCMTimeZero];

        return (void *)CFBridgingRetain(obj);
    }
}

void ytm_spatial_flush(void *handle) {
    if (!handle) {
        return;
    }
    @autoreleasepool {
        YtmSpatialSinkObj *obj = (__bridge YtmSpatialSinkObj *)handle;
        if ([obj isStopped]) {
            return;
        }
        dispatch_sync(obj.queue, ^{
            if ([obj isStopped]) {
                return;
            }
            [obj.synchronizer setRate:0.0f];
            [obj.renderer flush];
            obj.framesEnqueued = 0;
            [obj.synchronizer setRate:1.0f time:kCMTimeZero];
        });
    }
}

void ytm_spatial_close(void *handle) {
    if (!handle) {
        return;
    }
    @autoreleasepool {
        YtmSpatialSinkObj *obj = (__bridge_transfer YtmSpatialSinkObj *)handle;
        [obj markStopped];
        if (obj.flushObserver) {
            [[NSNotificationCenter defaultCenter] removeObserver:obj.flushObserver];
            obj.flushObserver = nil;
        }
        [obj.renderer stopRequestingMediaData];
        dispatch_sync(obj.queue, ^{
            [obj.synchronizer setRate:0.0f];
            [obj.renderer flush];
            [obj.synchronizer removeRenderer:obj.renderer atTime:kCMTimeInvalid completionHandler:nil];
        });
        obj.renderer = nil;
        obj.synchronizer = nil;
        obj.fillFn = NULL;
        obj.lostFn = NULL;
        obj.ctx = NULL;
    }
}
