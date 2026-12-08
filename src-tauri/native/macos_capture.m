#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wunguarded-availability-new"

static int32_t cgimage_to_rgba(
    CGImageRef cg_img,
    uint32_t *out_w,
    uint32_t *out_h,
    uint8_t **out_rgba
) {
    if (cg_img == NULL) {
        return 0;
    }

    size_t width = CGImageGetWidth(cg_img);
    size_t height = CGImageGetHeight(cg_img);
    if (width == 0 || height == 0) {
        return 0;
    }

    size_t bytes_per_row = width * 4;
    uint8_t *buf = (uint8_t *)malloc(bytes_per_row * height);
    if (buf == NULL) {
        return 0;
    }

    CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
    CGContextRef ctx = CGBitmapContextCreate(
        buf,
        width,
        height,
        8,
        bytes_per_row,
        cs,
        (uint32_t)kCGBitmapByteOrder32Big | (uint32_t)kCGImageAlphaPremultipliedLast
    );
    CGColorSpaceRelease(cs);

    if (ctx == NULL) {
        free(buf);
        return 0;
    }

    CGContextDrawImage(ctx, CGRectMake(0, 0, (CGFloat)width, (CGFloat)height), cg_img);
    CGContextRelease(ctx);

    *out_w = (uint32_t)width;
    *out_h = (uint32_t)height;
    *out_rgba = buf;
    return 1;
}

static CGFloat scale_for_display(CGDirectDisplayID display_id) {
    for (NSScreen *screen in [NSScreen screens]) {
        NSNumber *num = screen.deviceDescription[@"NSScreenNumber"];
        if (num != nil && (CGDirectDisplayID)[num unsignedIntValue] == display_id) {
            return screen.backingScaleFactor > 0 ? screen.backingScaleFactor : 1.0;
        }
    }
    return 1.0;
}

static int32_t is_tcc_denied_error(NSError *error) {
    if (error == nil) return 0;
    if (error.code == -3801) {
        return 1;
    }
    NSString *desc = [error.localizedDescription lowercaseString];
    if ([desc containsString:@"declined"] || [desc containsString:@"permission"] || [desc containsString:@"tcc"]) {
        return 1;
    }
    return 0;
}

static BOOL has_sc_screenshot_manager(void) {
    NSOperatingSystemVersion ver = [[NSProcessInfo processInfo] operatingSystemVersion];
    if (ver.majorVersion < 14) {
        return NO;
    }
    return NSClassFromString(@"SCScreenshotManager") != nil &&
           NSClassFromString(@"SCShareableContent") != nil;
}

int32_t snaptest_sc_capture_display(
    uint32_t display_id,
    uint32_t *out_w,
    uint32_t *out_h,
    uint8_t **out_rgba,
    int32_t *out_perm_denied
) {
    if (out_perm_denied) *out_perm_denied = 0;

    if (!has_sc_screenshot_manager()) {
        return 0;
    }

    @autoreleasepool {
        dispatch_semaphore_t sem = dispatch_semaphore_create(0);
        __block SCShareableContent *content = nil;
        __block NSError *contentErr = nil;

        [SCShareableContent getShareableContentExcludingDesktopWindows:NO
                                                  onScreenWindowsOnly:YES
                                                    completionHandler:^(SCShareableContent *sc, NSError *err) {
            content = sc;
            contentErr = err;
            dispatch_semaphore_signal(sem);
        }];
        dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC));

        if (contentErr != nil || content == nil) {
            if (out_perm_denied && is_tcc_denied_error(contentErr)) {
                *out_perm_denied = 1;
            }
            return 0;
        }

        SCDisplay *targetDisplay = nil;
        for (SCDisplay *d in content.displays) {
            if (d.displayID == (CGDirectDisplayID)display_id) {
                targetDisplay = d;
                break;
            }
        }
        if (targetDisplay == nil) {
            targetDisplay = content.displays.firstObject;
        }
        if (targetDisplay == nil) {
            return 0;
        }

        pid_t selfPid = [[NSRunningApplication currentApplication] processIdentifier];
        NSMutableArray<SCRunningApplication *> *excludedApps = [NSMutableArray array];
        for (SCRunningApplication *app in content.applications) {
            if (app.processID == selfPid) {
                [excludedApps addObject:app];
            }
        }

        SCContentFilter *filter = [[SCContentFilter alloc]
            initWithDisplay:targetDisplay
            excludingApplications:excludedApps
            exceptingWindows:@[]];

        CGFloat scale = scale_for_display(targetDisplay.displayID);
        SCStreamConfiguration *cfg = [[SCStreamConfiguration alloc] init];
        cfg.width = (size_t)llround((double)targetDisplay.width * scale);
        cfg.height = (size_t)llround((double)targetDisplay.height * scale);
        cfg.showsCursor = NO;

        dispatch_semaphore_t capSem = dispatch_semaphore_create(0);
        __block CGImageRef captured = NULL;
        __block NSError *capErr = nil;

        [SCScreenshotManager captureImageWithFilter:filter
                                      configuration:cfg
                                  completionHandler:^(CGImageRef img, NSError *err) {
            if (img != NULL) {
                captured = CGImageRetain(img);
            }
            capErr = err;
            dispatch_semaphore_signal(capSem);
        }];
        dispatch_semaphore_wait(capSem, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC));

        if (capErr != nil || captured == NULL) {
            if (out_perm_denied && is_tcc_denied_error(capErr)) {
                *out_perm_denied = 1;
            }
            if (captured != NULL) CGImageRelease(captured);
            return 0;
        }

        int32_t ok = cgimage_to_rgba(captured, out_w, out_h, out_rgba);
        CGImageRelease(captured);
        return ok;
    }
}

int32_t snaptest_sc_capture_window(
    uint32_t window_id,
    uint32_t *out_w,
    uint32_t *out_h,
    uint8_t **out_rgba,
    int32_t *out_perm_denied
) {
    if (out_perm_denied) *out_perm_denied = 0;

    if (!has_sc_screenshot_manager()) {
        return 0;
    }

    @autoreleasepool {
        dispatch_semaphore_t sem = dispatch_semaphore_create(0);
        __block SCShareableContent *content = nil;
        __block NSError *contentErr = nil;

        [SCShareableContent getShareableContentExcludingDesktopWindows:YES
                                                  onScreenWindowsOnly:YES
                                                    completionHandler:^(SCShareableContent *sc, NSError *err) {
            content = sc;
            contentErr = err;
            dispatch_semaphore_signal(sem);
        }];
        dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC));

        if (contentErr != nil || content == nil) {
            if (out_perm_denied && is_tcc_denied_error(contentErr)) {
                *out_perm_denied = 1;
            }
            return 0;
        }

        SCWindow *targetWin = nil;
        for (SCWindow *w in content.windows) {
            if (w.windowID == (CGWindowID)window_id) {
                targetWin = w;
                break;
            }
        }
        if (targetWin == nil) {
            return 0;
        }

        SCContentFilter *filter = [[SCContentFilter alloc] initWithDesktopIndependentWindow:targetWin];
        CGFloat scale = [NSScreen mainScreen] ? [[NSScreen mainScreen] backingScaleFactor] : 2.0;
        if (scale < 1.0) scale = 1.0;

        SCStreamConfiguration *cfg = [[SCStreamConfiguration alloc] init];
        cfg.width = (size_t)llround((double)targetWin.frame.size.width * scale);
        cfg.height = (size_t)llround((double)targetWin.frame.size.height * scale);
        cfg.showsCursor = NO;

        dispatch_semaphore_t capSem = dispatch_semaphore_create(0);
        __block CGImageRef captured = NULL;
        __block NSError *capErr = nil;

        [SCScreenshotManager captureImageWithFilter:filter
                                      configuration:cfg
                                  completionHandler:^(CGImageRef img, NSError *err) {
            if (img != NULL) {
                captured = CGImageRetain(img);
            }
            capErr = err;
            dispatch_semaphore_signal(capSem);
        }];
        dispatch_semaphore_wait(capSem, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC));

        if (capErr != nil || captured == NULL) {
            if (out_perm_denied && is_tcc_denied_error(capErr)) {
                *out_perm_denied = 1;
            }
            if (captured != NULL) CGImageRelease(captured);
            return 0;
        }

        int32_t ok = cgimage_to_rgba(captured, out_w, out_h, out_rgba);
        CGImageRelease(captured);
        return ok;
    }
}

void snaptest_macos_free_bytes(uint8_t *ptr) {
    if (ptr != NULL) {
        free(ptr);
    }
}

#pragma clang diagnostic pop
