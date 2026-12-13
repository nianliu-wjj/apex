# apex-audio

音频层：RIFF/WAVE 解析、采样格式转换、采样率转换、声道映射、WSOLA 时间拉伸、多路混音与设备契约。

Apex 是原生渲染的 UI 框架，音频属于**参考框架的生态能力**（MyGo `audio/`、Viva `audio/`），不属于渲染主线，因此单独成 crate、默认不进入工作台产物。

## 模块作用

- **依赖**：仅 `thiserror`（`logging` feature 时加 `apex-log`）。无第三方编解码库、无平台音频后端。
- **被依赖**：目前无。设计上由宿主应用在需要播放提示音/语音时引入，平台后端通过 [`AudioDevice`] trait 注入。
- **边界**：只做「能保证正确的部分」——PCM WAV 与纯 Rust 的 DSP。压缩编码与真实设备驱动显式拒绝，不静默降级。

## 实现原理

### WAV 容器解析

`parse_wave` 走标准的 RIFF 块遍历：从偏移 12 开始，每块读 `4 字节 id + 4 字节小端长度 + 体`，长度为奇数时跳过一个填充字节。只识别三种块：

| 块 | 处理 |
| --- | --- |
| `fmt ` | 解析格式标签、声道、采样率、位深；`WAVE_FORMAT_EXTENSIBLE`（0xFFFE）从子格式 GUID 前两字节取真实标签 |
| `data` | 记录采样数据的字节区间 |
| `LIST` | 若子类型是 `INFO`，提取 `INAM`（标题）与 `IART`（作者），文本按 NUL 截断 |

缺少 `fmt ` 或 `data` 直接报 `Malformed`；任何块体越界报 `Truncated { offset, needed }`。压缩编码（ADPCM、MP3-in-WAV 等）返回 `UnsupportedCodec`，**不猜测、不产出噪声**。

```mermaid
flowchart TD
    A["bytes"] --> B{"前 12 字节是 RIFF....WAVE?"}
    B -->|否| X["UnsupportedContainer"]
    B -->|是| C["cursor = 12"]
    C --> D{"cursor + 8 <= len?"}
    D -->|否| G["校验 fmt / data 是否存在"]
    D -->|是| E["读 chunk id + len"]
    E --> F{"body_end <= len?"}
    F -->|否| X2["Truncated{offset, needed}"]
    F -->|是| H["按 id 分派:<br/>fmt → parse_fmt_chunk<br/>data → 记录区间<br/>LIST → parse_list_info"]
    H --> I["cursor = body_end + (len & 1)"]
    I --> D
    G --> J["decode_samples → Vec&lt;f32&gt; 交错"]
    J --> K["WaveFile{format, samples, title, artist}"]
```

采样解码统一转到 f32 域：U8 用 `(x - 128) / 128`，I16 用 `x / 32768`，I24 先符号扩展到 i32 再除 `8388608`，I32 除 `2147483648`，F32 直接读。24 位是唯一需要手工符号扩展的分支：`window[2] & 0x80` 决定填充字节是 `0xFF` 还是 `0x00`。

### 采样率转换

`resample` 用窗函数 sinc 插值，16 tap 每侧，窗函数是 Hann（`0.5 + 0.5·cos(πx)`，`|x| ≥ 1` 时为 0）。降采样时把窗按 `max(ratio, 1)` 展宽以避免混叠。每个输出帧对每个声道做加权和并除以权重归一化因子，防止边界处衰减。

```text
ratio   = source_rate / target_rate
scale   = max(ratio, 1)              // 降采样展宽窗
for target_frame:
    source_pos = target_frame * ratio
    base       = floor(source_pos)
    for tap in base-15 ..= base+16:
        d      = (source_pos - tap) / scale
        w      = hann(d / 16)
        acc   += sample[clamp(tap)] * w
        norm  += w
    out[target_frame] = acc / norm   // norm ≈ 0 时写 0，不产生 NaN
```

### 声道映射

三条规则，与常见播放器一致：

| 源 → 目标 | 行为 |
| --- | --- |
| 相同 | 原样返回 |
| 单声道 → N | 每个声道复制同一采样 |
| N → 单声道 | 全部声道取算术平均（不做 BS.775 的 LFE 衰减） |
| M → N（都 > 1） | 取前 N 个声道，不足补 0 |

### WSOLA 时间拉伸

变速不变调的关键是不做采样率转换，而是找最相似的拼接点后重叠相加：

1. `hop_out = round(frame_len × speed)`，`speed > 1` 输出更短；
2. 每个输出帧的理想输入位置 `ideal = out_pos × speed`；
3. 在 `[ideal - radius, ideal + radius]` 内按归一化互相关找与上一帧尾部最相似的起点；
4. 用 Hann 窗把该帧交叉淡化到输出；
5. 记录本帧后半段给下一帧做相似度匹配。

相关度按「各声道点积之和 / 权重数」归一化，避免长窗口因幅值大而系统性胜出。声道数上限 8：相关度计算是 O(channels × frame × radius)，多声道下代价过高，而界面/语音素材通常单声道或立体声。

### 混音器

`Voice` 持有一份交错采样与播放游标。`Mixer::mix(frames)` 对每个输出帧清零 scratch 缓冲、让所有声源混入、硬限幅到 `-1.0..=1.0`。

声像用**等功率法则**：`angle = (pan + 1) × π/4`，左右增益分别是 `cos(angle)` 与 `sin(angle)`，再乘 `√2` 归一到 1.0。这样声像居中时左右各 `√2/2 ≈ 0.707`，总功率与全左/全右一致，不会出现中间位置响度下降。

```mermaid
flowchart LR
    V1["Voice 1<br/>gain, pan, loop"] --> S["per-frame scratch<br/>(channels 个 f32)"]
    V2["Voice 2"] --> S
    V3["Voice N"] --> S
    S --> C["clamp(-1.0, 1.0)"]
    C --> O["out: frames × channels"]
```

### 设备契约

[`AudioDevice`] trait 五个方法：`open` / `write` / `played_frames` / `set_paused` / `close`。`NullDevice` 接受全部写入并推进计数器，供无头测试与 CI 使用——它与真实设备在**接口层**行为一致，但不产生声音、不消耗实时时间，因此不构成音频硬件验收。

## 功能清单

| 能力 | 入口 | 状态 |
| --- | --- | --- |
| RIFF/WAVE 解析 | `parse_wave` → `WaveFile` | ✅ PCM 8/16/24/32 位、float 32、EXTENSIBLE、LIST/INFO |
| 采样格式转换 | `WaveFile::encode_as` | ✅ U8/I16/I24/I32/F32 |
| 格式描述与校验 | `AudioFormat::new` | ✅ 采样率 1..=768000、声道 1..=32 |
| 采样率转换 | `resample` | ✅ 窗函数 sinc，16 tap |
| 声道映射 | `map_channels` | ✅ 见上表 |
| WSOLA 时间拉伸 | `time_stretch` / `WsolaConfig` | ✅ 音高不变 |
| 多路混音 | `Mixer` / `Voice` | ✅ 等功率声像、循环、完成检测 |
| 设备契约 | `AudioDevice` / `NullDevice` | ✅ |

**不做**：Vorbis / MP3 / FLAC / AAC / MP4 解码（返回 `UnsupportedCodec`）；真实音频后端（WASAPI / CoreAudio / ALSA）；环绕声渲染。

## 使用方式

```rust
use apex_audio::{
    AudioDevice, AudioFormat, Mixer, NullDevice, SampleFormat, Voice, parse_wave,
};

let bytes = std::fs::read("click.wav")?;
let wave = parse_wave(&bytes)?;

// 统一到浮点域后混音。
let mut mixer = Mixer::new(wave.format().as_float());
mixer.add(Voice::new(wave.samples().to_vec(), wave.format().channels())?.with_gain(0.8));

// 无头设备：接口一致但不发声。
let mut device = NullDevice::new(AudioFormat::new(48_000, 2, SampleFormat::F32)?);
device.open()?;
let block = mixer.mix(512);
device.write(&block)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

变调不变速的语音快放：

```rust
use apex_audio::{WsolaConfig, time_stretch};

let samples: Vec<f32> = /* 单声道 f32 */ vec![0.0; 44_100];
// 1.5 倍速，音高不变。
let faster = time_stretch(&samples, 1, 1.5, WsolaConfig::new(1024))?;
assert!(faster.len() < samples.len());
# Ok::<(), Box<dyn std::error::Error>>(())
```

## 测试验证

```sh
cargo test -p apex-audio --all-targets
cargo test -p apex-audio --doc
cargo clippy -p apex-audio --all-targets -- -D warnings
```

当前 19 个单测覆盖：格式范围校验与 24 位帧算术、WAV 的 16 位 PCM 与元数据解析、压缩编码拒绝、截断块拒绝、重采样的恒等/倍增/非法参数、声道映射四条规则、WSOLA 的快放/慢放/恒等/非法参数、混音求和与限幅、单声道展开、播完清理、循环不结束、设备未打开拒绝写入、暂停仍接受写入。

## 已知边界

- WAV 之外没有容器解析。`RIFF` 只按小端处理；RIFX（大端）会以 `UnsupportedContainer` 拒绝。
- 重采样是 16 tap 的短窗，对母带级素材的频响不足；面向的是界面音效与语音。
- WSOLA 的相似度搜索是 O(frame × radius)，每帧约 1024 × 256 次乘加；实时连续播放需要在音频线程或预渲染路径上使用。
- `NullDevice` 不消耗实时时间，因此不能用来验证延迟、缓冲下溢或设备切换。
