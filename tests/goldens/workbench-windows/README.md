# 工作台视觉基线（Windows）

`0` 是压测场，`1` 是组件实验室，`2` 是虚拟表；每个页面覆盖深浅主题及监控栏展开、折叠。
默认测试在当前平台比较增量渲染与首次渲染，不依赖 Windows 字体。
在 Windows 上使用相同的系统字体运行以下命令比对已提交基线：

```powershell
$env:APEX_WORKBENCH_GOLDEN='check'
cargo test -p apex-workbench --test workbench_visual
```

有意调整外观时，先将 `check` 改为 `update` 重新生成图片，再人工检查差异。
