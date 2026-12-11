"""Read-only PE/MSF evidence cross-check; never load or execute the target."""
import collections
import hashlib
import json
import math
import struct
import uuid
from pathlib import Path

ROOT = Path("D:/apex/target/reference/release-size-79431f1")
OUT = Path("D:/apex/target/reference/release-size-2026-12-11-79431f1")
exe = ROOT / "apex-workbench.exe"
pdb_path = ROOT / "apex_workbench.pdb"
data = exe.read_bytes()

def need(blob, off, size):
    if off < 0 or size < 0 or off + size > len(blob):
        raise ValueError(f"Out-of-bounds range {off}+{size}/{len(blob)}")

def unpack(fmt, blob, off):
    need(blob, off, struct.calcsize(fmt))
    return struct.unpack_from(fmt, blob, off)

def cstring(blob, off, end):
    need(blob, off, end-off)
    pos = blob.find(b"\0", off, end)
    if pos < 0:
        raise ValueError("Unterminated string")
    return blob[off:pos].decode("utf-8", errors="replace"), pos+1

assert data[:2] == b"MZ"
pe = unpack("<I", data, 0x3c)[0]
assert data[pe:pe+4] == b"PE\0\0"
machine, count, timestamp, symoff, symcount, optsize, flags = unpack("<HHIIIHH", data, pe+4)
opt = pe+24
assert unpack("<H", data, opt)[0] == 0x20b
size_headers = unpack("<I", data, opt+60)[0]
image_base = unpack("<Q", data, opt+24)[0]
sections = []
for idx in range(count):
    off = opt + optsize + 40*idx
    need(data, off, 40)
    name, vsize, rva, rawsize, rawoff = unpack("<8sIIII", data, off)
    name = name.rstrip(b"\0").decode("ascii")
    need(data, rawoff, rawsize)
    sections.append({"index":idx+1,"name":name,"virtual_bytes":vsize,"rva":rva,
        "raw_bytes":rawsize,"file_offset":rawoff,"raw_sha256":hashlib.sha256(data[rawoff:rawoff+rawsize]).hexdigest(),
        "file_percent":rawsize*100/len(data),"padding_upper_bound":max(0,rawsize-vsize)})
ranges = sorted((s["file_offset"],s["file_offset"]+s["raw_bytes"]) for s in sections if s["raw_bytes"])
cursor = size_headers
gaps = []
for start,end in ranges:
    if start < cursor: raise ValueError("Overlapping raw section ranges")
    if start > cursor: gaps.append({"offset":cursor,"bytes":start-cursor})
    cursor = end
overlay = len(data)-cursor
assert size_headers + sum(s["raw_bytes"] for s in sections) + sum(g["bytes"] for g in gaps) + overlay == len(data)

def rva_offset(rva, size=1):
    candidates = []
    for s in sections:
        delta = rva-s["rva"]
        if delta >= 0 and delta+size <= s["raw_bytes"]:
            candidates.append(s["file_offset"]+delta)
    if len(candidates) != 1: raise ValueError(f"Ambiguous/unmapped RVA {rva:x}+{size}")
    return candidates[0]

directories = [dict(index=i,rva=rva,bytes=size) for i in range(16) for rva,size in [unpack("<II",data,opt+112+8*i)]]
debug = []
cv = None
pogo = []
debug_dir = directories[6]
if debug_dir["bytes"]:
    assert debug_dir["bytes"] % 28 == 0
    start = rva_offset(debug_dir["rva"],debug_dir["bytes"])
    for i in range(debug_dir["bytes"]//28):
        chars,ts,major,minor,typ,size,rva,fileoff = unpack("<IIHHIIII",data,start+28*i)
        need(data,fileoff,size)
        payload=data[fileoff:fileoff+size]
        record=dict(type=typ,bytes=size,file_offset=fileoff,rva=rva)
        if typ == 2 and payload[:4] == b"RSDS":
            guid = str(uuid.UUID(bytes_le=payload[4:20]))
            age = unpack("<I",payload,20)[0]
            name,_ = cstring(payload,24,len(payload))
            cv = dict(guid=guid,age=age,pdb_path=name,payload_bytes=size)
            record["codeview"]=cv
        elif typ == 13:
            pos=4
            while pos < len(payload):
                address,length = unpack("<II",payload,pos)
                name,end=cstring(payload,pos+8,len(payload))
                pos=(end+3)&~3
                raw_matches=[s for s in sections if address>=s["rva"] and address-s["rva"]+length<=s["raw_bytes"]]
                virtual_matches=[s for s in sections if address>=s["rva"] and address-s["rva"]+length<=s["virtual_bytes"]]
                if length and len(virtual_matches)!=1: raise ValueError("Unmapped POGO virtual contribution")
                fileoff=raw_matches[0]["file_offset"]+address-raw_matches[0]["rva"] if len(raw_matches)==1 and length else None
                pogo.append(dict(name=name,rva=address,bytes=length,file_offset=fileoff,virtual_only=fileoff is None))
            record["pogo_signature_hex"]=payload[:4].hex()
        debug.append(record)
imports=[]
imp=directories[1]
if imp["bytes"]:
    pos=rva_offset(imp["rva"],imp["bytes"])
    for i in range(imp["bytes"]//20):
        desc=unpack("<IIIII",data,pos+20*i)
        if all(v==0 for v in desc): break
        name,_=cstring(data,rva_offset(desc[3]),len(data))
        imports.append(name)

pdb=pdb_path.read_bytes()
assert pdb[:32] == b"Microsoft C/C++ MSF 7.00\r\n\x1aDS\0\0\0"
blocksize,free_map,blocks,dirbytes,reserved,blockmap = unpack("<IIIIII",pdb,32)
assert blocksize >= 512 and blocksize <= 65536 and blocksize & (blocksize-1) == 0
assert blocks*blocksize == len(pdb)
dirblocks=(dirbytes+blocksize-1)//blocksize
need(pdb,blockmap*blocksize,dirblocks*4)
pages=unpack("<"+"I"*dirblocks,pdb,blockmap*blocksize)
directory=b"".join(pdb[p*blocksize:(p+1)*blocksize] for p in pages)[:dirbytes]
streamcount=unpack("<I",directory,0)[0]
sizes=unpack("<"+"I"*streamcount,directory,4)
pos=4+4*streamcount
streams=[]
for size in sizes:
    npages=0 if size == 0xffffffff else (size+blocksize-1)//blocksize
    pages=unpack("<"+"I"*npages,directory,pos) if npages else ()
    pos+=4*npages
    for page in pages:
        need(pdb,page*blocksize,blocksize)
    streams.append(None if size==0xffffffff else b"".join(pdb[p*blocksize:(p+1)*blocksize] for p in pages)[:size])
assert pos <= len(directory)
info=streams[1]
version,signature,age=unpack("<III",info,0)
pdb_guid=str(uuid.UUID(bytes_le=info[12:28]))
dbi=streams[3]
dbi_age=unpack("<I",dbi,8)[0]
public_stream=unpack("<H",dbi,16)[0]
symbol_stream=unpack("<H",dbi,20)[0]
modinfo_bytes,sec_contrib_bytes,secmap_bytes,fileinfo_bytes,typeserver_bytes=unpack("<iiiii",dbi,24)
symbols=streams[symbol_stream] if symbol_stream < len(streams) else None
symbol_types=collections.Counter()
public_names=[]
proc_sizes=[]
if symbols is not None:
    pos=0
    while pos < len(symbols):
        length,typ=unpack("<HH",symbols,pos)
        if length < 2: raise ValueError("Bad CodeView symbol length")
        end=pos+2+length
        need(symbols,pos,2+length)
        symbol_types[f"0x{typ:04x}"]+=1
        if typ == 0x110e:
            flags,address,section=unpack("<IIH",symbols,pos+4)
            name,_=cstring(symbols,pos+14,end)
            public_names.append(dict(section=section,offset=address,name=name,flags=flags))
        # S_LPROC32 / S_GPROC32 have an explicit length; public symbols do not.
        if typ in (0x110f,0x1110):
            codesize=unpack("<I",symbols,pos+16)[0]
            proc_sizes.append(codesize)
        pos=end
    assert pos == len(symbols)
(OUT/"pdb-public-symbols.tsv").write_text("section\toffset\tflags\tname\n"+"".join(f'{s["section"]}\t{s["offset"]}\t{s["flags"]}\t{s["name"]}\n' for s in public_names),encoding="utf-8")
result={
 "method":"Static Python struct/hashlib PE+MSF7 cross-check; no target execution",
 "original_target":"D:/apex/target/release/apex-workbench.exe",
 "snapshot":{"path":str(exe),"bytes":len(data),"sha256":hashlib.sha256(data).hexdigest()},
 "machine":machine,"image_base":image_base,"coff_symbol_count":symcount,
 "partition":{"headers_bytes":size_headers,"sections":sections,"gaps":gaps,"overlay_bytes":overlay,
  "total_accounted_bytes":size_headers+sum(s["raw_bytes"] for s in sections)+sum(g["bytes"] for g in gaps)+overlay},
 "directories":directories,"debug":debug,"pogo_contributions":pogo,
 "imports":{"dll_count":len(imports),"dll_names":imports,
  "limitation":"Import metadata does not measure statically linked crate bytes, delayed dynamic loads, or runtime dependency closure"},
 "pdb":{"path":str(pdb_path),"bytes":len(pdb),"sha256":hashlib.sha256(pdb).hexdigest(),
  "block_bytes":blocksize,"stream_count":streamcount,
  "info":{"version":version,"guid":pdb_guid,"age":age},
  "matches_codeview_identity":cv is not None and cv["guid"]==pdb_guid and cv["age"]==age,
  "dbi":{"age":dbi_age,"public_stream":public_stream,"symbol_record_stream":symbol_stream,
   "module_info_bytes":modinfo_bytes,"section_contribution_bytes":sec_contrib_bytes,
   "section_map_bytes":secmap_bytes,"file_info_bytes":fileinfo_bytes,"type_server_bytes":typeserver_bytes},
  "symbol_records":{"counts":dict(symbol_types),"public_count":len(public_names),
   "explicit_procedure_size_count":len(proc_sizes),"explicit_procedure_size_total":sum(proc_sizes)},
  "public_symbol_inventory":"pdb-public-symbols.tsv",
  "limitations":["GUID/age matching is identity metadata, not cryptographic authentication of the relationship.",
   "Public symbol names/starts do not supply reliable function ends or exact per-crate code/data byte ownership."]},
 "limitations":["Raw section sizes partition the file; virtual sizes do not measure file bytes.",
  "POGO debug group ranges identify linker contributions and are not proof that profile-guided optimization was enabled.",
  "Unwind metadata and relocations are observed data structures, not safely removable padding.",
  "This analysis describes only the old 79431f1 release snapshot; current/future rebuilt artifacts require new identity."],
}
(OUT/"pe-pdb-partition.json").write_text(json.dumps(result,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
print(json.dumps({k:result[k] for k in ("snapshot","partition","imports","pdb")},indent=2,ensure_ascii=False))
print(json.dumps({"pogo":pogo,"codeview":cv},indent=2,ensure_ascii=False))

