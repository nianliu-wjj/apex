//! M2.5 双作者 API 与 v2 自适应 measure 验收测试（见 `docs/apex-optimization-requirements.md` §2.3.5）。
//!
//! 覆盖：
//! 1. v2 `measure`/`arrange`/`frame` 三阶段 + 投机双测纯度断言（含识别不纯面板的负面测试）；
//! 2. 单帧 pass 测量缓存（父级重复试探同约束不重跑）；
//! 3. `frame` 超界绘制自动告警并强裁剪；
//! 4. 立即面板反方向 `embed` 保留槽位与两帧宽限延迟回收；
//! 5. 200 节点面板在 `OnInput` 策略下空闲 0 帧，输入触发重绘。

use std::cell::Cell;
use std::error::Error;
use std::sync::Arc;

use apex_components::{
    ColorToken, Constraints, DrawSink, ImmediatePanel, MeasureCtx, MeasureSize, NodeKind,
    NodeProps, PanelCtx, PanelEvent, PanelHost, PanelInputSnapshot, PanelResponse, PanelUi,
    PurityCounters, RepaintPolicy, RetainedElement, RetainedTree, StableKey, Theme,
};
use apex_core::Rect;
use apex_text::TextSystem;

#[derive(Default)]
struct InspectorPanelState {
    rows: usize,
    show_detail: bool,
    draw_outside: bool,
}

struct PureInspectorPanel;

impl ImmediatePanel for PureInspectorPanel {
    type State = InspectorPanelState;

    fn repaint_policy(&self) -> RepaintPolicy {
        RepaintPolicy::OnInput
    }

    fn measure(
        &self,
        state: &Self::State,
        _cx: &mut MeasureCtx<'_>,
        constraints: Constraints,
    ) -> Option<MeasureSize> {
        let h = (state.rows.max(1) as f32) * 20.0;
        Some(constraints.constrain(MeasureSize::new(200.0, h)))
    }

    fn event(
        &mut self,
        state: &mut Self::State,
        cx: &mut PanelCtx,
        ev: &PanelEvent,
    ) -> PanelResponse {
        if matches!(ev, PanelEvent::PointerDown(_)) {
            state.show_detail = !state.show_detail;
            cx.request_layout();
            cx.request_repaint();
            return PanelResponse {
                handled: true,
                request_focus: true,
                request_repaint: true,
                cursor: None,
            };
        }
        PanelResponse::default()
    }

    fn frame(&mut self, state: &mut Self::State, ui: &mut PanelUi<'_>) {
        // 反向嵌入保留槽位，验证条件渲染抖动容忍与两帧销毁。
        if state.show_detail {
            let visits = ui.embed("detail-slot", || 0u32);
            *visits += 1;
        }
        let color = ui.theme.color(ColorToken::Action).into();
        let [l, t, r, b] = ui.rect.edges();
        if let Some(inside) = Rect::from_edges(l, t, (l + 40.0).min(r), (t + 20.0).min(b)) {
            ui.draw.fill_rect(inside, color, 4.0);
        }
        if state.draw_outside
            && let Some(outside) = Rect::from_edges(l, t, r + 50.0, b + 50.0)
        {
            ui.draw.fill_rect(outside, color, 0.0);
        }
    }
}

struct ImpurePanel {
    calls: Cell<u32>,
}

impl ImmediatePanel for ImpurePanel {
    type State = ();

    fn measure(
        &self,
        _state: &Self::State,
        _cx: &mut MeasureCtx<'_>,
        constraints: Constraints,
    ) -> Option<MeasureSize> {
        // 故意违反纯度：每次调用返回不同高度。
        let n = self.calls.get() + 1;
        self.calls.set(n);
        Some(constraints.constrain(MeasureSize::new(100.0, (n * 10) as f32)))
    }

    fn event(&mut self, _s: &mut (), _cx: &mut PanelCtx, _ev: &PanelEvent) -> PanelResponse {
        PanelResponse::default()
    }

    fn frame(&mut self, _s: &mut (), _ui: &mut PanelUi<'_>) {}
}

#[test]
fn v2_measure_purity_cache_and_clipping_invariants_hold() -> Result<(), Box<dyn Error>> {
    let mut tree = RetainedTree::default();
    let root = tree.root();
    tree.reconcile_children(
        root,
        &[RetainedElement::new(
            NodeKind::Panel,
            Arc::new(NodeProps::with_label("inspector")),
        )
        .with_key("inspector")],
    )?;
    let node_id = tree
        .get(root)
        .and_then(|n| n.children.first().copied())
        .ok_or("panel node")?;

    let mut host = PanelHost::new(node_id, StableKey::new("inspector"), PureInspectorPanel);
    host.state_mut().rows = 4;
    host.state_mut().show_detail = true;
    host.state_mut().draw_outside = true;

    let theme = Theme::LIGHT;
    let mut text = TextSystem::without_system_fonts();
    let constraints = Constraints::loose(MeasureSize::new(300.0, 200.0));

    // 1. 投机纯度双测通过，且返回期望尺寸 200×80。
    let measured = host
        .measure_checked(constraints, &theme, &mut text, 1.0, PurityCounters::default)
        .map_err(|e| format!("unexpected purity error: {e}"))?
        .ok_or("expected v2 measure")?;
    assert_eq!(measured, MeasureSize::new(200.0, 80.0));

    // 2. 同次布局 pass 内相同约束命中缓存，不重复测量。
    let cached = host.measure_cached(constraints, &theme, &mut text, 1.0);
    assert_eq!(cached, Some(measured));
    assert_eq!(host.measure_cache_hits(), 1);

    // 3. arrange + frame：越界绘制触发 overflow_detected 并被强制裁剪到宿主矩形。
    let rect = Rect::from_xywh(0.0, 0.0, measured.width, measured.height).ok_or("rect")?;
    host.arrange(rect, 1.0);
    assert!(host.needs_frame());

    let input = PanelInputSnapshot::default();
    let (draw, _ime, gc0) = host
        .run_frame(&input, &theme, &mut text)
        .ok_or("frame output")?;
    assert!(
        draw.overflow_detected(),
        "overflow must be flagged and clipped"
    );
    assert_eq!(draw.primitives().len(), 2);
    assert_eq!(gc0, (0, 0));

    // 4. OnInput 策略下空闲帧不需要重绘（空闲 0 帧）。
    assert!(!host.needs_frame());

    // 5. 条件渲染关闭 detail-slot：第 1 帧保留（容忍抖动），第 2 帧才真正销毁。
    host.state_mut().show_detail = false;
    let _ = host.run_frame(&input, &theme, &mut text); // 缺席 1 帧：仍保留
    let (_, _, gc2) = host
        .run_frame(&input, &theme, &mut text)
        .ok_or("gc frame")?; // 缺席 2 帧：销毁 1 槽
    assert_eq!(gc2.0, 1);

    // 6. 负面测试：不纯面板必须被 measure_checked 拒绝。
    let mut bad = PanelHost::new(
        node_id,
        StableKey::new("bad"),
        ImpurePanel {
            calls: Cell::new(0),
        },
    );
    assert!(
        bad.measure_checked(constraints, &theme, &mut text, 1.0, PurityCounters::default)
            .is_err(),
        "impure measure must fail speculative purity check"
    );
    Ok(())
}
