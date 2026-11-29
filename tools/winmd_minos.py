#!/usr/bin/env python3
"""从 Windows.Win32.winmd 提取 (dll, 函数) -> 最低系统版本（SupportedOSPlatformAttribute）。
输出 JSON：{"kernel32.dll": {"CreateFileW": "windows5.1.2600" | null}}；null = 元数据未标注。
用途：验收时检查 exe 导入表（以及动态加载的符号清单）是否超出 Win7（windows6.1）。"""
import sys, json, dnfile

def s_get(pe, idx):
    v = pe.net.strings.get(idx)
    return v if isinstance(v, str) else v.value if hasattr(v, 'value') else str(v)

def b_get(pe, idx):
    v = pe.net.blobs.get(idx)
    return bytes(v.value if hasattr(v, 'value') else v)

def ser_string(b):
    if len(b) < 3 or b[0:2] != b'\x01\x00': return None
    i = 2; n = b[i]
    if n == 0xFF: return None
    if n & 0x80 == 0: ln = n; i += 1
    elif n & 0xC0 == 0x80: ln = ((n & 0x3F) << 8) | b[i+1]; i += 2
    else: ln = ((n & 0x1F) << 24) | (b[i+1] << 16) | (b[i+2] << 8) | b[i+3]; i += 4
    return b[i:i+ln].decode('utf-8', 'replace')

def main(path, out):
    pe = dnfile.dnPE(path, clr_lazy_load=True); t = pe.net.mdtables
    typeref_names = {i+1: s_get(pe, r.struct.TypeName_StringIndex) for i, r in enumerate(t.TypeRef)}
    target_mr = set()
    for i, r in enumerate(t.MemberRef):
        c = r.struct.Class_CodedIndex
        if (c & 7) == 1 and typeref_names.get(c >> 3) == 'SupportedOSPlatformAttribute':
            target_mr.add(i + 1)
    minos = {}
    for r in t.CustomAttribute:
        ty = r.struct.Type_CodedIndex
        if (ty & 7) != 3 or (ty >> 3) not in target_mr: continue
        par = r.struct.Parent_CodedIndex
        if (par & 31) != 0: continue  # 0 = MethodDef
        minos[par >> 5] = ser_string(b_get(pe, r.struct.Value_BlobIndex))
    modref = {i+1: s_get(pe, r.struct.Name_StringIndex).lower() for i, r in enumerate(t.ModuleRef)}
    res = {}
    for r in t.ImplMap:
        mf = r.struct.MemberForwarded_CodedIndex
        if (mf & 1) != 1: continue
        dll = modref.get(r.struct.ImportScope_Index, '?')
        if not dll.endswith('.dll'): dll += '.dll'
        res.setdefault(dll, {})[s_get(pe, r.struct.ImportName_StringIndex)] = minos.get(mf >> 1)
    json.dump(res, open(out, 'w'), indent=0, sort_keys=True)
    tot = sum(len(v) for v in res.values()); ann = sum(1 for v in res.values() for x in v.values() if x)
    print(f"dlls={len(res)} functions={tot} annotated={ann}")
    for f in ['GetSystemTimePreciseAsFileTime','WaitOnAddress','GetDpiForWindow','SetProcessDpiAwarenessContext','DwmSetWindowAttribute','DwmFlush','AcquireSRWLockExclusive','GetTickCount64','SetThreadDescription','StretchDIBits','ProcessPrng']:
        for d,v in res.items():
            if f in v: print(f"  {d}!{f} -> {v[f]}")
main(sys.argv[1], sys.argv[2])
