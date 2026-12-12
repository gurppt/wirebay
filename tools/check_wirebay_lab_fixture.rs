//! Headless Project::load and round-trip check for the Lab fixture.
use std::{env, path::Path};
use wirebay::document::{project::Project, NormalMode};

fn main() -> Result<(), String> {
    let output = env::args()
        .nth(1)
        .ok_or("Usage : check_wirebay_lab_fixture SORTIE_TEMPORAIRE")?;
    let fixture = Path::new("fixtures/wirebay-lab-base.wirebay.json");
    let project = Project::load(fixture)?;
    let doc = &project.document;
    let sockets = || {
        doc.units()
            .flat_map(|unit| &doc.device(unit).unwrap().sockets)
    };
    let front_sockets = sockets().filter(|s| s.id.starts_with("front-"));
    let modes: Vec<_> = doc
        .units()
        .flat_map(|unit| (1..=doc.patch_pairs(unit)).filter_map(move |p| doc.normal_mode(unit, p)))
        .collect();
    let half_normal = modes.iter().filter(|&&m| m == NormalMode::HalfNormal);
    let frames = &project.layout.frames;
    let rack_members: usize = frames.values().map(|f| f.members.len()).sum();

    assert_eq!(doc.count(), 33);
    assert_eq!(sockets().count(), 489);
    assert_eq!(front_sockets.count(), 195);
    assert_eq!(doc.cables.len(), 125);
    assert!(doc.cables.values().all(|cable| {
        cable.ends().count() == 2
            && cable.ends().all(|end| !end.is_front())
            && cable.length_mm.is_none()
    }));
    assert_eq!(modes.len(), 72);
    assert_eq!(half_normal.count(), 22);
    assert_eq!(frames.len(), 6);
    assert_eq!(rack_members, 33);
    assert!(frames
        .values()
        .all(|frame| frame.rack.is_some() && !frame.folded && !frame.locked));

    let output = Path::new(&output);
    project.save(output, false)?;
    assert_eq!(
        project.revision().unwrap(),
        Project::load(output)?.revision().unwrap()
    );
    println!("Project::load + aller-retour OK : 33 modules, 489 ports, 125 câbles Rear, 72 modes, 6 racks");
    Ok(())
}
