// Native Cocoa client. All catalog access stays in the serialized Lua worker.
#import "Mac.h"
#include "bridge.h"
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

static HFBridge bridge=HF_NEW;
static NSPanel *panel;
static WKWebView *view;
static NSColorSampler *sampler;
static NSString *token;
static dispatch_queue_t queue;
static BOOL busy;
static long serial;
static NSString *resource(NSString *file){
    return [[[NSBundle mainBundle] resourcePath] stringByAppendingPathComponent:file];
}
static NSString *homePath(NSString *relative){
    return [[NSHomeDirectory() stringByAppendingPathComponent:@"Library/Application Support"] stringByAppendingPathComponent:relative];
}
static NSString *getToken(void){
    NSString *dir=homePath(@"Huefletch");
    if(![[NSFileManager defaultManager] createDirectoryAtPath:dir withIntermediateDirectories:YES attributes:nil error:NULL])return nil;
    const char *path=[[dir stringByAppendingPathComponent:@"bridge-token"] UTF8String];
    char text[68]={0};
    int fd=open(path,O_RDONLY|O_NOFOLLOW);
    if(fd<0){
        unsigned char bytes[32];arc4random_buf(bytes,sizeof bytes);
        for(int i=0;i<32;i++)snprintf(text+2*i,3,"%02x",bytes[i]);
        fd=open(path,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600);
        if(fd<0)return nil;
        ssize_t n=write(fd,text,64);
        close(fd);
        if(n!=64)return nil;
    }else{
        struct stat st;
        if(fstat(fd,&st)||!S_ISREG(st.st_mode)||st.st_uid!=getuid()||(st.st_mode&077)){
            close(fd);return nil;
        }
        ssize_t n=read(fd,text,sizeof text-1);
        close(fd);
        if(n<64||n>66||strspn(text,"0123456789abcdefABCDEF")!=64||strspn(text+64,"\r\n")!=(size_t)n-64)return nil;
        text[64]=0;
    }
    return [NSString stringWithUTF8String:text];
}
static NSDictionary *parse(const char *s){
    if(!s)return nil;
    NSData *data=[[NSString stringWithUTF8String:s] dataUsingEncoding:4];
    id result=data?[NSJSONSerialization JSONObjectWithData:data options:0 error:NULL]:nil;
    return [result isKindOfClass:[NSDictionary class]]?result:nil;
}
static int matches(const char *line,long request){
    @autoreleasepool {
        NSDictionary *d=parse(line);
        return [d[@"version"] isKindOfClass:[NSNumber class]]&&[d[@"version"] longValue]==5&&
          [d[@"id"] isKindOfClass:[NSNumber class]]&&[d[@"id"] longValue]==request&&
          ( [@"ack" isEqual:d[@"kind"]] || [@"result" isEqual:d[@"kind"]] );
    }
}
static NSString *json(id obj){
    NSData *data=[NSJSONSerialization dataWithJSONObject:obj options:0 error:NULL];
    return data?[[NSString alloc] initWithData:data encoding:4]:nil;
}
static void finish(NSDictionary *value){
    busy=NO;
    NSString *code=[NSString stringWithFormat:@"window.hueReply(%@)",json(value)];
    [view evaluateJavaScript:code completionHandler:nil];
}
static void errorText(NSString *why){finish(@{@"error":why});}
static BOOL confirm(NSString *title,NSString *detail,NSString *button){
    NSAlert *alert=[NSAlert new];[alert setMessageText:title];[alert setInformativeText:detail];
    [alert addButtonWithTitle:button];[alert addButtonWithTitle:@"Cancel"];return [alert runModal]==1000;
}
static void install(void){
    if([[NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.adobe.LightroomClassicCC7"] count]||
       [[NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.adobe.LightroomClassicCC"] count]){
        errorText(@"Quit Lightroom Classic before installing.");return;
    }
    NSFileManager *files=[NSFileManager defaultManager];
    NSString *dir=homePath(@"Adobe/Lightroom/Modules");
    NSString *dest=[dir stringByAppendingPathComponent:@"Huefletch.lrplugin"];
    NSString *backupDir=homePath(@"Huefletch/plugin-backups");
    NSString *backup=[backupDir stringByAppendingPathComponent:[[NSUUID UUID] UUIDString]];
    NSString *stage=homePath([@"Huefletch/" stringByAppendingPathComponent:[[NSUUID UUID] UUIDString]]);
    BOOL exists=[files fileExistsAtPath:dest];
    if(!confirm(@"Install Huefletch for this user?",exists?@"Quit Lightroom first. The current Huefletch plugin will be backed up under Application Support/Huefletch/plugin-backups.":@"Quit Lightroom first. This installs the bundled plugin in Adobe/Lightroom/Modules.",@"Install")){
        errorText(@"Installation cancelled.");return;
    }
    if(![files createDirectoryAtPath:dir withIntermediateDirectories:YES attributes:nil error:NULL]||
       ![files createDirectoryAtPath:backupDir withIntermediateDirectories:YES attributes:nil error:NULL]||
       ![files copyItemAtPath:resource(@"Huefletch.lrplugin") toPath:stage error:NULL]||
       (exists&&![files moveItemAtPath:dest toPath:backup error:NULL])){
        errorText(@"Could not stage the plugin. Check file permissions.");return;
    }
    if(![files moveItemAtPath:stage toPath:dest error:NULL]){
        if(exists)[files moveItemAtPath:backup toPath:dest error:NULL];
        errorText(@"Installation failed. Check Modules and the backup folder.");return;
    }
    hf_close(&bridge);
    finish(@{@"message":@"Installed. Start Lightroom Classic, select one test photo in Develop and link."});
}

@interface HFStudioController:NSObject<WKScriptMessageHandler,NSApplicationDelegate,WKNavigationDelegate>
@end
@implementation HFStudioController
-(BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication*)app{return YES;}
-(void)webView:(WKWebView*)web decidePolicyForNavigationAction:(WKNavigationAction*)a decisionHandler:(void(^)(WKNavigationActionPolicy))handler{
    static BOOL loaded;
    if(loaded){handler(0);return;}
    loaded=YES;handler(1);
}
-(void)userContentController:(WKUserContentController*)controller didReceiveScriptMessage:(WKScriptMessage*)message{
    if(busy)return;
    busy=YES;
    NSDictionary *d=[message body];
    if(![d isKindOfClass:[NSDictionary class]]){errorText(@"Invalid command.");return;}
    id op=d[@"native"];
    if([@"install" isEqual:op]){install();return;}
    if([@"pick" isEqual:op]){
        sampler=[NSColorSampler new];
        [sampler showSamplerWithSelectionHandler:^(NSColor *picked){
            dispatch_async(dispatch_get_main_queue(), ^{
                NSColor *c=[picked colorUsingColorSpace:[NSColorSpace sRGBColorSpace]];
                if(c)finish(@{@"rgb":@[@([c redComponent]),@([c greenComponent]),@([c blueComponent])]});
                else errorText(@"No sample. Choose a channel manually.");
                sampler=nil;
            });
        }];return;
    }
    if([@"save" isEqual:op]||[@"load" isEqual:op]||[@"export" isEqual:op]||[@"import" isEqual:op]){
        NSString *file=homePath(@"Huefletch/mac-studio.json");
        if([@"export" isEqual:op]){
            NSSavePanel *p=[NSSavePanel savePanel];[p setNameFieldStringValue:@"Huefletch-Studio.json"];
            if([p runModal]!=1){errorText(@"Export cancelled.");return;}file=[[p URL] path];
        }
        if([@"import" isEqual:op]){
            NSOpenPanel *p=[NSOpenPanel openPanel];
            if([p runModal]!=1){errorText(@"Import cancelled.");return;}file=[[p URL] path];
        }
        if([@"save" isEqual:op]||[@"export" isEqual:op]){
            NSData *data=[NSJSONSerialization dataWithJSONObject:d[@"profile"] options:0 error:NULL];
            if(!data||[data length]>500000||![data writeToFile:file atomically:YES])errorText(@"Could not save profile.");
            else finish(@{@"message":@"Profile saved."});
        }else{
            struct stat st;
            if(stat([file UTF8String],&st)||st.st_size>500000||!S_ISREG(st.st_mode)){
                if([@"load" isEqual:op])finish(@{@"message":@"Welcome"});else errorText(@"Choose a Studio profile under 500 KB.");return;
            }
            NSData *data=[NSData dataWithContentsOfFile:file];
            id obj=data?[NSJSONSerialization JSONObjectWithData:data options:0 error:NULL]:nil;
            if(![obj isKindOfClass:[NSDictionary class]])errorText(@"Invalid profile.");else finish(@{@"profile":obj});
        }return;
    }
    if(!token){errorText(@"Could not open Huefletch’s private bridge token. Check the file permissions.");return;}
    if(!([@"command" isEqual:d[@"kind"]]||[@"query" isEqual:d[@"kind"]]||[@"ping" isEqual:d[@"kind"]])){
        errorText(@"Unsupported request.");return;
    }
    NSMutableDictionary *payload=[d mutableCopy];
    long request=++serial;
    payload[@"id"]=@(request);payload[@"version"]=@5;payload[@"token"]=token;
    NSString *wire=json(payload);
    dispatch_async(queue,^{@autoreleasepool {
        char *line=hf_exchange(&bridge,[wire UTF8String],matches,request);
        NSDictionary *answer=parse(line);
        free(line);
        dispatch_async(dispatch_get_main_queue(),^{
            if(answer)finish(answer);
            else errorText(@"Connection lost. Check Lightroom and the plugin before retrying.");
        });
    }});
}
@end

int main(void){
    @autoreleasepool{
        NSApplication *app=[NSApplication sharedApplication];[app setActivationPolicy:0];
        if([[NSRunningApplication runningApplicationsWithBundleIdentifier:@"io.github.ziago.lumerist"] count]||
           [[NSRunningApplication runningApplicationsWithBundleIdentifier:@"org.huefletch.classic"] count]>1){
            NSAlert *a=[NSAlert new];[a setMessageText:@"Quit the other Lightroom companion first."];[a runModal];return 1;
        }
        queue=dispatch_queue_create("org.huefletch.classic.io",DISPATCH_QUEUE_SERIAL);
        token=getToken();serial=arc4random_uniform(1000000000)+1;
        HFStudioController *controller=[HFStudioController new];[app setDelegate:controller];
        NSMenu *bar=[NSMenu new],*m=[NSMenu new],*edit=[[NSMenu alloc] initWithTitle:@"Edit"];
        [[bar addItemWithTitle:@"Huefletch" action:NULL keyEquivalent:@""] setSubmenu:m];
        [m addItemWithTitle:@"Quit Huefletch" action:@selector(terminate:) keyEquivalent:@"q"];
        [[bar addItemWithTitle:@"Edit" action:NULL keyEquivalent:@""] setSubmenu:edit];
        [edit addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
        [edit addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
        [edit addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
        [edit addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];
        [app setMainMenu:bar];
        NSRect frame={{0,0},{478,705}};
        panel=[[NSPanel alloc] initWithContentRect:frame styleMask:1|2|4|8|128 backing:2 defer:NO];
        [panel setTitle:@"Huefletch Studio"];[panel setHidesOnDeactivate:NO];[panel setFloatingPanel:YES];
        [panel setReleasedWhenClosed:NO];[panel setContentMinSize:(NSSize){365,430}];
        WKWebViewConfiguration *config=[WKWebViewConfiguration new];
        [[config userContentController] addScriptMessageHandler:controller name:@"huefletch"];
        view=[[WKWebView alloc] initWithFrame:frame configuration:config];
        [view setNavigationDelegate:controller];[panel setContentView:view];
        NSString *html=[[NSString alloc] initWithData:[NSData dataWithContentsOfFile:resource(@"Studio.html")] encoding:4];
        if(!html)return 2;
        [view loadHTMLString:html baseURL:nil];
        [panel center];[panel setFrameAutosaveName:@"StudioFrame"];[panel makeKeyAndOrderFront:nil];
        [app activateIgnoringOtherApps:YES];[app run];
    }
    return 0;
}
