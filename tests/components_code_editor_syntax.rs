//! First-screen syntax is rendered as glyph tint, not extra overlay geometry.

use anyhow::Context;
use apex::components::{ColorToken, TextCommand, Theme, Ui, widgets::CodeEditor};
use apex::core::{PhysicalSize, Rgba};
use apex::scene::{Primitive, Scene};
use apex::text::TextSystem;

fn row_colors(scene: &mut Scene, row: usize) -> Vec<Rgba> {
    scene
        .paint_items()
        .iter()
        .filter_map(|item| match item.draw() {
            Primitive::Image(glyph)
                if glyph.bounds().edges()[0] >= 48.0
                    && (glyph.bounds().edges()[1] as usize / 22) == row =>
            {
                Some(glyph.tint())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn mounted_editor_recolors_visible_rows_after_an_edit_undo_and_theme_change() -> anyhow::Result<()>
{
    let mut scene = Scene::default();
    let mut text = TextSystem::without_system_fonts();
    text.register_font_with_alias(font_test_data::AHEM.to_vec(), "monospace")?;
    let mut ui = Ui::new(&mut scene, text)?;
    let source = "/* banner\r\nlet hidden = 7; */\r\nlet b = \"A\";\r\n";
    let editor = CodeEditor::new_rust(source);
    ui.set_view(&mut scene, editor.view("Rust source", false).height(90.0))?;
    let size = PhysicalSize::new(400, 90);
    ui.sync(&mut scene, size, 1.0)?;
    let field = ui.view().context("root editor")?;
    assert!(ui.focus(Some(field)));
    let light = Theme::LIGHT;
    let keyword = light.color(ColorToken::Info).into();
    let number = light.color(ColorToken::Warning).into();
    let comment = light.color(ColorToken::TextSecondary).into();
    let third = row_colors(&mut scene, 2);
    assert!(third.contains(&keyword));
    assert!(third.contains(&light.color(ColorToken::Success).into()));
    let second = row_colors(&mut scene, 1);
    assert!(!second.is_empty() && second.iter().all(|&color| color == comment));

    assert!(ui.set_input_selection(field, 0, 2));
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(row_colors(&mut scene, 1), second);
    assert!(ui.edit_text(TextCommand::Delete));
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(editor.text(), &source[2..]);
    let changed = row_colors(&mut scene, 1);
    assert!(changed.contains(&keyword) && changed.contains(&number));
    assert!(ui.edit_text(TextCommand::Undo));
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(editor.text(), source);
    assert_eq!(row_colors(&mut scene, 1), second);

    ui.set_theme(Theme::DARK);
    ui.sync(&mut scene, size, 1.0)?;
    let dark = row_colors(&mut scene, 2);
    assert!(dark.contains(&Theme::DARK.color(ColorToken::Info).into()));
    assert!(!dark.contains(&keyword));
    Ok(())
}
