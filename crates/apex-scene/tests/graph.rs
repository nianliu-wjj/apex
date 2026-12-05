//! Failed tree mutations preserve the scene and generational identities.

use apex_core::NodeId;
use apex_scene::{Node, Scene, SceneError};

#[test]
fn rejected_mutations_are_atomic_and_removed_id_cannot_alias_replacement() -> Result<(), SceneError>
{
    let mut scene = Scene::default();
    let a = scene.insert(None, Node::default())?;
    let b = scene.insert(Some(a), Node::default())?;
    let c = scene.insert(None, Node::default())?;
    scene.take_changes();
    let revision = scene.revision();
    assert!(matches!(
        scene.insert(Some(NodeId::default()), Node::default()),
        Err(SceneError::Missing(_))
    ));
    assert!(matches!(
        scene.move_after(a, Some(b), None),
        Err(SceneError::Cycle(_))
    ));
    assert!(matches!(
        scene.move_after(a, None, Some(a)),
        Err(SceneError::InvalidSibling(_))
    ));
    assert!(matches!(
        scene.move_after(a, None, Some(b)),
        Err(SceneError::InvalidSibling(_))
    ));
    assert!(matches!(
        scene.reorder_children(None, &[a, a]),
        Err(SceneError::InvalidOrder)
    ));
    assert!(matches!(
        scene.update(NodeId::default(), Node::default()),
        Err(SceneError::Missing(_))
    ));
    assert_eq!(scene.revision(), revision);
    assert!(scene.take_changes().is_empty());
    scene.move_after(a, None, None)?;
    scene.reorder_children(None, &[a, c])?;
    scene.update(a, Node::default())?;
    assert_eq!(scene.revision(), revision);
    scene.remove(a)?;
    assert!(scene.get(b).is_none());
    assert!(matches!(scene.remove(a), Err(SceneError::Missing(_))));
    let replacement = scene.insert(None, Node::default())?;
    assert_ne!(replacement, a);
    assert!(scene.get(a).is_none());
    Ok(())
}
