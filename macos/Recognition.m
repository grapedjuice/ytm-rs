// AppKit owns the status item and notification delegate for the app's lifetime.
#import <Cocoa/Cocoa.h>
#import <UserNotifications/UserNotifications.h>

@interface RecognitionControls : NSObject <UNUserNotificationCenterDelegate>
@property NSStatusItem *item;
@property NSPopover *panel;
@property NSString *historyPath, *titleText, *emptyText, *historyText;
@property NSMutableArray<NSDictionary *> *songs;
@property BOOL expanded;
@property void (*command)(const char *);
@end

static RecognitionControls *controls;

@implementation RecognitionControls
- (void)willLaunch:(NSNotification *)note {
    [[NSAppleEventManager sharedAppleEventManager] setEventHandler:self andSelector:@selector(openURL:reply:)
                                                    forEventClass:kInternetEventClass andEventID:kAEGetURL];
    if (NSBundle.mainBundle.bundleIdentifier)
        UNUserNotificationCenter.currentNotificationCenter.delegate = self;
}

- (void)openURL:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    NSString *url = [event paramDescriptorForKeyword:keyDirectObject].stringValue;
    if ([url isEqualToString:@"ytm-rs-recognition://listen"]) self.command(NULL);
}

- (void)start:(id)sender {
    [self.panel close];
    self.command(NULL);
}

- (void)openSong:(NSButton *)sender {
    [self.panel close];
    self.command(sender.identifier.UTF8String);
}

- (void)toggleHistory:(id)sender {
    self.expanded = !self.expanded;
    [self layoutPanel];
}

- (NSButton *)button:(NSString *)title action:(SEL)action {
    NSButton *button = [NSButton buttonWithTitle:title target:self action:action];
    button.bezelStyle = NSBezelStyleInline;
    button.bordered = NO;
    button.alignment = NSTextAlignmentLeft;
    button.lineBreakMode = NSLineBreakByTruncatingTail;
    return button;
}

- (void)layoutPanel {
    NSStackView *stack = [NSStackView new];
    stack.orientation = NSUserInterfaceLayoutOrientationVertical;
    stack.alignment = NSLayoutAttributeLeading;
    stack.spacing = 8;
    stack.edgeInsets = NSEdgeInsetsMake(12, 12, 12, 12);
    NSButton *listen = [self button:@"" action:@selector(start:)];
    listen.image = [NSImage imageWithSystemSymbolName:@"waveform.circle.fill" accessibilityDescription:self.titleText];
    listen.imageScaling = NSImageScaleProportionallyUpOrDown;
    [listen.widthAnchor constraintEqualToConstant:36].active = YES;
    [listen.heightAnchor constraintEqualToConstant:36].active = YES;
    [listen setAccessibilityLabel:self.titleText];
    NSString *subtitle = self.songs.firstObject[@"title"] ?: self.emptyText;
    NSString *heading = self.expanded ? self.titleText : [NSString stringWithFormat:@"%@\n%@", self.titleText, subtitle];
    NSButton *header = [self button:heading action:@selector(toggleHistory:)];
    header.cell.wraps = YES;
    header.font = [NSFont boldSystemFontOfSize:14];
    header.toolTip = self.historyText;
    [header.widthAnchor constraintEqualToConstant:228].active = YES;
    [stack addArrangedSubview:[NSStackView stackViewWithViews:@[listen, header]]];
    if (self.expanded) {
        [stack addArrangedSubview:[NSTextField labelWithString:self.songs.count ? self.historyText : self.emptyText]];
        for (NSDictionary *song in self.songs) {
            NSString *line = [NSString stringWithFormat:@"%@ — %@", song[@"title"], song[@"artist"]];
            NSButton *button = [self button:line action:@selector(openSong:)];
            button.identifier = song[@"id"];
            button.toolTip = line;
            [button.widthAnchor constraintEqualToConstant:272].active = YES;
            [stack addArrangedSubview:button];
        }
    }
    NSViewController *controller = [NSViewController new];
    controller.view = stack;
    self.panel.contentViewController = controller;
    self.panel.contentSize = stack.fittingSize;
}

- (void)showPanel:(NSButton *)sender {
    if (self.panel.shown) {
        [self.panel close];
        return;
    }
    self.expanded = NO;
    [self layoutPanel];
    [self.panel showRelativeToRect:sender.bounds ofView:sender preferredEdge:NSRectEdgeMinY];
}

- (void)userNotificationCenter:(UNUserNotificationCenter *)center willPresentNotification:(UNNotification *)note
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions))done {
    done(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList);
}

- (void)userNotificationCenter:(UNUserNotificationCenter *)center didReceiveNotificationResponse:(UNNotificationResponse *)response
         withCompletionHandler:(void (^)(void))done {
    NSString *track = response.notification.request.content.userInfo[@"track"];
    if ([response.actionIdentifier isEqual:UNNotificationDefaultActionIdentifier] && track.length)
        self.command(track.UTF8String);
    done();
}
@end

void recognition_install(void (*command)(const char *)) {
    controls = [RecognitionControls new];
    controls.command = command;
    [[NSNotificationCenter defaultCenter] addObserver:controls selector:@selector(willLaunch:)
                                                name:NSApplicationWillFinishLaunchingNotification object:nil];
}

void recognition_menu(const char *path, const char *title, const char *empty, const char *history) {
    controls.historyPath = @(path);
    controls.titleText = @(title);
    controls.emptyText = @(empty);
    controls.historyText = @(history);
    NSData *data = [NSData dataWithContentsOfFile:controls.historyPath];
    id saved = data ? [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL] : nil;
    controls.songs = [NSMutableArray new];
    if ([saved isKindOfClass:NSArray.class]) {
        for (id row in saved) {
            if ([row isKindOfClass:NSDictionary.class] && [row[@"id"] isKindOfClass:NSString.class] &&
                [row[@"title"] isKindOfClass:NSString.class] && [row[@"artist"] isKindOfClass:NSString.class])
                [controls.songs addObject:row];
            if (controls.songs.count == 8) break;
        }
    }
}

void recognition_set_menu_visible(bool visible) {
    if (!visible) {
        [controls.panel close];
        if (controls.item) [NSStatusBar.systemStatusBar removeStatusItem:controls.item];
        controls.item = nil;
        controls.panel = nil;
        return;
    }
    if (controls.item) return;
    controls.panel = [NSPopover new];
    controls.panel.behavior = NSPopoverBehaviorTransient;
    controls.item = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    NSStatusBarButton *button = controls.item.button;
    button.image = [NSImage imageWithSystemSymbolName:@"waveform.circle" accessibilityDescription:controls.titleText];
    button.toolTip = controls.titleText;
    button.target = controls;
    button.action = @selector(showPanel:);
}

void recognition_remember(const char *identifier, const char *title, const char *artist) {
    NSString *track = @(identifier);
    for (NSDictionary *row in controls.songs.copy)
        if ([row[@"id"] isEqual:track]) [controls.songs removeObject:row];
    [controls.songs insertObject:@{@"id":track, @"title":@(title), @"artist":@(artist)} atIndex:0];
    if (controls.songs.count > 8) [controls.songs removeLastObject];
    NSData *data = [NSJSONSerialization dataWithJSONObject:controls.songs options:0 error:NULL];
    [data writeToFile:controls.historyPath atomically:YES];
    if (controls.panel.shown) [controls layoutPanel];
}

void recognition_notify(const char *identifier, const char *title, const char *artist, const uint8_t *bytes, size_t len) {
    @autoreleasepool {
        if (!NSBundle.mainBundle.bundleIdentifier) return;
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = @(title);
        content.body = @(artist);
        content.userInfo = @{@"track": @(identifier)};
        NSURL *file = nil;
        if (len) {
            NSBitmapImageRep *image = [NSBitmapImageRep imageRepWithData:[NSData dataWithBytes:bytes length:len]];
            NSData *png = [image representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
            file = [[NSURL fileURLWithPath:NSTemporaryDirectory()] URLByAppendingPathComponent:
                    [NSUUID.UUID.UUIDString stringByAppendingPathExtension:@"png"]];
            if ([png writeToURL:file atomically:YES]) {
                UNNotificationAttachment *art = [UNNotificationAttachment attachmentWithIdentifier:@"cover" URL:file options:nil error:NULL];
                if (art) content.attachments = @[art];
            }
        }
        UNNotificationRequest *request = [UNNotificationRequest requestWithIdentifier:NSUUID.UUID.UUIDString content:content trigger:nil];
        UNUserNotificationCenter *center = UNUserNotificationCenter.currentNotificationCenter;
        [center requestAuthorizationWithOptions:UNAuthorizationOptionAlert completionHandler:^(BOOL granted, NSError *error) {
            if (error) NSLog(@"Recognition authorization: %@", error.localizedDescription);
            if (granted) {
                [center addNotificationRequest:request withCompletionHandler:^(NSError *failure) {
                    if (failure) NSLog(@"Recognition notification: %@", failure.localizedDescription);
                    if (file) [NSFileManager.defaultManager removeItemAtURL:file error:NULL];
                }];
            } else if (file) [NSFileManager.defaultManager removeItemAtURL:file error:NULL];
        }];
    }
}
