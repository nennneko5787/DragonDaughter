#import <UIKit/UIKit.h>
#import <PhotosUI/PhotosUI.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

#include <stddef.h>
#include <stdint.h>

extern void dd_ios_picker_opened(int kind, const char *name, const uint8_t *data, size_t len);
extern void dd_ios_picker_saved(int kind, const char *name);
extern void dd_ios_picker_error(const char *message);
extern void dd_ios_picker_cancelled(void);

static NSInteger gPendingKind = -1;
static BOOL gSaving = NO;
static NSURL *gTemporaryURL = nil;
static id gPickerDelegate = nil;

static UIImage *DDNormalizedImage(UIImage *image) {
    CGFloat width = image.size.width;
    CGFloat height = image.size.height;
    CGFloat scale = 1.0;
    CGFloat longest = MAX(width, height);
    if (longest > 4096.0) {
        scale = 4096.0 / longest;
    }
    if (image.imageOrientation == UIImageOrientationUp && scale >= 1.0) {
        return image;
    }
    CGSize size = CGSizeMake(MAX(1.0, width * scale), MAX(1.0, height * scale));
    UIGraphicsBeginImageContextWithOptions(size, NO, 1.0);
    [image drawInRect:CGRectMake(0, 0, size.width, size.height)];
    UIImage *normalized = UIGraphicsGetImageFromCurrentImageContext();
    UIGraphicsEndImageContext();
    return normalized != nil ? normalized : image;
}

@interface DDIosPicker : NSObject <PHPickerViewControllerDelegate, UIDocumentPickerDelegate>
@end

@interface DDIosPicker ()
- (UIViewController *)topViewController;
- (void)clearTemporaryFile;
@end

@implementation DDIosPicker

+ (instancetype)shared {
    static DDIosPicker *shared = nil;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        shared = [[DDIosPicker alloc] init];
    });
    return shared;
}

- (UIViewController *)topViewController {
    UIWindow *window = UIApplication.sharedApplication.keyWindow;
    if (window == nil) {
        for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
            if (![scene isKindOfClass:[UIWindowScene class]]) {
                continue;
            }
            for (UIWindow *candidate in ((UIWindowScene *)scene).windows) {
                if (candidate.isKeyWindow) {
                    window = candidate;
                    break;
                }
            }
            if (window != nil) {
                break;
            }
        }
    }
    if (window == nil) {
        window = UIApplication.sharedApplication.windows.firstObject;
    }
    UIViewController *controller = window.rootViewController;
    while (controller.presentedViewController != nil) {
        controller = controller.presentedViewController;
    }
    return controller;
}

- (void)picker:(PHPickerViewController *)picker didFinishPicking:(NSArray<PHPickerResult *> *)results {
    [picker dismissViewControllerAnimated:YES completion:nil];
    if (results.count == 0) {
        dd_ios_picker_cancelled();
        return;
    }

    NSItemProvider *provider = results.firstObject.itemProvider;
    NSString *name = provider.suggestedName ?: @"photo";
    name = [[name stringByDeletingPathExtension] stringByAppendingPathExtension:@"jpg"];

    [provider loadObjectOfClass:[UIImage class]
              completionHandler:^(id<NSItemProviderReading> object, NSError *error) {
        if (error != nil || ![object isKindOfClass:[UIImage class]]) {
            NSString *message = error.localizedDescription ?: @"画像を読み込めませんでした";
            dd_ios_picker_error(message.UTF8String);
            return;
        }
        UIImage *image = (UIImage *)object;
        image = DDNormalizedImage(image);
        NSData *data = UIImageJPEGRepresentation(image, 0.92);
        if (data == nil) {
            dd_ios_picker_error("画像をJPEGに変換できませんでした");
            return;
        }
        dd_ios_picker_opened(3, name.UTF8String, data.bytes, data.length);
    }];
}

- (void)documentPicker:(UIDocumentPickerViewController *)controller
    didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    if (gSaving) {
        [self clearTemporaryFile];
        if (urls.count == 0) {
            dd_ios_picker_cancelled();
            return;
        }
        NSString *name = urls.firstObject.lastPathComponent ?: @"file";
        dd_ios_picker_saved((int)gPendingKind, name.UTF8String);
        return;
    }

    if (urls.count == 0) {
        dd_ios_picker_cancelled();
        return;
    }

    NSURL *url = urls.firstObject;
    BOOL accessing = [url startAccessingSecurityScopedResource];
    NSError *error = nil;
    NSData *data = [NSData dataWithContentsOfURL:url options:0 error:&error];
    if (accessing) {
        [url stopAccessingSecurityScopedResource];
    }
    [[NSFileManager defaultManager] removeItemAtURL:url error:nil];
    if (data == nil) {
        NSString *message = error.localizedDescription ?: @"ファイルを読めませんでした";
        dd_ios_picker_error(message.UTF8String);
        return;
    }

    NSString *name = url.lastPathComponent ?: @"file";
    dd_ios_picker_opened((int)gPendingKind, name.UTF8String, data.bytes, data.length);
}

- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)controller {
    [self clearTemporaryFile];
    dd_ios_picker_cancelled();
}

- (void)clearTemporaryFile {
    if (gTemporaryURL != nil) {
        [[NSFileManager defaultManager] removeItemAtURL:gTemporaryURL error:nil];
        gTemporaryURL = nil;
    }
}

@end

void dd_ios_open_picker(int kind) {
    dispatch_async(dispatch_get_main_queue(), ^{
        DDIosPicker *delegate = [DDIosPicker shared];
        gPickerDelegate = delegate;
        gPendingKind = kind;
        gSaving = NO;

        UIViewController *top = [delegate topViewController];
        if (top == nil) {
            dd_ios_picker_error("画面が見つかりません");
            return;
        }

        if (kind == 3) {
            PHPickerConfiguration *configuration = [[PHPickerConfiguration alloc] init];
            configuration.filter = [PHPickerFilter imagesFilter];
            configuration.selectionLimit = 1;
            configuration.preferredAssetRepresentationMode =
                PHPickerConfigurationAssetRepresentationModeCompatible;
            PHPickerViewController *picker =
                [[PHPickerViewController alloc] initWithConfiguration:configuration];
            picker.delegate = delegate;
            [top presentViewController:picker animated:YES completion:nil];
            return;
        }

        UIDocumentPickerViewController *picker =
            [[UIDocumentPickerViewController alloc] initForOpeningContentTypes:@[UTTypeItem]
                                                                          asCopy:YES];
        picker.allowsMultipleSelection = NO;
        picker.delegate = delegate;
        [top presentViewController:picker animated:YES completion:nil];
    });
}

void dd_ios_save_document(int kind, const char *name, const uint8_t *data, size_t len) {
    NSString *fileName = name == NULL ? @"file" : [NSString stringWithUTF8String:name];
    fileName = fileName.lastPathComponent;
    if (fileName.length == 0) {
        fileName = @"file";
    }
    NSData *bytes = [NSData dataWithBytes:data length:len];

    dispatch_async(dispatch_get_main_queue(), ^{
        DDIosPicker *delegate = [DDIosPicker shared];
        gPickerDelegate = delegate;
        gPendingKind = kind;
        gSaving = YES;
        [delegate clearTemporaryFile];

        UIViewController *top = [delegate topViewController];
        if (top == nil) {
            dd_ios_picker_error("画面が見つかりません");
            return;
        }

        NSString *path = [NSTemporaryDirectory() stringByAppendingPathComponent:fileName];
        NSError *error = nil;
        if (![bytes writeToFile:path options:NSDataWritingAtomic error:&error]) {
            NSString *message = error.localizedDescription ?: @"一時ファイルを作成できませんでした";
            dd_ios_picker_error(message.UTF8String);
            return;
        }

        gTemporaryURL = [NSURL fileURLWithPath:path];
        UIDocumentPickerViewController *picker =
            [[UIDocumentPickerViewController alloc] initForExportingURLs:@[gTemporaryURL]
                                                                  asCopy:YES];
        picker.delegate = delegate;
        [top presentViewController:picker animated:YES completion:nil];
    });
}
