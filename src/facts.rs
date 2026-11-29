use reqwest::blocking::Client;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Default)]
pub struct FactSummary {
    pub edhrec_tags: Vec<String>,
    pub edhrec_cards: Vec<(String, f64)>,
    pub spellbook_cards: Vec<String>,
    pub spellbook_count: usize,
    pub edhrec_land_count: Option<usize>,
    pub edhrec_mana_curve: HashMap<String, usize>,
}

fn slugify(value: &str) -> String {
    let mut slug = String::new();
    let mut separator = false;
    for character in value.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            if separator && !slug.is_empty() {
                slug.push('-');
            }
            slug.push(character);
            separator = false;
        } else {
            separator = true;
        }
    }
    slug
}

fn fetch_edhrec(
    commander: &str,
    client: &Client,
) -> Option<(
    Vec<String>,
    Vec<(String, f64)>,
    Option<usize>,
    HashMap<String, usize>,
)> {
    let url = format!(
        "https://json.edhrec.com/pages/commanders/{}.json",
        slugify(commander)
    );
    let value: Value = client
        .get(url)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()?;

    let mut tags = Vec::new();
    if let Some(tag_counts) = value["tag_counts"].as_array() {
        for tag in tag_counts.iter().take(8) {
            if let Some(label) = tag["value"].as_str() {
                tags.push(label.to_string());
            }
        }
    }

    let edhrec_land_count = value["land"].as_u64().map(|count| count as usize);
    let mut edhrec_mana_curve = HashMap::new();
    if let Some(curve) = value.pointer("mana_curve").and_then(Value::as_object) {
        for (mana_value, count) in curve {
            if let Some(count) = count.as_u64() {
                edhrec_mana_curve.insert(mana_value.clone(), count as usize);
            }
        }
    }

    let mut cards = Vec::new();
    if let Some(cardlists) = value
        .pointer("container/json_dict/cardlists")
        .and_then(Value::as_array)
    {
        for cardlist in cardlists.iter().take(8) {
            if let Some(cardviews) = cardlist["cardviews"].as_array() {
                for cardview in cardviews.iter().take(30) {
                    let name = cardview["name"].as_str().unwrap_or_default();
                    let synergy = cardview["synergy"].as_f64().unwrap_or(0.0);
                    if !name.is_empty() {
                        let num_decks = cardview["num_decks"].as_f64().unwrap_or(0.0);
                        let research_score = synergy + (num_decks / 10000.0);
                        cards.push((name.to_string(), research_score));
                    }
                }
            }
        }
    }

    cards.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    cards.truncate(160);
    cards.dedup_by(|left, right| left.0.eq_ignore_ascii_case(&right.0));

    Some((tags, cards, edhrec_land_count, edhrec_mana_curve))
}

fn fetch_spellbook(commander: &str, client: &Client) -> Option<(usize, Vec<String>)> {
    let value: Value = client
        .get("https://backend.commanderspellbook.com/variants/")
        .query(&[("q", commander)])
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()?;

    let results = value["results"].as_array()?;
    let mut names = HashSet::new();
    for variant in results.iter().take(20) {
        if let Some(uses) = variant["uses"].as_array() {
            for use_entry in uses {
                if let Some(name) = use_entry.pointer("card/name").and_then(Value::as_str) {
                    if !name.eq_ignore_ascii_case(commander) {
                        names.insert(name.to_string());
                    }
                }
            }
        }
    }

    let mut names: Vec<String> = names.into_iter().collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.truncate(20);
    Some((results.len(), names))
}

pub fn for_commander(commander: &str) -> FactSummary {
    let client = match Client::builder()
        .user_agent("commander-deck-builder/1.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()
    {
        Ok(client) => client,
        Err(_) => return FactSummary::default(),
    };

    let mut summary = FactSummary::default();
    if let Some((tags, cards, land_count, mana_curve)) = fetch_edhrec(commander, &client) {
        summary.edhrec_tags = tags;
        summary.edhrec_cards = cards;
        summary.edhrec_land_count = land_count;
        summary.edhrec_mana_curve = mana_curve;
    }
    if let Some((count, cards)) = fetch_spellbook(commander, &client) {
        summary.spellbook_count = count;
        summary.spellbook_cards = cards;
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugifies_commander_names() {
        assert_eq!(
            slugify("Jon Irenicus, Shattered One"),
            "jon-irenicus-shattered-one"
        );
        assert_eq!(slugify("Atraxa, Grand Unifier"), "atraxa-grand-unifier");
    }
}
