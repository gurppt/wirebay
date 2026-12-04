//! Built-in English fallback and optional local message packs.
use serde::Deserialize;
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::PathBuf,
    sync::LazyLock,
};

#[derive(Deserialize)]
#[serde(untagged)]
enum Message {
    Text(String),
    Plural { one: String, other: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    schema_version: u32,
    messages: BTreeMap<String, Message>,
}

const EN: &str = include_str!("../locales/en.json");
const FR: &str = include_str!("../locales/fr.json");
const ES: &str = include_str!("../locales/es.json");
const IT: &str = include_str!("../locales/it.json");
static FALLBACK: LazyLock<Pack> =
    LazyLock::new(|| serde_json::from_str(EN).expect("English messages"));

thread_local! {
    static ACTIVE: RefCell<Option<Pack>> = const { RefCell::new(None) };
}

fn variables(text: &str) -> Option<BTreeSet<&str>> {
    let mut keys = BTreeSet::new();
    let mut source = text;
    while let Some((before, after)) = source.split_once('{') {
        if before.contains('}') {
            return None;
        }
        let (key, tail) = after.split_once('}')?;
        if key.is_empty()
            || !key
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
        {
            return None;
        }
        keys.insert(key);
        source = tail;
    }
    (!source.contains('}')).then_some(keys)
}

fn compatible(source: &Message, entry: &Message) -> bool {
    let equivalent = |a, b| {
        let expected = variables(a);
        expected.is_some() && expected == variables(b)
    };
    match (source, entry) {
        (Message::Text(a), Message::Text(b)) => equivalent(a, b),
        (Message::Plural { one: a, other: b }, Message::Plural { one: c, other: d }) => {
            equivalent(a, c) && equivalent(b, d)
        }
        _ => false,
    }
}

fn parse(data: &str) -> Result<Pack, String> {
    let decoded: Pack = serde_json::from_str(data).map_err(|error| error.to_string())?;
    if decoded.schema_version != 1 {
        return Err("Unsupported language pack version".into());
    }
    for (key, entry) in &decoded.messages {
        let expected = FALLBACK
            .messages
            .get(key)
            .ok_or_else(|| format!("Unknown locale key {key}"))?;
        if !compatible(expected, entry) {
            return Err(format!("Invalid variables or plural forms in {key}"));
        }
    }
    Ok(decoded)
}

fn locales() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .map(|dir| dir.join("wirebay/locales"))
}

fn valid_name(code: &str) -> bool {
    (2..=20).contains(&code.len()) && code.bytes().all(|ch| ch.is_ascii_lowercase() || ch == b'-')
}

pub(crate) fn languages() -> Vec<String> {
    let mut codes: BTreeSet<_> = ["en", "es", "fr", "it"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    if let Some(paths) = locales().and_then(|path| fs::read_dir(path).ok()) {
        for entry in paths.take(64).flatten() {
            if let Some(name) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_suffix(".json"))
                .filter(|name| valid_name(name))
            {
                codes.insert(name.to_owned());
            }
        }
    }
    codes.into_iter().collect()
}

pub(crate) fn validate(data: &str) -> Result<usize, String> {
    Ok(parse(data)?.messages.len())
}

pub(crate) fn activate(code: &str) -> Result<(), String> {
    if !valid_name(code) {
        return Err("Invalid locale identifier".into());
    }
    let external = locales().map(|dir| dir.join(format!("{code}.json")));
    let embedded = match code {
        "fr" => Some(FR),
        "es" => Some(ES),
        "it" => Some(IT),
        "en" => None,
        _ => None,
    };
    let pack = if let Some(file) = external.as_ref().and_then(|path| fs::File::open(path).ok()) {
        let mut data = String::new();
        file.take(256 * 1024 + 1)
            .read_to_string(&mut data)
            .map_err(|error| error.to_string())?;
        if data.len() > 256 * 1024 {
            return Err("Language pack is too large".into());
        }
        Some(parse(&data)?)
    } else {
        embedded.map(parse).transpose()?
    };
    ACTIVE.with_borrow_mut(|current| *current = pack);
    Ok(())
}

pub(crate) fn text<'a>(key: &str, fallback: &'a str) -> Cow<'a, str> {
    let active =
        ACTIVE.with_borrow(
            |pack| match pack.as_ref().and_then(|pack| pack.messages.get(key)) {
                Some(Message::Text(text)) => Some(text.clone()),
                _ => None,
            },
        );
    if let Some(value) = active {
        return Cow::Owned(value);
    }
    if let Some(Message::Text(value)) = FALLBACK.messages.get(key) {
        Cow::Borrowed(value)
    } else {
        Cow::Borrowed(fallback)
    }
}

pub(crate) fn cable_count(count: usize) -> String {
    fn select(entry: &Message, count: usize) -> Option<&str> {
        match entry {
            Message::Plural { one, other } => Some(if count == 1 { one } else { other }),
            _ => None,
        }
    }
    let key = "ui.cable_count";
    ACTIVE.with_borrow(|pack| {
        pack.as_ref()
            .and_then(|pack| pack.messages.get(key))
            .and_then(|entry| select(entry, count))
            .or_else(|| {
                FALLBACK
                    .messages
                    .get(key)
                    .and_then(|entry| select(entry, count))
            })
            .map_or_else(
                || count.to_string(),
                |value| value.replace("{count}", &count.to_string()),
            )
    })
}

#[test]
fn validates_builtin_packs_and_falls_back_to_english_for_missing_keys() {
    for data in [EN, FR, ES, IT] {
        assert_eq!(parse(data).unwrap().messages.len(), FALLBACK.messages.len());
    }
    for &command in crate::commands::Command::ALL {
        assert!(FALLBACK.messages.contains_key(command.message_id()));
    }
    ACTIVE.with_borrow_mut(|current| *current = Some(parse(IT).unwrap()));
    assert_eq!(text("menu.View", ""), "Vista");
    assert_eq!(cable_count(1), "1 cavo");
    assert_eq!(cable_count(8), "8 cavi");
    let incomplete = parse(r#"{"schema_version":1,"messages":{"menu.File":"Meniu"}}"#).unwrap();
    ACTIVE.with_borrow_mut(|pack| *pack = Some(incomplete));
    assert_eq!(text("menu.File", ""), "Meniu");
    assert_eq!(text("menu.View", ""), "View");
    assert!(parse(r#"{"schema_version":1,"messages":{"menu.File":"{unexpected}"}}"#).is_err());
    assert!(parse(
        r#"{"schema_version":1,"messages":{"ui.cable_count":{"one":"Cable","other":"Cables"}}}"#
    )
    .is_err());
}
