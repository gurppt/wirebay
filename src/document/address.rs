use super::{Document, End};

fn compact(input: &str) -> String {
    input
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-')
        .flat_map(char::to_uppercase)
        .collect()
}

impl Document {
    /// [R:|F:]<alias de baie><T|B><numéro>, avec espaces et tirets facultatifs.
    pub fn resolve_patch_address(&self, input: &str, front: bool) -> Result<End, &'static str> {
        let value = compact(input);
        let value = if let Some((face, rest)) = value.split_once(':') {
            match face {
                "F" if front => rest,
                "R" if !front => rest,
                "F" | "R" => return Err("L'adresse doit viser la meme face"),
                _ => return Err("Face invalide : R: ou F:"),
            }
        } else {
            value.as_str()
        };
        let digits = value.trim_end_matches(|c: char| c.is_ascii_digit());
        let point: usize = value[digits.len()..]
            .parse()
            .map_err(|_| "Indiquer un numero de paire")?;
        let (alias, row) = if let Some(alias) = digits.strip_suffix('T') {
            (alias, "top")
        } else if let Some(alias) = digits.strip_suffix('B') {
            (alias, "bottom")
        } else {
            return Err("Indiquer la rangee T ou B");
        };
        let mut matches = self.units().filter(|&unit| {
            self.is_bay(unit)
                && (compact(self.alias(unit)) == alias || compact(self.name(unit)) == alias)
        });
        let unit = matches.next().ok_or("Alias de patchbay inconnu")?;
        if matches.next().is_some() {
            return Err("Alias de patchbay ambigu");
        }
        if !(1..=self.patch_pairs(unit)).contains(&point) {
            return Err("Paire hors plage");
        }
        let face = if front { "front" } else { "rear" };
        let end = End::new(unit, format!("{face}-{row}-{point}"));
        self.socket(&end).ok_or("Prise absente")?;
        Ok(end)
    }
}

#[test]
fn address_uses_physical_pair_and_rejects_ambiguous_names() {
    let mut doc = Document::studio();
    assert_eq!(
        doc.resolve_patch_address("r: pb-01 T04", false),
        Ok(End::new(
            crate::document::reference_unit("PB-01"),
            "rear-top-4"
        ))
    );
    assert_eq!(
        doc.resolve_patch_address("PB03B24", true),
        Ok(End::new(
            crate::document::reference_unit("PB-03"),
            "front-bottom-24"
        ))
    );
    assert!(doc.resolve_patch_address("F:PB01T04", false).is_err());
    assert!(doc.resolve_patch_address("PB01T25", false).is_err());
    doc.rename(crate::document::reference_unit("PB-01"), "Mixée")
        .unwrap();
    assert_eq!(
        doc.resolve_patch_address("mixée b02", false),
        Ok(End::new(
            crate::document::reference_unit("PB-01"),
            "rear-bottom-2"
        ))
    );
    doc.rename(crate::document::reference_unit("PB-02"), "Mix-ée")
        .unwrap();
    assert_eq!(
        doc.resolve_patch_address("Mixée T04", false),
        Err("Alias de patchbay ambigu")
    );
}
