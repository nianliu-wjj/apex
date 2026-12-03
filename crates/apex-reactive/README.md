# Apex Reactive

```sh
cargo test --locked -p apex-reactive
```

`Reactive` 持有单 UI 线程的依赖图。`Signal` 写入相同值不调度；`Computed` 在读取时按需重算；`Effect` 按 Input / Normal / Idle 优先级排队，同级保持入队顺序。`batch` 只聚合写入，不执行回调；驱动方在安全的事件边界调用有预算的 `flush`，避免回调重入。`Owner` 取消未执行的 effect，并先清理子作用域，再逆序运行本作用域的清理函数。

测试和文档示例覆盖条件切换、菱形依赖、循环错误恢复、批处理、优先级和卸载释放。不同 `Reactive` 图之间不跟踪读依赖；持续的高优先级工作可能推迟 Idle 工作。
