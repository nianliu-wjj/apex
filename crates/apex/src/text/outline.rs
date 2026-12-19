//! 字形轮廓导出（CPUI outline-fonts 对标）。
//!
//! Apex 默认把字形光栅成遮罩位图再绘制。但有些场景需要**矢量轮廓**：超大字号下的
//! 文本（位图会因图集页上限而模糊）、导出 SVG/PDF、以及需要对字形做描边/填充分离
//! 的效果。本模块把已整形文本里的每个字形转成归一化的路径命令。
//!
//! 轮廓由 `swash` 的 `ScaleContext::scale_outline` 产生，单位是**逻辑像素**（已乘
//! 缩放系数），原点在字形自身坐标系；调用方加上行内定位即为窗口坐标。

use parley::PositionedLayoutItem;
use swash::FontRef;
use swash::scale::ScaleContext;
use swash::scale::outline::Outline;
use swash::zeno::{Command, PathData};

/// 一条轮廓路径命令。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineCommand {
    /// 移动画笔到 `(x, y)`。
    MoveTo(f32, f32),
    /// 直线到 `(x, y)`。
    LineTo(f32, f32),
    /// 二次贝塞尔：控制点 + 终点。
    QuadTo(f32, f32, f32, f32),
    /// 三次贝塞尔：两个控制点 + 终点。
    CurveTo(f32, f32, f32, f32, f32, f32),
    /// 闭合子路径。
    Close,
}

/// 一个字形的矢量轮廓。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GlyphOutline {
    glyph_id: u16,
    /// 字号（逻辑像素）。
    font_size: f32,
    /// 该字形在段落坐标里的基线原点。
    origin: [f32; 2],
    /// 轮廓命令，坐标相对 `origin`。
    commands: Vec<OutlineCommand>,
}

impl GlyphOutline {
    /// 字形编号。
    #[must_use]
    pub const fn glyph_id(&self) -> u16 {
        self.glyph_id
    }

    /// 字号（逻辑像素）。
    #[must_use]
    pub const fn font_size(&self) -> f32 {
        self.font_size
    }

    /// 基线原点（段落坐标）。
    #[must_use]
    pub const fn origin(&self) -> [f32; 2] {
        self.origin
    }

    /// 轮廓命令（相对 `origin`）。
    #[must_use]
    pub fn commands(&self) -> &[OutlineCommand] {
        &self.commands
    }

    /// 是否为空轮廓（例如空格、缺字）。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// 把命令输出为 SVG `d` 属性字符串。
    ///
    /// `dx`/`dy` 会把轮廓平移到调用方的坐标系；不传则保持相对 `origin`。
    #[must_use]
    pub fn to_svg_path(&self, dx: f32, dy: f32) -> String {
        let mut out = String::new();
        for command in &self.commands {
            let push = |out: &mut String, verb: &str, coords: &[f32]| {
                out.push_str(verb);
                for (index, value) in coords.iter().enumerate() {
                    if index > 0 {
                        out.push(' ');
                    }
                    // 保留 3 位小数，避免长尾浮点噪音。
                    out.push_str(&format!("{value:.3}"));
                }
                out.push(' ');
            };
            match *command {
                OutlineCommand::MoveTo(x, y) => push(&mut out, "M", &[x + dx, y + dy]),
                OutlineCommand::LineTo(x, y) => push(&mut out, "L", &[x + dx, y + dy]),
                OutlineCommand::QuadTo(x1, y1, x, y) => {
                    push(&mut out, "Q", &[x1 + dx, y1 + dy, x + dx, y + dy]);
                }
                OutlineCommand::CurveTo(x1, y1, x2, y2, x, y) => {
                    push(
                        &mut out,
                        "C",
                        &[x1 + dx, y1 + dy, x2 + dx, y2 + dy, x + dx, y + dy],
                    );
                }
                OutlineCommand::Close => out.push_str("Z "),
            }
        }
        out.trim_end().to_owned()
    }
}

/// 从 `swash` 的 `Command` 转成我们的命令类型。
fn convert(command: Command) -> OutlineCommand {
    match command {
        Command::MoveTo(p) => OutlineCommand::MoveTo(p.x, p.y),
        Command::LineTo(p) => OutlineCommand::LineTo(p.x, p.y),
        Command::QuadTo(c, p) => OutlineCommand::QuadTo(c.x, c.y, p.x, p.y),
        Command::CurveTo(c1, c2, p) => OutlineCommand::CurveTo(c1.x, c1.y, c2.x, c2.y, p.x, p.y),
        Command::Close => OutlineCommand::Close,
    }
}

impl crate::text::ShapedText {
    /// 导出全部字形的矢量轮廓，坐标相对各字形基线原点。
    ///
    /// `size_scale` 用于把轮廓缩放到目标字号；传 `1.0` 表示与整形时一致。
    /// 颜色字形（COLR/CBDT 表情）没有单一轮廓，会被跳过。
    #[must_use]
    pub fn glyph_outlines(&self, size_scale: f32) -> Vec<GlyphOutline> {
        let mut out = Vec::new();
        if !(size_scale.is_finite() && size_scale > 0.0) {
            return out;
        }
        // 每个字形都要一次 `scale_outline`，复用同一个上下文以利用内部缓存。
        let mut scaler = ScaleContext::new();
        for line in self.layout.lines().take(self.visible_rows()) {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyphs) = item else {
                    continue;
                };
                let run = glyphs.run();
                let font_size = run.font_size() * size_scale;
                let face = run.font();
                let Some(font) = FontRef::from_index(face.data.as_ref(), face.index as usize)
                else {
                    continue;
                };
                let font_ref = font;
                for glyph in glyphs.positioned_glyphs() {
                    let Ok(glyph_id) = u16::try_from(glyph.id) else {
                        continue;
                    };
                    let Some(outline) =
                        scale_glyph_outline(&mut scaler, &font_ref, glyph_id, font_size)
                    else {
                        continue;
                    };
                    // `Outline` 暴露 `len()` + `get(i)`，没有直接迭代器。
                    let mut commands = Vec::new();
                    for index in 0..outline.len() {
                        let Some(layer) = outline.get(index) else {
                            continue;
                        };
                        commands.extend(layer.path().commands().map(convert));
                    }
                    out.push(GlyphOutline {
                        glyph_id,
                        font_size,
                        origin: [glyph.x, glyph.y],
                        commands,
                    });
                }
            }
        }
        out
    }
}

/// 缩放单个字形轮廓。`swash` 的 `Scaler` 需要借 `FontRef` 的生命周期。
fn scale_glyph_outline(
    context: &mut ScaleContext,
    font: &FontRef<'_>,
    glyph_id: u16,
    size: f32,
) -> Option<Outline> {
    let mut scaler = context.builder(*font).size(size.max(0.1)).build();
    scaler.scale_outline(glyph_id)
}
