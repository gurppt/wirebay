use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{btree_map::Entry, BTreeMap};

pub(super) fn serialize<K: Serialize, V: Serialize, S: Serializer>(
    values: &BTreeMap<K, V>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(values)
}

pub(super) fn deserialize<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
where
    K: Ord + Deserialize<'de>,
    V: Deserialize<'de>,
    D: Deserializer<'de>,
{
    let mut values = BTreeMap::new();
    for (key, value) in Vec::<(K, V)>::deserialize(deserializer)? {
        match values.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(value);
            }
            Entry::Occupied(_) => return Err(D::Error::custom("Identifiant en double")),
        }
    }
    Ok(values)
}
