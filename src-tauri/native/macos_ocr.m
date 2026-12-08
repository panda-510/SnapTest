#import <Foundation/Foundation.h>
#import <Vision/Vision.h>
#include <stdlib.h>
#include <string.h>

char *snaptest_macos_ocr_file(const char *image_path) {
    if (image_path == NULL) {
        return NULL;
    }

    @autoreleasepool {
        NSString *path = [NSString stringWithUTF8String:image_path];
        if (path == nil || ![[NSFileManager defaultManager] fileExistsAtPath:path]) {
            return NULL;
        }

        NSURL *url = [NSURL fileURLWithPath:path];
        if (url == nil) {
            return NULL;
        }

        __block NSMutableArray<NSString *> *lines = [NSMutableArray array];

        VNRecognizeTextRequest *request = [[VNRecognizeTextRequest alloc]
            initWithCompletionHandler:^(VNRequest *req, NSError *error) {
                if (error != nil || req.results == nil) {
                    return;
                }
                NSArray<VNRecognizedTextObservation *> *sorted = [req.results
                    sortedArrayUsingComparator:^NSComparisonResult(
                        VNRecognizedTextObservation *a,
                        VNRecognizedTextObservation *b
                    ) {
                        CGFloat ay = a.boundingBox.origin.y;
                        CGFloat by = b.boundingBox.origin.y;
                        if (ay > by + 0.015) return NSOrderedAscending;
                        if (by > ay + 0.015) return NSOrderedDescending;
                        return a.boundingBox.origin.x < b.boundingBox.origin.x
                            ? NSOrderedAscending
                            : NSOrderedDescending;
                    }];

                for (VNRecognizedTextObservation *obs in sorted) {
                    VNRecognizedText *top = [[obs topCandidates:1] firstObject];
                    if (top != nil && top.string.length > 0) {
                        [lines addObject:top.string];
                    }
                }
            }];

        request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
        request.usesLanguageCorrection = YES;

        NSError *handlerError = nil;
        VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithURL:url options:@{}];
        BOOL ok = [handler performRequests:@[request] error:&handlerError];
        if (!ok || handlerError != nil || lines.count == 0) {
            return NULL;
        }

        NSString *joined = [lines componentsJoinedByString:@"\n"];
        const char *utf8 = [joined UTF8String];
        if (utf8 == NULL) {
            return NULL;
        }
        return strdup(utf8);
    }
}

void snaptest_macos_ocr_free(char *ptr) {
    if (ptr != NULL) {
        free(ptr);
    }
}
