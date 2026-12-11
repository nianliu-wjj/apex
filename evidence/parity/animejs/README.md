# Anime.js 5.0.0 · 时间轴定位差分

**状态：16 个原生轨道定位与总时长用例通过，不是全库兼容。** 参考 `docs/ui-docs/REA-ATLAS.md` §50：官方 npm `animejs@5.0.0`（MIT）。冻结包 `animejs-5.0.0.tgz` 的 SHA-256 为 `995e4a3ca40480ae195ba2cdc0e64eb7a914d912eb64712122f8f30382996100`，npm integrity 为 `sha512-2TpH4YlpqUT9PKELB54R323vwtPrh0FXQywZEMy4vbCPnMGVrqbaoA26elR1YKRUDWnMktzmMOtp4pPDIo7AsA==`。

- `<` / `<<` 以最近加入的轨道的结束 / 开始为锚点；不是时间上最晚结束的轨道，也不是第一条轨道。空时间轴的锚点为零。
- 独立 `+=` / `-=` 以时间轴的最大结束时间为锚点；还覆盖绝对整数毫秒、标签、标签及前一轨道的加减偏移。
- 正向 `stretch` 缩放轨道及标签；随后新增轨道使用缩放后的锚点。伸长到零不改变布局。Apex 自身的 `revert` 清空轨道后的时间轴终点另有回归测试，不计为上游 `revert` 差分通过。

[动作夹具](timeline-steps.tsv)让 Node 24.18.0 从冻结发布包读取每次 `add` 后的内部轨道起点和公开总时长。[参考记录](positions.tsv)是轨道起点、总时长两列（整数毫秒）。Rust 侧对同一批动作编译真实轨道，检查起点和起点后 1 ms 的线性采样以及总时长；旧实现在 `<<+=5` 行失败。

```powershell
npm pack animejs@5.0.0 --pack-destination target/reference
Get-FileHash target/reference/animejs-5.0.0.tgz -Algorithm SHA256
# 校核摘要后，将 tgz 解压到新的目录，再传入其中的 package/。
node evidence/parity/animejs/probe-timeline.mjs <已解压的-package-目录>
cargo test --locked -p apex-runtime --all-features --test animejs_positions --test v4_animation_gestures
```

旧 Apex 示例的 `<+50` 改用上游语法 `<<+=50` 表示相对最近轨道起点；`PositionSpec::FirstStart` 不再存在。当前仍只支持整数毫秒位置，不能表达负时间轴偏移、`*=` 或通过省略位置自动追加；未知标签返回错误，和参考的回退规则不同。仍待补齐嵌套时间轴、子轨道 delay/loop、回调和时间单位、浏览器属性/WAAPI 等，不能用这组夹具替代。
