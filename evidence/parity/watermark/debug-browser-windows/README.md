# Windows Edge debug watermark reference

This is the frozen eight-case Windows Edge reference captured on December 12,
2026, using the unchanged Naive UI 2.45.3 UMD and Vue 3.5.34 assets frozen at the
December 11, 2026 reference cutoff. Only the harness adds debug and cross props.
The original 215 artifacts and their original artifact-manifest.json are copied
byte for byte into run-001. Nothing in run-001 was rewritten for relocation.
Original command paths remain their historical D:\apex locations.
The two official runtime assets are Naive UMD and Vue UMD. index.html and
reference.css are the original reference harness. provenance contains raw
copies of the prior source-identity.json and package-lock.json, with their
original SHA256 pins checked by the auditor. Historical paths and URLs inside
those records are not resolved or fetched during an audit.

The source manifest SHA256 is
062d197dbdb62e41f12a50c27368f9d5a342ae02a055767d669b9f8be94ab162.
The 215 artifacts total 3,891,429 bytes; the manifest adds 38,327 bytes.
The viewport was 560 by 360 CSS pixels at DPR 1.5. Each tile is 48 by 48
physical pixels and each frame PNG is 480 by 288 physical pixels.

The reference records eight debug cases and 37 successful original CLI commands.
PNG bytes, mounted data URIs, browser-decoded RGBA, alpha histograms and summary
counts can be checked offline. The observed nonzero-alpha counts, in cases.json
order, are 0, 188, 122, 188, 188, 188, 188, 188. The corresponding maximum-alpha
values are 0, 127, 127, 127, 191, 191, 191, 127. The +/-90-degree and cross-empty
tiles are identical; alpha-zero and newline-zero tiles are identical.

The Popen-owned server PID 47900 was waited and recorded exit code 1. The
recorded netstat command returned 0 and its retained filtered local-port rows
contain zero matches and zero LISTENING rows for port 18774. The full netstat
stdout was not retained; only its digest was recorded, so an offline auditor
cannot independently repeat filtering of the full output. Both recorded CLI
session lists are empty. These are frozen observations, not current process,
socket, or browser-session checks.

The initial finalizer failed because its socket observation was 10035 while
its assertion expected 10061. preparation-failures/finalizer-initial.py,
preparation-failures/initial-failure.json and the initial final-checks directory
are preserved unchanged. That first attempt is not counted as cleanup success.
The original browser console includes one favicon.ico HTTP 404; per-capture
harness errors are empty. FontFaceSet.check does not identify the Canvas font
file actually used.

This reference does not establish Apex pixel parity, native behavior, physical
display acceptance, or FPS acceptance. Complete goals remain 0/3. No complete
Naive parity or product acceptance is assigned by the archive audit.

audit.py requires Python 3.12 or newer and uses only the standard library.
Worktree mode reads actual
filesystem bytes. Index and HEAD modes read actual Git entries and blobs using
read-only git commands. It does not substitute candidate files for missing
formal entries, simulate Git, execute old helpers, collect browser data, start
servers, or contact the network. It prints JSON to stdout and returns 1 for any
failure. Run it with python -B to avoid bytecode writes.
Git storage environment overrides are rejected, replace refs are disabled,
and HEAD enumeration uses the captured commit OID.

archive-seal.json is the fixed manifest outside run-001. It includes the original
216 files, this README, mapping.json, audit.py, and two provenance records,
for 221 entries. Supply
its independently retained SHA256 with --seal-sha256; the seal does not hash
itself. The enclosing proposed package retains that pin and concrete install
and audit steps. Installing files, staging them, and committing them are root
actions. A candidate worktree pass does not imply those actions occurred.
