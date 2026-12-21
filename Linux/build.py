"""Bundle the shared Studio, local preset maker and GTK host as a tarball and .deb."""
import json
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import tarfile
import tempfile
from core import FIELDS

here = Path(__file__).resolve().parent
root = here.parent
out = root/'build/linux'
version = (root/'VERSION').read_text().strip()
out.mkdir(parents=True, exist_ok=True)


def render():
    page = runpy.run_path(str(root/'MacStudio/build.py'))['page']()
    keys = json.loads((root/'Shared/fixtures/standard-layout.json').read_text())['develop']['dial']
    extra = (here/'presets.js').read_text().replace('/*KEYS*/', json.dumps({k: keys[k] for k in FIELDS}))
    css = """
    nav {flex-wrap:wrap; gap:0 14px}
    .rail {display:grid;grid-template-columns:18px 24px 92px 1fr 49px;align-items:center;gap:6px;padding:4px 2px;border-bottom:1px solid var(--line)}
    .rail label{margin:0;font-size:13px}.rail input{accent-color:var(--accent);padding:0}
    .rail output{text-align:right;font:14px monospace}
    .rail kbd{padding:2px 4px;text-align:center;border:1px solid var(--line);border-radius:4px;background:var(--surface)}
    .held kbd,.included output,.included label{color:var(--accent)}
    .held{background:#433526}
    footer{position:sticky;bottom:0;z-index:4}
    """
    def replace(old, new):
        nonlocal page
        assert page.count(old) == 1, old
        page = page.replace(old, new)
    replace('</style>', css+'</style>')
    replace('<main>', '<main>'+(here/'presets.html').read_text())
    replace("buttons('tabs',['Grade'", "buttons('tabs',['XMP','Grade'")
    replace("show('edit',tab!=='Actions'", """dropDial();show('maker',tab==='XMP');
 if(tab==='XMP')note('Offline preset editor. Use Setup for a remote Lightroom connection.');
 show('edit',tab!=='XMP'&&tab!=='Actions'""")
    replace("refreshProfile();select('Grade');", extra+"\nrefreshProfile();select('XMP');")
    replace("if(e.key==='Escape'){bind=false;", "if(e.key==='Escape'&&tab==='XMP'){dropDial();return} if(e.key==='Escape'){bind=false;")
    replace("if(bind){", "if(tab==='XMP')return; if(bind){")
    replace("linked?'Linked':'Unlinked'", "tab==='XMP'?'Offline':linked?'Linked':'Unlinked'")
    replace("Keep only one Huefletch companion running.", "Use the connection instructions in the Linux guide.")
    replace("Quit Lightroom and Lumerist, then install the included plugin. Open Classic with a test catalog and select one photo in Develop.",
            "Run the plug-in on a Mac or Windows host. Quit the other companion, forward ports 50650 and 50651 over SSH, then select a private copy of the host’s bridge-token file. The token stays in memory for this session.")
    replace("Install plugin", "Choose token…")
    replace("Sample color", "Choose color…")
    replace("Lightroom preset files stay on this Mac.", "Lightroom presets stay on the host.")
    return page.replace("Huefletch Mac", "Huefletch Linux")


def build():
    with tempfile.TemporaryDirectory(dir=out) as td:
        base = Path(td)
        app = base/'usr/share/huefletch'
        app.mkdir(parents=True)
        for file in ('core.py','huefletch.py','README.md'):
            shutil.copyfile(here/file, app/file)
        shutil.copyfile(root/'LICENSE',app/'LICENSE')
        shutil.copyfile(root/'Resources/Icon/icon-1024.png',app/'huefletch.png')
        (app/'Studio.html').write_text(render())
        actions = (root/'Lightroom/Huefletch.lrplugin/StudioActions.lua').read_text()
        (app/'actions.json').write_text(json.dumps(re.findall(r'^    (\w+) = ',actions,re.M)))
        launch = app/'huefletch'
        launch.write_text('#!/bin/sh\nexec /usr/bin/python3 -B "$(dirname "$(readlink -f "$0")")/huefletch.py"\n')
        launch.chmod(0o755)
        with tarfile.open(out/f'Huefletch-{version}-linux.tar.gz','w:gz') as tar:
            tar.add(app,arcname='Huefletch')
        (base/'usr/bin').mkdir()
        (base/'usr/bin/huefletch').symlink_to('../share/huefletch/huefletch')
        (base/'usr/share/applications').mkdir()
        (base/'usr/share/applications/huefletch.desktop').write_text(
            '[Desktop Entry]\nName=Huefletch Studio\nType=Application\nExec=huefletch\n'
            'Icon=/usr/share/huefletch/huefletch.png\nCategories=Graphics;Photography;\nTerminal=false\n')
        (base/'DEBIAN').mkdir()
        (base/'DEBIAN/control').write_text(f"""Package: huefletch
Version: {version.replace('-', '~')}
Section: graphics
Priority: optional
Architecture: all
Maintainer: Huefletch contributors <111618947+a45674567@users.noreply.github.com>
Depends: python3 (>= 3.10), python3-gi, gir1.2-gtk-3.0, gir1.2-webkit2-4.1, libwebkit2gtk-4.1-0 (>= 2.40)
Description: Huefletch Studio for Linux
 Create XMP presets offline or use a forwarded Lightroom Classic plug-in.
""")
        for p in [base, *base.rglob('*')]:
            if not p.is_symlink():
                p.chmod(0o755 if p.is_dir() or p == launch else 0o644)
        subprocess.run(['dpkg-deb','--build','--root-owner-group',base,
                        out/f'Huefletch-{version}-linux-all.deb'], check=True)


if __name__ == '__main__':
    build()
