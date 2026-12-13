// Offscreen readback of the GPUI shader. Compile with the scene.h produced
// alongside stitched_shaders.metal so Quad layouts and slot indices stay in sync.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include "scene.h"

_Static_assert(sizeof(Quad) == 224, "GPUI quad layout changed");

static id<MTLDevice> device;
static id<MTLCommandQueue> queue;
static id<MTLRenderPipelineState> pipeline;
static id<MTLTexture> target, backdrop;

int prepare_replay(const char *source, char *name, size_t capacity) {
    @autoreleasepool {
        device = MTLCreateSystemDefaultDevice() ?: MTLCopyAllDevices().firstObject;
        if (!device) {
            fprintf(stderr, "No Metal device available to the readback process\n");
            return 0;
        }
        fprintf(stderr, "Compiling GPUI shaders on %s\n", device.name.UTF8String);
        NSError *error = nil;
        id<MTLLibrary> library = [device newLibraryWithSource:[NSString stringWithUTF8String:source]
                                                    options:nil error:&error];
        if (!library) {
            fprintf(stderr, "%s\n", error.description.UTF8String);
            return 0;
        }
        MTLRenderPipelineDescriptor *desc = [MTLRenderPipelineDescriptor new];
        desc.vertexFunction = [library newFunctionWithName:@"quad_vertex"];
        desc.fragmentFunction = [library newFunctionWithName:@"glass_fragment"];
        MTLRenderPipelineColorAttachmentDescriptor *color = desc.colorAttachments[0];
        color.pixelFormat = MTLPixelFormatBGRA8Unorm;
        color.blendingEnabled = YES;
        color.sourceRGBBlendFactor = MTLBlendFactorSourceAlpha;
        color.destinationRGBBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
        color.sourceAlphaBlendFactor = color.destinationAlphaBlendFactor = MTLBlendFactorOne;
        pipeline = [device newRenderPipelineStateWithDescriptor:desc error:&error];
        queue = [device newCommandQueue];
        if (!pipeline || !queue) {
            fprintf(stderr, "%s\n", error.description.UTF8String);
            return 0;
        }
        // The name's UTF8String can expire when the autorelease pool drains.
        return [device.name getCString:name maxLength:capacity encoding:NSUTF8StringEncoding];
    }
}

// Translate the shared replay uniforms into the host's generated Quad type.
static Quad lens(const float *p, int w, int h) {
    Quad q = {0};
    q.bounds.origin.x = p[0] - p[2];
    q.bounds.origin.y = p[1] - p[3];
    q.bounds.size.width = 2 * p[2];
    q.bounds.size.height = 2 * p[3];
    q.content_mask.bounds.size.width = w;
    q.content_mask.bounds.size.height = h;
    q.background.solid.a = 1;
    q.corner_radii.top_left = q.corner_radii.top_right = p[4];
    q.corner_radii.bottom_left = q.corner_radii.bottom_right = p[4];
    q.glass_scale = p[5];
    q.glass_bend = p[6];
    q.glass_frost = p[7];
    q.glass_strength = p[8];
    q.glass_dark = p[9];
    q.glass_inactive = p[10];
    q.glass_increased_contrast = p[11];
    q.glass_brightness = p[12];
    q.glass_center_offset = p[13];
    q.glass_spacing = p[14];
    q.glass_members = p[15];
    memcpy(q.glass_diameters, p + 16, sizeof(q.glass_diameters));
    q.glass_flags = (p[19] ? 1 : 0) | (p[20] ? 2 : 0);
    q.glass_finish = (GlassFinish){p[21], p[22], p[23], p[24]};
    q.glass_group_edge = (GlassGroupEdge){roundf(255*p[25]), roundf(255*p[26]), roundf(255*p[27])};
    return q;
}

// Each call is synchronous. CPU readback is intentionally outside the
// presentation path, so this probe must never be used as a frame timer.
int render_replay(int w, int h, void *pixels, const float *parameters) {
    @autoreleasepool {
        if (target.width != w || target.height != h) {
            MTLTextureDescriptor *texture = [MTLTextureDescriptor
                texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:w height:h mipmapped:NO];
            texture.storageMode = MTLStorageModeShared;
            texture.usage = MTLTextureUsageRenderTarget;
            target = [device newTextureWithDescriptor:texture];
            texture.storageMode = MTLStorageModePrivate;
            texture.usage = MTLTextureUsageShaderRead;
            texture.mipmapLevelCount = 5;
            backdrop = [device newTextureWithDescriptor:texture];
        }
        if (!target || !backdrop) return 0;
        MTLRegion region = MTLRegionMake2D(0, 0, w, h);
        [target replaceRegion:region mipmapLevel:0 withBytes:pixels bytesPerRow:w*4];
        id<MTLCommandBuffer> commands = [queue commandBuffer];
        id<MTLBlitCommandEncoder> blit = [commands blitCommandEncoder];
        [blit copyFromTexture:target sourceSlice:0 sourceLevel:0 sourceOrigin:region.origin
                    sourceSize:region.size toTexture:backdrop destinationSlice:0
                    destinationLevel:0 destinationOrigin:region.origin];
        [blit generateMipmapsForTexture:backdrop];
        [blit endEncoding];

        MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
        pass.colorAttachments[0].texture = target;
        pass.colorAttachments[0].loadAction = MTLLoadActionLoad;
        pass.colorAttachments[0].storeAction = MTLStoreActionStore;
        id<MTLRenderCommandEncoder> draw = [commands renderCommandEncoderWithDescriptor:pass];
        [draw setRenderPipelineState:pipeline];
        const float vertices[] = {0,0, 1,0, 0,1, 0,1, 1,0, 1,1};
        Size_DevicePixels size = {w, h};
        Quad quad = lens(parameters, w, h);
        [draw setVertexBytes:vertices length:sizeof(vertices) atIndex:QuadInputIndex_Vertices];
        [draw setVertexBytes:&size length:sizeof(size) atIndex:QuadInputIndex_ViewportSize];
        [draw setVertexBytes:&quad length:sizeof(quad) atIndex:QuadInputIndex_Quads];
        [draw setFragmentBytes:&quad length:sizeof(quad) atIndex:QuadInputIndex_Quads];
        [draw setFragmentTexture:backdrop atIndex:0];
        [draw drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:6];
        [draw endEncoding];
        [commands commit];
        [commands waitUntilCompleted];
        if (commands.status != MTLCommandBufferStatusCompleted) {
            NSLog(@"%@", commands.error);
            return 0;
        }
        [target getBytes:pixels bytesPerRow:w*4 fromRegion:region mipmapLevel:0];
        return 1;
    }
}
