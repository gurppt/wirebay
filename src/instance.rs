//! A hardware model can appear several times. Cable ends carry its installation ID.
use std::fmt;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct UnitId {
    pub model: &'static str,
    pub serial: u32,
}
impl From<&'static str> for UnitId {
    fn from(model: &'static str) -> Self {
        Self { model, serial: 0 }
    }
}
impl UnitId {
    pub fn is_bay(self) -> bool {
        crate::document::BAYS.contains(&self.model)
    }
}
impl fmt::Display for UnitId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.model)?;
        if self.serial != 0 {
            write!(out, "-{}", self.serial)?;
        }
        Ok(())
    }
}
pub struct Instance {
    pub id: UnitId,
    pub name: String,
}

#[cfg(test)]
mod tests {
    use crate::{
        app::{App, Selection},
        document::End,
        layout::Layout,
    };
    #[test]
    fn install_snapshot_then_patch_without_touching_original_or_its_routes() {
        let mut a = App::new(1000, 532);
        a.focus("DL241");
        a.open_editor();
        let routes = a.layout.routes.clone();
        a.editor_press(1, 100, 55, false, false);
        a.editor_press(1, 900, a.height - 65, false, false);
        a.editor.as_mut().unwrap().input = "Drawmer DL241".into();
        a.editor_key(0xff0d, false);
        assert!(a.editor.is_some());
        a.editor.as_mut().unwrap().input = "Drawmer B".into();
        a.editor_key(0xff0d, false);
        let Selection::Unit(u) = a.sel else {
            panic!("nouvel appareil attendu")
        };
        assert_eq!(a.doc.name(u), "Drawmer B");
        assert_eq!(a.doc.count(), 17);
        assert_eq!(routes, a.layout.routes);
        let pin = End::new(u, "in1");
        let ids = a
            .doc
            .connect_range(
                std::slice::from_ref(&pin),
                &End::new("PB-01", "rear-bottom-9"),
                false,
            )
            .unwrap();
        a.created(&ids);
        assert!(a.doc.occupied(&pin));
        a.undo(false);
        assert!(!a.doc.occupied(&pin));
        a.undo(true);
        assert!(Layout::studio(&a.doc).routes.contains_key(&ids[0]));
        a.focus(u);
        a.open_editor();
        a.editor
            .as_mut()
            .unwrap()
            .draft
            .sockets
            .iter_mut()
            .find(|p| p.id == "in1")
            .unwrap()
            .label = "LEFT".into();
        a.editor_press(1, 100, 55, false, false);
        a.editor_press(1, 700, a.height - 65, false, false);
        assert_eq!(a.doc.socket(&pin).unwrap().label, "LEFT");
        assert_ne!(
            a.doc.socket(&End::new("DL241", "in1")).unwrap().label,
            "LEFT"
        );
    }
}
