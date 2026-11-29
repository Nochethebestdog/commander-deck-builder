use crate::cli::Format;
use crate::data::load_cache;
use crate::deck::land_count;
use crate::model::Deck;
use std::collections::BTreeMap;

pub fn print_deck(deck: &Deck, format: Format) {
    if matches!(format, Format::Archidekt) {
        print_archidekt(deck);
        return;
    }

    println!("Commander: {}", deck.commander);
    println!("Bracket: {}", deck.bracket);
    println!(
        "Data source: {}",
        if deck.estimated {
            "estimated/demo fallback"
        } else {
            "Scryfall cache"
        }
    );
    println!(
        "Deck total: {} ({} listed cards + {} lands)",
        deck.total_card_count(),
        deck.cards.len(),
        deck.actual_land_count()
    );
    println!("# Rough draft -- verify legality, color identity, and bracket limits");

    match format {
        Format::Text => {
            println!("Commander\n1 {}", deck.commander);
            println!("\nDeck ({} cards)", deck.cards.len());
            for card in &deck.cards {
                println!(
                    "1 {}  [{}; score {}]",
                    card.card.name, card.role, card.score
                );
            }
            print_lands(deck);
        }
        Format::Moxfield => {
            println!("1 {}", deck.commander);
            for card in &deck.cards {
                println!("1 {}", card.card.name);
            }
            print_lands_moxfield(deck);
        }
        Format::Archidekt => print_archidekt(deck),
    }
}

fn print_lands(deck: &Deck) {
    println!("\nLands ({})", deck.actual_land_count());
    for land in land_names(deck) {
        println!("1 {}", land);
    }
}

fn print_lands_moxfield(deck: &Deck) {
    println!("# Lands");
    for land in land_names(deck) {
        println!("1 {}", land);
    }
}

pub fn archidekt_text(deck: &Deck) -> String {
    let mut counts: BTreeMap<String, (usize, String)> = BTreeMap::new();

    for card in &deck.cards {
        if card.card.name.eq_ignore_ascii_case(&deck.commander) {
            continue;
        }
        let category = if card.card.is_land() {
            "Land".to_string()
        } else {
            card.role.replace("Card advantage", "Draw")
        };
        let entry = counts
            .entry(card.card.name.clone())
            .or_insert((0, category));
        entry.0 += 1;
    }

    for land in land_names(deck) {
        let entry = counts
            .entry(land.to_string())
            .or_insert((0, "Land".to_string()));
        entry.0 += 1;
    }

    let mut output = format!("1x {} [Commander{{top}}]\n", deck.commander);
    for (name, (count, category)) in counts {
        output.push_str(&format!("{}x {} [{}]\n", count, name, category));
    }
    output
}

fn print_archidekt(deck: &Deck) {
    let mut counts: BTreeMap<String, (usize, String)> = BTreeMap::new();

    for card in &deck.cards {
        if card.card.name.eq_ignore_ascii_case(&deck.commander) {
            continue;
        }
        let category = if card.card.is_land() {
            "Land".to_string()
        } else {
            card.role.replace("Card advantage", "Draw")
        };
        let entry = counts
            .entry(card.card.name.clone())
            .or_insert((0, category));
        entry.0 += 1;
    }

    for land in land_names(deck) {
        let entry = counts
            .entry(land.to_string())
            .or_insert((0, "Land".to_string()));
        entry.0 += 1;
    }

    println!("1x {} [Commander{{top}}]", deck.commander);
    for (name, (count, category)) in counts {
        println!("{}x {} [{}]", count, name, category);
    }
}

pub fn land_names(deck: &Deck) -> Vec<&'static str> {
    let count = land_count(deck.bracket);
    let lower = deck.commander.to_lowercase();
    let basics: Vec<&'static str> = if lower.contains("jon irenicus") {
        if deck.bracket >= 4 {
            return dimir_land_names(count);
        }
        vec!["Island", "Swamp"]
    } else if lower.contains("atraxa") {
        vec!["Forest", "Island", "Swamp", "Plains"]
    } else if lower.contains("krenko") || lower.contains("kaalia") {
        vec!["Mountain", "Swamp", "Plains"]
    } else if lower.contains("muldrotha") {
        vec!["Forest", "Island", "Swamp"]
    } else if lower.contains("tatyova") {
        vec!["Forest", "Island"]
    } else if lower.contains("chulane") {
        vec!["Forest", "Island", "Plains"]
    } else if lower.contains("kenrith") || lower.contains("the ur-dragon") {
        vec!["Forest", "Island", "Swamp", "Mountain", "Plains"]
    } else {
        vec!["Island", "Swamp", "Mountain", "Forest", "Plains"]
    };
    let basics = if basics.is_empty() {
        &["Island"][..]
    } else {
        &basics[..]
    };
    (0..count)
        .map(|index| basics[index % basics.len()])
        .collect()
}

fn dimir_land_names(count: usize) -> Vec<&'static str> {
    let basics_and_fetches = [
        "Island",
        "Island",
        "Island",
        "Island",
        "Island",
        "Island",
        "Swamp",
        "Swamp",
        "Swamp",
        "Swamp",
        "Swamp",
        "Swamp",
        "Polluted Delta",
        "Underground Sea",
        "Watery Grave",
        "Drowned Catacomb",
        "Morphic Pool",
        "Sunken Hollow",
        "Command Tower",
        "Reliquary Tower",
        "Tainted Isle",
        "Darkwater Catacombs",
        "Choked Estuary",
        "Shipwreck Marsh",
        "Fetid Pools",
        "Creeping Tar Pit",
        "River of Tears",
        "Riptide Laboratory",
        "Otawara, Soaring City",
        "Takenuma, Abandoned Mire",
        "Minamo, School at Water's Edge",
        "Shizo, Death's Storehouse",
        "Bojuka Bog",
        "Cavern of Souls",
        "Nykthos, Shrine to Nyx",
    ];

    let mut lands = vec!["Island"; 12];
    lands.extend(["Swamp"; 12]);

    if let Ok(cards) = load_cache() {
        for name in basics_and_fetches.iter().skip(12) {
            if lands.len() == count {
                break;
            }
            let valid = cards
                .iter()
                .find(|card| card.name.eq_ignore_ascii_case(name))
                .is_some_and(|card| {
                    card.color_identity.is_empty()
                        || card
                            .color_identity
                            .iter()
                            .all(|color| matches!(color.as_str(), "U" | "B"))
                });
            if valid {
                lands.push(name);
            }
        }
    }

    while lands.len() < count {
        lands.push("Island");
    }
    lands
}
