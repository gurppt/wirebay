use super::{Document, End};

pub(super) fn compact(input: &str) -> String {
    input
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-')
        .flat_map(char::to_uppercase)
        .collect()
}

pub fn canonical_patch_alias(alias: &str) -> std::borrow::Cow<'_, str> {
    if let Some(number) = alias
        .strip_prefix("PB-")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        format!("PB{number}").into()
    } else {
        alias.into()
    }
}

impl Document {
    pub fn resolve_patch_range(&self, input: &str, front: bool) -> Result<Vec<End>, &'static str> {
        let mut result = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for part in input.split(',') {
            let part = part.trim();
            let range = part.rsplit_once('_').and_then(|(alias, points)| {
                points
                    .split_once('-')
                    .map(|(first, last)| (alias, first.trim(), last.trim()))
            });
            let ends = if let Some((alias, first, last)) = range {
                let min = self.resolve_patch_address(&format!("{alias}_{first}"), front)?;
                let last = if !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()) {
                    format!("{}{last}", first.chars().next().unwrap_or(' '))
                } else {
                    last.to_owned()
                };
                let max = self.resolve_patch_address(&format!("{alias}_{last}"), front)?;
                let (row, first) = min.socket.rsplit_once('-').unwrap();
                let (last_row, last) = max.socket.rsplit_once('-').unwrap();
                if min.unit != max.unit || row != last_row {
                    return Err("Une plage doit rester sur la même rangée");
                }
                let first = first.parse::<usize>().unwrap();
                let last = last.parse::<usize>().unwrap();
                let points = 0..=first.abs_diff(last);
                points
                    .map(|offset| {
                        let point = if first <= last {
                            first + offset
                        } else {
                            first - offset
                        };
                        End::new(min.unit, format!("{row}-{point}"))
                    })
                    .collect()
            } else {
                vec![self.resolve_patch_address(part, front)?]
            };
            for end in ends {
                if !seen.insert(end.clone()) {
                    return Err("Destination répétée");
                }
                result.push(end);
            }
        }
        Ok(result)
    }

    pub fn patch_address(&self, end: &End) -> Option<String> {
        if !self.is_bay(end.unit) {
            return None;
        }
        let (row, number) = end.socket.rsplit_once('-')?;
        let letter = if row.ends_with("-top") {
            'T'
        } else if row.ends_with("-bottom") {
            'B'
        } else {
            return None;
        };
        let face = if end.is_front() { "F:" } else { "" };
        Some(format!(
            "{face}{}_{letter}{:02}",
            canonical_patch_alias(self.alias(end.unit)),
            number.parse::<usize>().ok()?
        ))
    }

    /// [R:|F:]<alias de baie><T|B><numéro>, avec espaces et tirets facultatifs.
    pub fn resolve_patch_address(
        &self,
        input: &str,
        default_front: bool,
    ) -> Result<End, &'static str> {
        let value = compact(input);
        let (value, front) = if let Some((face, rest)) = value.split_once(':') {
            match face {
                "F" => (rest, true),
                "R" => (rest, false),
                _ => return Err("Face invalide : R: ou F:"),
            }
        } else {
            (value.as_str(), default_front)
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
        let alias = alias.strip_suffix('_').unwrap_or(alias);
        let mut technical = self
            .units()
            .filter(|&unit| self.is_bay(unit) && compact(self.alias(unit)) == alias);
        let unit = if let Some(unit) = technical.next() {
            if technical.next().is_some() {
                return Err("Alias de patchbay ambigu");
            }
            unit
        } else {
            // Historical addresses also used display names.
            let mut names = self
                .units()
                .filter(|&unit| self.is_bay(unit) && compact(self.name(unit)) == alias);
            let unit = names.next().ok_or("Alias de patchbay inconnu")?;
            if names.next().is_some() {
                return Err("Alias de patchbay ambigu");
            }
            unit
        };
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
    assert!(doc
        .resolve_patch_address("F:PB01T04", false)
        .unwrap()
        .is_front());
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

#[test]
fn editable_alias_resolves_directional_ranges_in_order() {
    let mut doc = Document::empty();
    let first = doc.install_patchbay(24).unwrap();
    let second = doc.install_patchbay(24).unwrap();
    let third = doc.install_patchbay(24).unwrap();
    assert_eq!(doc.alias(first), "PB01");
    let mut config = doc.bay_config(first).unwrap();
    config.alias = "FX01".into();
    config.name = "Effets".into();
    doc.swap_bay_config(first, config).unwrap();
    let end = End::new(first, "rear-top-1");
    assert_eq!(doc.patch_address(&end).as_deref(), Some("FX01_T01"));
    assert_eq!(
        doc.resolve_patch_range("fx01_t01-08", false).unwrap()[0],
        end
    );
    let backwards = doc.resolve_patch_range("FX01_T08-01", false).unwrap();
    assert_eq!(backwards.len(), 8);
    assert_eq!(backwards.first().unwrap().socket, "rear-top-8");
    assert_eq!(backwards.last(), Some(&end));
    assert_eq!(
        doc.resolve_patch_range("FX01_T01-T08", false).unwrap(),
        backwards.into_iter().rev().collect::<Vec<_>>(),
    );
    let ends = doc
        .resolve_patch_range("PB03_T01-06, PB02_B23-24", false)
        .unwrap();
    assert_eq!(ends.len(), 8);
    assert_eq!(ends[0], End::new(third, "rear-top-1"));
    assert_eq!(ends[7], End::new(second, "rear-bottom-24"));
    for input in [
        "FX01_T01-B08",
        "FX01_T01-25",
        "FX01_T01-02,FX01_T02",
        "PB01_T01",
        "FX01_T01,",
    ] {
        assert!(doc.resolve_patch_range(input, false).is_err(), "{input}");
    }
}
