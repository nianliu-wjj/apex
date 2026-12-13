import struct, sys, hashlib, json
p = sys.argv[1]
data = open(p, "rb").read()
pe = struct.unpack_from("<I", data, 0x3C)[0]
assert data[pe:pe+4] == b"PE\0\0", "not PE"
nsec = struct.unpack_from("<H", data, pe+6)[0]
optsz = struct.unpack_from("<H", data, pe+20)[0]
opt = pe + 24
magic = struct.unpack_from("<H", data, opt)[0]
pe32p = magic == 0x20B
subsys = struct.unpack_from("<H", data, opt + (68 if pe32p else 68))[0]
sec = opt + optsz
secs = []
for i in range(nsec):
    off = sec + i*40
    name = data[off:off+8].rstrip(b"\0").decode("ascii", "replace")
    vsize, vaddr, rsize, raddr = struct.unpack_from("<IIII", data, off+8)
    ch = struct.unpack_from("<I", data, off+36)[0]
    secs.append({"name": name, "virtual_size": vsize, "raw_size": rsize, "raw_ptr": raddr, "characteristics": hex(ch)})
total = len(data)
rawsum = sum(s["raw_size"] for s in secs)
out = {
  "path": p,
  "size_bytes": total,
  "sha256": hashlib.sha256(data).hexdigest(),
  "pe_offset": pe,
  "machine": hex(struct.unpack_from("<H", data, pe+4)[0]),
  "optional_magic": hex(magic),
  "subsystem": subsys,
  "sections": secs,
  "section_raw_sum": rawsum,
  "header_and_overlay": total - rawsum,
}
print(json.dumps(out, indent=2))
