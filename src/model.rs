use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;

fn default_vec_on_null<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

fn default_f64_on_null<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        Some(serde_json::Value::Number(number)) => Ok(number.as_f64().unwrap_or(0.0)),
        Some(serde_json::Value::String(text)) => Ok(text.parse().unwrap_or(0.0)),
        _ => Ok(0.0),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Card {
    pub name: String,
    #[serde(default)]
    pub mana_cost: Option<String>,
    #[serde(default, deserialize_with = "default_f64_on_null")]
    pub cmc: f64,
    #[serde(default, deserialize_with = "default_vec_on_null")]
    pub color_identity: Vec<String>,
    #[serde(default)]
    pub type_line: String,
    #[serde(
        default,
        deserialize_with = "deserialize_optional_string",
        alias = "oracle_text"
    )]
    pub oracle_text: Option<String>,
    #[serde(default)]
    pub legalities: HashMap<String, String>,
    #[serde(default, deserialize_with = "deserialize_flexible_prices")]
    pub prices: HashMap<String, Option<String>>,
    #[serde(default, deserialize_with = "default_vec_on_null")]
    pub keywords: Vec<String>,
}

fn deserialize_optional_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer).ok().flatten())
}

fn deserialize_flexible_prices<'de, D>(
    deserializer: D,
) -> Result<HashMap<String, Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let values = Option::<HashMap<String, serde_json::Value>>::deserialize(deserializer)?;
    Ok(values
        .unwrap_or_default()
        .into_iter()
        .map(|(key, value)| {
            let text = match value {
                serde_json::Value::String(text) => Some(text),
                serde_json::Value::Number(number) => Some(number.to_string()),
                _ => None,
            };
            (key, text)
        })
        .collect())
}

impl Card {
    pub fn is_land(&self) -> bool {
        self.type_line.contains("Land")
    }

    pub fn oracle(&self) -> String {
        self.oracle_text.clone().unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub struct DeckRequest {
    pub commander: String,
    pub bracket: u8,
    pub theme: Option<String>,
    pub win_condition: Option<String>,
    pub budget: Option<f64>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DeckCard {
    pub card: Card,
    pub role: String,
    pub score: i32,
}

#[derive(Debug, Clone)]
pub struct Deck {
    pub commander: String,
    pub bracket: u8,
    pub cards: Vec<DeckCard>,
    pub estimated: bool,
    pub target_land_count: Option<usize>,
}

impl Deck {
    pub fn total_card_count(&self) -> usize {
        1 + self.cards.len() + self.actual_land_count()
    }

    pub fn gaps(&self) -> Vec<String> {
        let mut gaps = Vec::new();
        let ramp = self
            .cards
            .iter()
            .filter(|entry| {
                entry.role.eq_ignore_ascii_case("Ramp")
                    || entry.card.oracle().to_lowercase().contains("add ")
            })
            .count();
        let draw = self
            .cards
            .iter()
            .filter(|entry| {
                entry.role.eq_ignore_ascii_case("Card advantage")
                    || entry.card.oracle().to_lowercase().contains("draw")
            })
            .count();
        let removal = self
            .cards
            .iter()
            .filter(|entry| {
                entry.role.eq_ignore_ascii_case("Removal")
                    || entry.card.oracle().to_lowercase().contains("destroy")
                    || entry.card.oracle().to_lowercase().contains("exile")
            })
            .count();
        let protection = self
            .cards
            .iter()
            .filter(|entry| {
                entry.card.oracle().to_lowercase().contains("protection")
                    || entry
                        .card
                        .keywords
                        .iter()
                        .any(|keyword| keyword.eq_ignore_ascii_case("Ward"))
            })
            .count();

        if ramp < 8 {
            gaps.push("ramp".to_string());
        }
        if draw < 8 {
            gaps.push("card draw".to_string());
        }
        if removal < 8 {
            gaps.push("removal".to_string());
        }
        if protection < 3 {
            gaps.push("protection".to_string());
        }
        gaps
    }

    pub fn actual_land_count(&self) -> usize {
        self.target_land_count
            .unwrap_or_else(|| crate::deck::land_count(self.bracket))
            .saturating_sub(
                self.cards
                    .iter()
                    .filter(|entry| entry.card.is_land())
                    .count(),
            )
    }
}
