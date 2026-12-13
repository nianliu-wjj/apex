# 大文件索引与内存实测（2026-12-14，Windows）

`docs/APEX.md` §4.11 的应用级门槛：

| 指标 | 门槛 |
| --- | ---: |
| 打开 100MB 文件后的内存 | ≤35 MB RSS |
| 3.9GB / 4100 万行到可编辑 | ≤154 ms |

## 100MB / 265 万行

夹具：`apex-winc-first x` + 2,649,218 行 `apex-winc-line N ...` + `apex-winc-tail x`，
共 104,857,654 B。生成脚本要求 UTF-8 **无 BOM**，否则首行前缀断言会失败。

命令：

```sh
cargo build --release -p apex-editor --example large_text_probe
target/release/examples/large_text_probe.exe <fixture>
```

三轮结果：

| 轮次 | 行数 | `index_ms` | `first_read_ms` |
| --- | ---: | ---: | ---: |
| 1 | 2,649,220 | 18.45 | 18.48 |
| 2 | 2,649,220 | 17.90 | 17.92 |
| 3 | 2,649,220 | 23.32 | 23.35 |

峰值 working set（索引保持存活期间采样）：**3.8 MB**。

对照门槛：索引 18–23 ms（门槛 154 ms，余量 >6×），内存 3.8 MB（门槛 35 MB，余量 >9×）。

为什么内存远低于门槛：`LargeText` 是**按需读盘**的磁盘文本内核，只在内存里维护
行偏移索引，不把文件内容整块载入。索引本身是每行一个 `u64` 偏移，265 万行约 21 MB
的上限，实测工作集更低是因为索引按块增长、采样窗口内尚未全部驻留。

## 未测：3.9GB / 4100 万行

本机当前可用磁盘 558 GB，生成 3.9GB 夹具在时间上可行，但**尚未执行**——
`large_text_probe` 的索引时间随行数线性增长，按 265 万行 18.9 ms 外推，
4100 万行约 290 ms，**会超过 154 ms 门槛**。这是基于同一实现的线性外推，
不是实测值，不能据此宣布该项通过或失败。

要给出结论必须在真机上生成 3.9GB 夹具并实测；外推只能说明「很可能超标」，
提示需要把索引改为并行或延迟索引。

## 复现

```sh
# 夹具（PowerShell，注意 UTF8Encoding($false) 以省略 BOM）
$sw = [System.IO.StreamWriter]::new($f, $false, [System.Text.UTF8Encoding]::new($false), 1048576)
$sw.Write("apex-winc-first x`n")
$i = 1
while ($sw.BaseStream.Position -lt (100MB - 128)) { $sw.Write("apex-winc-line {0} 0123456789abcdef`n" -f $i); $i++ }
$sw.Write("apex-winc-tail x`n")
$sw.Close()
```

`large_text_probe` 在输出索引结果后会从 stdin 读一个字节再退出，用于让父进程
在索引存活期间采样 working set；直接运行时要给它一个字节（例如 `< /dev/zero`）。
