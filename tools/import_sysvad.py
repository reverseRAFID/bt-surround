"""One-time import of Microsoft's SysVAD sample into driver/, trimmed to a single speaker.

Usage: python tools/import_sysvad.py <path to Windows-driver-samples/audio/sysvad> <repo>/driver
"""
import os, re, shutil, sys, uuid

src, dst = sys.argv[1], sys.argv[2]
os.makedirs(dst, exist_ok=True)

# shared sources at the sysvad root
for f in os.listdir(src):
    if f.lower().endswith((".cpp", ".h")):
        shutil.copy2(os.path.join(src, f), dst)
shutil.copytree(os.path.join(src, "EndpointsCommon"), os.path.join(dst, "EndpointsCommon"),
                ignore=shutil.ignore_patterns("x64", "ARM64", "*.user"), dirs_exist_ok=True)

vad = os.path.join(dst, "BtSurroundVad")
os.makedirs(vad, exist_ok=True)
tas = os.path.join(src, "TabletAudioSample")
for f in os.listdir(tas):
    p = os.path.join(tas, f)
    if os.path.isdir(p) or f.lower().endswith(".inx"):
        continue  # build output; Microsoft's INFs are replaced by ours
    name = f.replace("TabletAudioSample", "BtSurroundVad")
    shutil.copy2(p, os.path.join(vad, name))

def edit(path, fn, enc="utf-8-sig"):
    with open(path, encoding=enc, newline="") as fh:
        s = fh.read()
    s2 = fn(s)
    assert s2 != s, f"no change in {path}"
    with open(path, "w", encoding=enc, newline="") as fh:
        fh.write(s2)

drop_defs = lambda s: s.replace(";SYSVAD_BTH_BYPASS;SYSVAD_USB_SIDEBAND", "")

def vcx(s):
    s = drop_defs(s)
    s = s.replace("<TargetName>TabletAudioSample</TargetName>", "<TargetName>BtSurroundVad</TargetName>")
    s = s.replace("TabletAudioSample.rc", "BtSurroundVad.rc")
    s = re.sub(r"<ProjectGuid>\{[^}]+\}</ProjectGuid>", "<ProjectGuid>{%s}</ProjectGuid>" % str(uuid.UUID("6b1f0e2a-6c3d-4b8e-9a51-2f7d3c4e5a60")).upper(), s)
    return s

edit(os.path.join(vad, "BtSurroundVad.vcxproj"), vcx)
edit(os.path.join(dst, "EndpointsCommon", "EndpointsCommon.vcxproj"), drop_defs)

def pairs(s):
    s = re.sub(r"PENDPOINT_MINIPAIR  g_RenderEndpoints\[\] = \s*\{[^}]*\};",
               "PENDPOINT_MINIPAIR  g_RenderEndpoints[] = \n{\n    &SpeakerMiniports,   // BT Surround: the only endpoint\n};", s)
    s = re.sub(r"PENDPOINT_MINIPAIR  g_CaptureEndpoints\[\] = \s*\{[^}]*\};\s*#define g_cCaptureEndpoints \(SIZEOF_ARRAY\(g_CaptureEndpoints\)\)",
               "PENDPOINT_MINIPAIR  g_CaptureEndpoints[] = \n{\n    NULL,               // BT Surround: no capture endpoints\n};\n\n#define g_cCaptureEndpoints 0", s)
    return s

edit(os.path.join(vad, "minipairs.h"), pairs)
print("imported into", dst)
