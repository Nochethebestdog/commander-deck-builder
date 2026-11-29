use crate::model::Card;
use flate2::read::GzDecoder;
use reqwest::blocking::Client;
use serde_json::Value;
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

pub const CACHE_PATH: &str = "data/scryfall-default-cards.json";
static CARD_CACHE: OnceLock<RwLock<Option<Vec<Card>>>> = OnceLock::new();

pub fn refresh() -> Result<PathBuf, Box<dyn std::error::Error>> {
    fs::create_dir_all("data")?;
    let client = Client::builder()
        .user_agent("commander-deck-builder/0.1")
        .build()?;
    let bulk: Value = client
        .get("https://api.scryfall.com/bulk-data")
        .send()?
        .error_for_status()?
        .json()?;
    let download = bulk["data"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["type"] == "default_cards"))
        .and_then(|item| {
            item["jsonl_download_uri"]
                .as_str()
                .or_else(|| item["download_uri"].as_str())
        })
        .ok_or("Scryfall bulk-data response had no default_cards download URI")?;
    let bytes = client.get(download).send()?.error_for_status()?.bytes()?;

    let cards: Vec<Card> = if bytes.starts_with(b"\x1f\x8b") {
        BufReader::new(GzDecoder::new(bytes.as_ref()))
            .lines()
            .map(|line| {
                let line = line?;
                serde_json::from_str::<Card>(&line)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        serde_json::from_slice(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
    };
    if cards.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Scryfall returned an empty default-card dataset",
        )
        .into());
    }

    let temporary = "data/scryfall-default-cards.json.tmp";
    let cache_bytes = serde_json::to_vec(&cards)?;
    fs::write(temporary, cache_bytes)?;
    fs::rename(temporary, CACHE_PATH)?;
    clear_cache();
    Ok(PathBuf::from(CACHE_PATH))
}

pub fn load_cache() -> Result<Vec<Card>, io::Error> {
    let cache = CARD_CACHE.get_or_init(|| RwLock::new(None));
    if let Some(cards) = cache.read().ok().and_then(|guard| guard.clone()) {
        return Ok(cards);
    }

    let bytes = fs::read(CACHE_PATH)?;
    let cards: Vec<Card> = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if let Ok(mut guard) = cache.write() {
        *guard = Some(cards.clone());
    }
    Ok(cards)
}

fn clear_cache() {
    if let Some(cache) = CARD_CACHE.get() {
        if let Ok(mut guard) = cache.write() {
            *guard = None;
        }
    }
}
