"""Build both macOS slices, sign the bundle locally, and validate its structure."""
from pathlib import Path
import os, subprocess, sys, struct, tempfile, shutil, plistlib, json, re
root=Path(__file__).resolve().parents[1]
os.chdir(root)
native=sys.platform=='darwin'
build=root/'build'/'mac-studio'
build.mkdir(parents=True,exist_ok=True)
destination=build/'Huefletch.app'
def run(*args): subprocess.run(args,check=True)
zig=os.environ.get('ZIG','zig')
signer=os.environ.get('RCODESIGN','rcodesign')
def interfaces(tmp):
    # Link interfaces only. macOS supplies all implementations.
    objc='alloc autoreleaseReturnValue release retain autoreleasePoolPush autoreleasePoolPop retainAutoreleasedReturnValue unsafeClaimAutoreleasedReturnValue msgSend storeStrong retainBlock retainAutoreleaseReturnValue'
    libraries={
        'objc':['_objc_'+x for x in objc.split()]+['__objc_empty_cache','_OBJC_CLASS_$_NSObject','_OBJC_METACLASS_$_NSObject'],
        'CoreFoundation':['___CFConstantStringClassReference'],
        'Foundation':['_NSHomeDirectory']+['_OBJC_CLASS_$_NS'+x for x in 'Bundle Dictionary JSONSerialization UUID String Data FileManager Number Array'.split()],
        'AppKit':['_OBJC_CLASS_$_NS'+x for x in 'Alert Panel RunningApplication Menu ColorSpace OpenPanel ColorSampler SavePanel Application'.split()],
        'WebKit':['_OBJC_CLASS_$_WKWebView','_OBJC_CLASS_$_WKWebViewConfiguration']}
    libs=[]
    for name,symbols in libraries.items():
        path='/usr/lib/libobjc.A.dylib' if name=='objc' else f'/System/Library/Frameworks/{name}.framework/Versions/'+('C' if name in ('AppKit','Foundation') else 'A')+'/'+name
        tbd=tmp/('lib'+name+'.tbd')
        tbd.write_text("""--- !tapi-tbd
tbd-version: 4
targets: [ x86_64-macos, arm64-macos ]
install-name: '"""+path+"""'
exports:
  - targets: [ x86_64-macos, arm64-macos ]
    symbols: [ """+', '.join("'"+s+"'" for s in symbols)+""" ]
...
""")
        libs.append(tbd)
    return libs
def compile_mac(tmp,target):
    libs=['-framework','AppKit','-framework','WebKit'] if native else interfaces(tmp)
    parts=[]
    for cpu,arch in [(0x01000007,'x86_64'),(0x0100000c,'aarch64')]:
        binary=tmp/arch
        cmd=['xcrun','clang','-arch','arm64' if arch=='aarch64' else arch,'-mmacosx-version-min=14.0'] if native else [zig,'cc','-target',arch+'-macos.14.0','-DHF_CROSS']
        run(*cmd,'-Wl,-headerpad,0x1000','-Os','-g0','-fobjc-arc','-fblocks','MacStudio/main.m','MacStudio/bridge.c',*libs,'-o',binary)
        data=binary.read_bytes()
        magic,ctype,subtype,kind=struct.unpack_from('<IIII',data)
        assert (magic,ctype,kind)==(0xfeedfacf,cpu,2)
        parts.append((cpu,subtype,data))
    fat=bytearray(16384)
    struct.pack_into('>II',fat,0,0xcafebabe,2)
    for i,(cpu,subtype,data) in enumerate(parts):
        fat+=bytes(-len(fat)%16384)
        struct.pack_into('>IIIII',fat,8+20*i,cpu,subtype,len(fat),len(data),14)
        fat+=data
    target.write_bytes(fat)
    target.chmod(0o755)
def page():
    data=json.loads(Path('Shared/studio.json').read_text())
    routes=Path('Lightroom/Huefletch.lrplugin/StudioActions.lua').read_text()
    data['actions']=re.findall(r'^    (\w+) = ',routes,re.M)
    data['locals']=[p['id'] for p in json.loads(Path('Shared/parameters.json').read_text())['parameters'] if p['id'].startswith('local_')]
    data['controls']=[{k:p[k] for k in ('id','normal','coarse','label','maxDelta','section')} for p in json.loads(Path('Shared/parameters.json').read_text())['parameters'] if p['scope']=='develop' and not p['id'].startswith(('local_','huefletch.','Crop','PresetAmount')) and not p.get('enumerated')]
    return Path('MacStudio/Studio.html').read_text().replace('/*CONFIG*/',json.dumps(data,ensure_ascii=False))
if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=="--render":
        Path(sys.argv[2]).write_text(page())
        sys.exit()
    with tempfile.TemporaryDirectory(dir=build) as td:
        tmp=Path(td)
        app=tmp/'Huefletch.app'
        contents=app/'Contents'
        res=contents/'Resources'
        mac=contents/'MacOS'
        res.mkdir(parents=True);mac.mkdir()
        exe=mac/'HuefletchApp'
        compile_mac(tmp,exe)
        shutil.copytree('Lightroom/Huefletch.lrplugin',res/'Huefletch.lrplugin')
        shutil.copy('Resources/Huefletch.icns',res)
        shutil.copy('LICENSE',res)
        (res/'Studio.html').write_text(page())
        info=plistlib.loads(Path('Resources/Info.plist').read_bytes())
        info.update(CFBundleShortVersionString='0.10.0',CFBundleVersion='2',LSMultipleInstancesProhibited=True)
        (contents/'Info.plist').write_bytes(plistlib.dumps(info))
        if native:
            run('codesign','--force','--sign','-',app)
            run('codesign','--verify','--deep','--strict',app)
        else:
            run(signer,'sign',app)
            run(signer,"print-signature-info",exe)
        if destination.exists(): shutil.rmtree(destination)
        shutil.move(app,destination)
        print(destination)
