// Small ABI declarations for cross-building. Use Apple's framework headers on macOS.
#ifdef HF_CROSS
#import <objc/NSObject.h>
typedef struct {double x,y;} NSPoint;
typedef struct {double width,height;} NSSize;
typedef struct {NSPoint origin; NSSize size;} NSRect;
@class NSString,NSData,NSURL,NSArray,NSDictionary,NSError,NSMenu,NSMenuItem,NSColor,NSColorSpace;
@interface NSString:NSObject
+(instancetype)stringWithUTF8String:(const char*)s;
+(instancetype)stringWithFormat:(NSString*)fmt,...;
-(NSString*)stringByAppendingPathComponent:(NSString*)path;
-(BOOL)isEqualToString:(NSString*)other;
-(const char*)UTF8String;
-(NSData*)dataUsingEncoding:(NSUInteger)encoding;
-(instancetype)initWithData:(NSData*)data encoding:(NSUInteger)encoding;
-(NSUInteger)length;
@end
@interface NSData:NSObject
+(instancetype)dataWithContentsOfFile:(NSString*)path;
-(BOOL)writeToFile:(NSString*)path atomically:(BOOL)flag;
-(NSUInteger)length;
@end
@interface NSNumber:NSObject
+(instancetype)numberWithLong:(long)value;
+(instancetype)numberWithDouble:(double)value;
+(instancetype)numberWithInt:(int)value;
-(long)longValue;
@end
@interface NSDictionary:NSObject
+(instancetype)dictionaryWithObjects:(const id[])o forKeys:(const id[])k count:(NSUInteger)n;
-(id)objectForKeyedSubscript:(id)key;
@end
@interface NSMutableDictionary:NSDictionary
-(void)setObject:(id)value forKeyedSubscript:(id)key;
@end
@interface NSArray:NSObject
+(instancetype)arrayWithObjects:(const id[])o count:(NSUInteger)n;
-(NSUInteger)count;
@end
@interface NSJSONSerialization:NSObject
+(id)JSONObjectWithData:(NSData*)data options:(NSUInteger)options error:(NSError**)error;
+(NSData*)dataWithJSONObject:(id)object options:(NSUInteger)options error:(NSError**)error;
@end
@interface NSBundle:NSObject
+(instancetype)mainBundle;
-(NSString*)resourcePath;
@end
@interface NSFileManager:NSObject
+(instancetype)defaultManager;
-(BOOL)fileExistsAtPath:(NSString*)path;
-(BOOL)createDirectoryAtPath:(NSString*)path withIntermediateDirectories:(BOOL)flag attributes:(NSDictionary*)attrs error:(NSError**)error;
-(BOOL)copyItemAtPath:(NSString*)src toPath:(NSString*)dst error:(NSError**)error;
-(BOOL)moveItemAtPath:(NSString*)src toPath:(NSString*)dst error:(NSError**)error;
@end
@interface NSUUID:NSObject
+(instancetype)UUID;
-(NSString*)UUIDString;
@end
extern NSString *NSHomeDirectory(void);
@interface NSRunningApplication:NSObject
+(NSArray*)runningApplicationsWithBundleIdentifier:(NSString*)bundle;
@end
@interface NSMenuItem:NSObject
-(void)setSubmenu:(NSMenu*)submenu;
@end
@interface NSMenu:NSObject
-(instancetype)initWithTitle:(NSString*)title;
-(NSMenuItem*)addItemWithTitle:(NSString*)title action:(SEL)action keyEquivalent:(NSString*)equivalent;
@end
@interface NSApplication:NSObject
+(instancetype)sharedApplication;
-(BOOL)setActivationPolicy:(NSInteger)policy;
-(void)setMainMenu:(NSMenu*)menu;
-(void)activateIgnoringOtherApps:(BOOL)flag;
-(void)run;
-(void)terminate:(id)sender;
-(void)setDelegate:(id)del;
@end
@interface NSPanel:NSObject
-(instancetype)initWithContentRect:(NSRect)frame styleMask:(NSUInteger)style backing:(NSUInteger)store defer:(BOOL)defer;
-(void)setTitle:(NSString*)title;
-(void)setFloatingPanel:(BOOL)flag;
-(void)setHidesOnDeactivate:(BOOL)flag;
-(void)setContentView:(id)view;
-(void)setContentMinSize:(NSSize)size;
-(void)setReleasedWhenClosed:(BOOL)flag;
-(void)center;
-(void)makeKeyAndOrderFront:(id)sender;
-(BOOL)setFrameAutosaveName:(NSString*)name;
@end
@interface NSAlert:NSObject
-(void)setMessageText:(NSString*)message;
-(void)setInformativeText:(NSString*)message;
-(id)addButtonWithTitle:(NSString*)title;
-(NSInteger)runModal;
@end
@interface NSURL:NSObject
-(NSString*)path;
@end
@interface NSSavePanel:NSObject
+(instancetype)savePanel;
-(void)setNameFieldStringValue:(NSString*)s;
-(NSInteger)runModal;
-(NSURL*)URL;
@end
@interface NSOpenPanel:NSSavePanel
+(instancetype)openPanel;
@end
@interface NSColorSpace:NSObject
+(instancetype)sRGBColorSpace;
@end
@interface NSColor:NSObject
-(NSColor*)colorUsingColorSpace:(NSColorSpace*)space;
-(double)redComponent;
-(double)greenComponent;
-(double)blueComponent;
@end
@interface NSColorSampler:NSObject
-(void)showSamplerWithSelectionHandler:(void(^)(NSColor *))block;
@end
@interface WKUserContentController:NSObject
-(void)addScriptMessageHandler:(id)handler name:(NSString*)name;
@end
@interface WKWebViewConfiguration:NSObject
-(WKUserContentController*)userContentController;
@end
@interface WKWebView:NSObject
-(instancetype)initWithFrame:(NSRect)frame configuration:(WKWebViewConfiguration*)config;
-(id)loadHTMLString:(NSString*)html baseURL:(NSURL*)url;
-(void)evaluateJavaScript:(NSString*)code completionHandler:(void(^)(id,NSError*))block;
-(void)setNavigationDelegate:(id)delegate;
@end
@interface WKScriptMessage:NSObject
-(id)body;
@end
@interface WKNavigationAction:NSObject
-(NSInteger)navigationType;
@end
typedef NSInteger WKNavigationActionPolicy;
@protocol WKNavigationDelegate @end
@protocol WKScriptMessageHandler @end
@protocol NSApplicationDelegate @end
#else
#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#endif
#import <dispatch/dispatch.h>
