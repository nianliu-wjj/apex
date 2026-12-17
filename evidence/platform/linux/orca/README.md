# Linux Orca (AT-SPI) 无障碍四场景真机走查记录

> 状态：`pending`（AccessKit 自动化投影已通过；Linux 桌面会话 Orca 真机录屏待补）

## 自动化预检命令

```bash
cargo test -p apex-test --test maturity_gates
cargo run -p apex-runtime --example catalog
```

## 四场景走查清单（待填录屏路径与哈希）

1. **按钮与表单（含错误提示）**：待归档 `form-orca.mp4`
2. **DataGrid 排序 / 筛选 / 编辑**：待归档 `datagrid-orca.mp4`
3. **Dialog / Drawer 焦点陷阱与 Esc 恢复**：待归档 `dialog-orca.mp4`
4. **虚拟列表 / 树键盘导航**：待归档 `virtual-tree-orca.mp4`
