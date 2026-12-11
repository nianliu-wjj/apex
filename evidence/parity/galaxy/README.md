# Galaxy · Atlas §53 逐样例台账

[`catalog.sha256`](catalog.sha256) 记录 3,802 个独立样例路径及各自原始 HTML 的 SHA-256。固定参考为 [`uiverse-io/galaxy@adbd2ad`](https://github.com/uiverse-io/galaxy/tree/adbd2adde0a299a3956ea288fb444ec01891ca41)，Git tree `197355bfd19bbddc231840f9d8e64e8ddb0ffa2e`，MIT。11 类计数及 Atlas §53 明示的样例路径均匹配；Atlas 未给出原始 commit，不能宣称两个快照字节相同。

| 分类 | 样例 |
| --- | ---: |
| Buttons | 1,231 |
| Cards | 726 |
| loaders | 718 |
| Toggle-switches | 260 |
| Inputs | 226 |
| Forms | 180 |
| Checkboxes | 171 |
| Patterns | 103 |
| Radio-buttons | 102 |
| Tooltips | 62 |
| Notifications | 23 |

复跑清单核对（从仓库根目录；原始 ZIP 不提交、不进发行包）：

```powershell
New-Item -ItemType Directory -Force target/reference | Out-Null
$ref = 'adbd2adde0a299a3956ea288fb444ec01891ca41'
$zip = "target/reference/galaxy-$ref.zip"
Invoke-WebRequest "https://codeload.github.com/uiverse-io/galaxy/zip/$ref" -OutFile $zip
python -B scripts/audit-galaxy.py $zip
```

ZIP SHA-256：`4fad5b896f0b03f59c54667b3b6cec2ee8a7481e4e4e0350c9674f41ab87a321`。脚本只读归档，不加载样例页面或执行其代码。

## 复刻进度

**收录 3,802/3,802，原生候选 5/3,802，原生复刻验收通过 0/3,802。** 清单中的路径即验收 ID；没有验收记录的路径均待办。每项须记录 Apex 原生入口、与同一样例的视觉对照、适用状态和交互的测试及结果。共有实现不能省略独立样例记录。第二阶段的独立视觉、交互能力验收未开始。前五个候选已实测居中标签；在同一份回环参考页面上，可用 `playwright-cli run-code --filename <仓库绝对路径>/evidence/parity/galaxy/probe-platform-font.js --raw` 比较 Chrome 实际使用的系统字体（仅计算样式不能分辨 `sans-serif` 的实际字体）。

- [`Buttons/danilppzz_wet-ape-7.html`](danilppzz-wet-ape-7/README.md)：已有可运行原生候选和四态像素对照；圆角描边和键盘可见焦点已修复，已补 Windows 原生光标和 Enter/Space 事件证据，仍有字体、边缘像素及跨后端验收缺口。
- [`Buttons/AhSiber_great-gecko-98.html`](AhSiber-great-gecko-98/README.md)：已有原生斜体、悬停换色、五态截图与对应的点击/键盘离屏验证；字体位置、边缘像素及其他后端仍未验收。
- [`Buttons/mrhyddenn_cuddly-zebra-68.html`](mrhyddenn-cuddly-zebra-68/README.md)：已验证两态 sRGB 渐变、任意焦点模态的外描边和五态截图；亮字包围盒已对齐，字形与圆角的像素差异及原生后端仍待验收。
- [`Buttons/suda-code_unlucky-tiger-39.html`](suda-code-unlucky-tiger-39/README.md)：原生实现下压位移、外阴影和移动后的命中测试，已保存五态离屏截图与浏览器边界对照；字体、圆角、自动焦点描边与原生后端仍待验收。

- [`Buttons/amralashi_fat-mule-63.html`](amralashi-fat-mule-63/README.md)：原生实现四色渐变悬停变角，完成五态离屏对照与独立 DX12/Vulkan 渐变回读；字形、圆角、自动焦点描边及原生窗口仍待验收。

公共能力：[行高、多行标签居中与相对字重夹具](typography/README.md)，不计入样例通过数。
