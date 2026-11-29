use crate::data::load_cache;
use crate::facts::FactSummary;
use crate::model::{Card, Deck, DeckCard, DeckRequest};
use std::collections::{HashMap, HashSet};

const CONSERVATIVE_DENYLIST: &[&str] = &[
    "Black Lotus",
    "Ancestral Recall",
    "Time Walk",
    "Mox Emerald",
    "Mox Jet",
    "Mox Pearl",
    "Mox Ruby",
    "Mox Sapphire",
    "The One Ring",
    "Mana Crypt",
    "Jeweled Lotus",
    "Griselbrand",
    "Expropriate",
    "Emrakul, the Aeons' Torn",
    "Iona, Shield of Emeria",
    "Panoptic Mirror",
    "Time Stretch",
    "Temporal Mastery",
    "Walk the Aeons",
    "Sundering Titan",
    "Hullbreacher",
    "Demonic Consultation",
    "Thassa's Oracle",
    "Underworld Breach",
    "Tainted Pact",
    "Ad Nauseam",
];

pub fn build(request: &DeckRequest) -> Deck {
    let identity = commander_identity(&request.commander);
    let (cards, estimated) = match load_cache() {
        Ok(cards) if !cards.is_empty() => (cards, false),
        _ => (fallback_cards(&identity), true),
    };

    let facts = crate::facts::for_commander(&request.commander);
    build_with_cards_and_facts(request, cards, estimated, &facts)
}

pub fn build_with_cards(request: &DeckRequest, cards: Vec<Card>, estimated: bool) -> Deck {
    build_with_cards_and_facts(request, cards, estimated, &FactSummary::default())
}

pub fn build_with_cards_and_facts(
    request: &DeckRequest,
    cards: Vec<Card>,
    estimated: bool,
    facts: &FactSummary,
) -> Deck {
    let bracket = normalize_bracket(request.bracket);
    let identity = commander_identity(&request.commander);
    let mut cards = cards;

    let excluded: HashSet<String> = request
        .exclude
        .iter()
        .map(|name| name.to_lowercase())
        .collect();
    cards.retain(|card| {
        let name = card.name.to_lowercase();
        if excluded.contains(&name) {
            return false;
        }
        if bracket < 5
            && CONSERVATIVE_DENYLIST
                .iter()
                .any(|banned| banned.eq_ignore_ascii_case(&card.name))
        {
            return false;
        }
        commander_legal(card) && identity_ok(card, &identity)
    });

    let includes: Vec<String> = request
        .include
        .iter()
        .map(|name| name.to_lowercase())
        .collect();
    for name in &includes {
        if cards.iter().any(|card| card.name.to_lowercase() == *name) {
            continue;
        }
        if let Some(card) = fallback_cards(&identity)
            .into_iter()
            .find(|card| card.name.to_lowercase() == *name)
        {
            if identity_ok(&card, &identity) && commander_legal(&card) {
                cards.push(card);
            }
        }
    }

    cards.sort_by(|a, b| {
        score_card_with_facts(b, request, facts)
            .cmp(&score_card_with_facts(a, request, facts))
            .then_with(|| a.name.cmp(&b.name))
    });

    let target = 99 - land_count(bracket);
    let mut selected: Vec<DeckCard> = Vec::new();
    let mut names = HashSet::new();

    for name in &includes {
        if let Some(card) = cards.iter().find(|card| card.name.to_lowercase() == *name) {
            let key = card.name.to_lowercase();
            if names.insert(key) {
                let score = score_card_with_facts(card, request, facts);
                selected.push(DeckCard {
                    card: card.clone(),
                    role: infer_role(card),
                    score,
                });
            }
        }
    }

    let forced_land_count = selected.iter().filter(|entry| entry.card.is_land()).count();
    let selection_target = target + forced_land_count;

    for card in &cards {
        if selected.len() == selection_target {
            break;
        }
        if card.is_land() {
            continue;
        }
        if names.contains(&card.name.to_lowercase()) {
            continue;
        }
        let score = score_card_with_facts(card, request, facts);
        selected.push(DeckCard {
            card: card.clone(),
            role: infer_role(card),
            score,
        });
        names.insert(card.name.to_lowercase());
    }

    if selected.len() < selection_target {
        for card in fallback_cards(&identity)
            .into_iter()
            .filter(|card| !card.is_land())
        {
            if selected.len() == selection_target {
                break;
            }
            if names.contains(&card.name.to_lowercase()) {
                continue;
            }
            if excluded.contains(&card.name.to_lowercase()) {
                continue;
            }
            if !identity_ok(&card, &identity) || !commander_legal(&card) {
                continue;
            }
            if bracket < 5
                && CONSERVATIVE_DENYLIST
                    .iter()
                    .any(|b| b.eq_ignore_ascii_case(&card.name))
            {
                continue;
            }
            names.insert(card.name.to_lowercase());
            let role = infer_role(&card);
            let score = score_card_with_facts(&card, request, facts);
            selected.push(DeckCard { card, role, score });
        }
    }

    Deck {
        commander: request.commander.clone(),
        bracket,
        cards: selected,
        estimated,
        target_land_count: facts
            .edhrec_land_count
            .filter(|count| *count >= 28 && *count <= 40),
    }
}

fn commander_legal(card: &Card) -> bool {
    match card.legalities.get("commander") {
        Some(status) => status == "legal" || status == "restricted",
        None => true,
    }
}

fn identity_ok(card: &Card, identity: &[String]) -> bool {
    card.color_identity.is_empty()
        || card.color_identity.iter().all(|color| {
            color.eq_ignore_ascii_case("C")
                || identity
                    .iter()
                    .any(|owned| owned.eq_ignore_ascii_case(color))
        })
}

fn score_card_with_facts(card: &Card, request: &DeckRequest, facts: &FactSummary) -> i32 {
    let mut score = score_card(card, request);
    let name = card.name.to_lowercase();

    for (research_name, synergy) in &facts.edhrec_cards {
        if research_name.eq_ignore_ascii_case(&card.name) {
            score += (synergy * 1000.0).round() as i32;
            score += 300;
            break;
        }
    }

    if facts
        .spellbook_cards
        .iter()
        .any(|research_name| research_name.eq_ignore_ascii_case(&name))
    {
        score += 75;
    }

    let tags = facts.edhrec_tags.join(" ").to_lowercase();
    if tags.contains("politics") && card.oracle().to_lowercase().contains("opponent") {
        score += 12;
    }
    if tags.contains("theft") && card.oracle().to_lowercase().contains("control") {
        score += 18;
    }
    if tags.contains("discard")
        && (card.oracle().to_lowercase().contains("discard")
            || card.oracle().to_lowercase().contains("hand"))
    {
        score += 18;
    }

    score
}

fn score_card(card: &Card, request: &DeckRequest) -> i32 {
    let text = format!("{} {}", card.oracle(), card.keywords.join(" ")).to_lowercase();
    let name = card.name.to_lowercase();
    let context = format!(
        "{} {}",
        request.theme.as_deref().unwrap_or_default(),
        request.win_condition.as_deref().unwrap_or_default()
    )
    .to_lowercase();
    let mut score = 0;
    if text.contains("draw") || text.contains("scry") {
        score += 12;
    }
    if text.contains("land") && (text.contains("search") || text.contains("put")) {
        score += 10;
    }
    if text.contains("destroy") || text.contains("exile") {
        score += 8;
    }
    if text.contains("opponent") {
        score += 5;
    }
    if text.contains("each opponent") {
        score += 10;
    }
    if text.contains("token") {
        score += 7;
    }
    if card.cmc <= 3.0 {
        score += 4;
    }
    if request.bracket >= 4
        && (text.contains("tutor")
            || text.contains("search your library")
            || text.contains("extra turn")
            || text.contains("infinite"))
    {
        score += 9;
    }
    if request.bracket == 5 {
        score += 5;
    }
    if let (Some(budget), Some(Some(price))) = (request.budget, card.prices.get("usd")) {
        if let Ok(price) = price.parse::<f64>() {
            if price <= budget {
                score += 8;
            } else {
                score -= 12;
            }
        }
    }
    for word in context.split_whitespace().filter(|word| word.len() > 3) {
        if text.contains(word) || name.contains(word) {
            score += 6;
        }
    }
    score
}

fn infer_role(card: &Card) -> String {
    let text = format!("{} {}", card.type_line, card.oracle()).to_lowercase();
    if text.contains("counter") || text.contains("destroy") || text.contains("exile") {
        "Removal".to_string()
    } else if text.contains("draw") || text.contains("scry") {
        "Card advantage".to_string()
    } else if text.contains("land") && (text.contains("search") || text.contains("ramp")) {
        "Ramp".to_string()
    } else if text.contains("creature") && text.contains("token") {
        "Board presence".to_string()
    } else if text.contains("win") || text.contains("opponent") {
        "Win/support".to_string()
    } else {
        "Utility".to_string()
    }
}

fn commander_identity(commander: &str) -> Vec<String> {
    let lower = commander.to_lowercase();
    let mut result = Vec::new();
    let identities: HashMap<&str, &str> = HashMap::from([
        ("atraxa", "W U B G"),
        ("kenrith", "W U B R G"),
        ("krenko", "R"),
        ("muldrotha", "U B G"),
        ("the ur-dragon", "W U B R G"),
        ("jon irenicus", "U B"),
        ("tatyova", "U G"),
        ("kaalia", "W B R"),
        ("chulane", "W U G"),
    ]);
    for (name, colors) in identities {
        if lower.contains(name) {
            result = colors.split_whitespace().map(str::to_string).collect();
            break;
        }
    }
    result
}

fn fallback_cards(identity: &[String]) -> Vec<Card> {
    if identity.len() == 2
        && identity.iter().any(|color| color == "U")
        && identity.iter().any(|color| color == "B")
    {
        return dimir_fallback_cards();
    }
    let names = [
        "Sol Ring",
        "Arcane Signet",
        "Commander's Sphere",
        "Talisman of Dominance",
        "Mind Stone",
        "Fellwar Stone",
        "Sky Diamond",
        "Charcoal Diamond",
        "Cultivate",
        "Kodama's Reach",
        "Rampant Growth",
        "Explore",
        "Farseek",
        "Nature's Lore",
        "Three Visits",
        "Sakura-Tribe Elder",
        "Wood Elves",
        "Solemn Simulacrum",
        "Eternal Witness",
        "Beast Within",
        "Generous Gift",
        "Counterspell",
        "Arcane Denial",
        "Negate",
        "Cancel",
        "Swords to Plowshares",
        "Path to Exile",
        "Lightning Bolt",
        "Heroic Intervention",
        "Swiftfoot Boots",
        "Lightning Greaves",
        "Rhystic Study",
        "Mystic Remora",
        "Phyrexian Arena",
        "Night's Whisper",
        "Sign in Blood",
        "Divination",
        "Ponder",
        "Preordain",
        "Brainstorm",
        "Cyclonic Rift",
        "Blasphemous Act",
        "Wrath of God",
        "Damnation",
        "Supreme Verdict",
        "Toxic Deluge",
        "Farewell",
        "Austere Command",
        "Fact or Fiction",
        "Mulldrifter",
        "Ghostly Flicker",
        "Reanimate",
        "Animate Dead",
        "Living Death",
        "Grim Tutor",
        "Profane Tutor",
        "Demonic Tutor",
        "Enlightened Tutor",
        "Vampiric Tutor",
        "Opt",
        "Consider",
        "Impulse",
        "Borne Upon a Wind",
        "Izzet Charm",
        "Anguished Unmaking",
        "Putrefy",
        "Harmonize",
        "Shamanic Revelation",
        "Rites of Flourishing",
        "Migration Path",
        "Springbloom Druid",
        "Azusa, Lost but Seeking",
        "Oracle of Mul Daya",
        "Exploration",
        "Crop Rotation",
        "Wayfarer's Bauble",
        "Worn Powerstone",
        "Coalition Relic",
        "Chromatic Lantern",
        "Decanter of Endless Water",
        "Thran Dynamo",
        "Gilded Lotus",
        "Everflowing Chalice",
        "Thought Vessel",
        "Reliquary Tower",
        "Darksteel Ingot",
        "Crashing Drawbridge",
        "Dawnglade Regent",
        "Seedborn Muse",
        "Teferi's Protection",
        "Hero's Downfall",
        "Go for the Throat",
        "Assassin's Trophy",
        "Murder",
        "Infernal Grasp",
        "Terminate",
        "Boros Charm",
        "Smothering Tithe",
        "Spectator Seating",
        "Mystic Monastery",
        "Ancient Tomb",
        "Mirari's Wake",
        "Doubling Season",
        "Parallel Lives",
        "Anointed Procession",
        "Avacyn's Pilgrim",
        "Elvish Mystic",
    ];
    names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let (cmc, type_line) = if name.contains("Ring")
                || name.contains("Stone")
                || name.contains("Relic")
                || name.contains("Thran")
                || name.contains("Lotus")
                || name.contains("Chalice")
                || name.contains("Dynamo")
                || name.contains("Greaves")
                || name.contains("Boots")
                || name.contains("Bauble")
                || name.contains("Lantern")
                || name.contains("Signet")
                || name.contains("Sphere")
                || name.contains("Crystal")
                || name.contains("Talisman")
                || name.contains("Diamond")
            {
                (index as f64 % 4.0 + 1.0, "Artifact")
            } else if name.contains("Cultivate")
                || name.contains("Reach")
                || name.contains("Growth")
                || name.contains("Farseek")
                || name.contains("Fetch")
                || name.contains("Migration")
                || name.contains("Exploration")
                || name.contains("Crop")
                || name.contains("Oracle")
                || name.contains("Mystic")
            {
                (2.0, "Sorcery")
            } else {
                (3.0, "Instant or Sorcery")
            };
            Card {
                name: name.to_string(),
                mana_cost: None,
                cmc,
                color_identity: fallback_card_identity(name, identity),
                type_line: type_line.to_string(),
                oracle_text: Some(
                    match index % 5 {
                        0 => "Draw a card.",
                        1 => "Destroy target permanent.",
                        2 => "Search your library for a card.",
                        3 => "Create a token.",
                        _ => "Each opponent loses life.",
                    }
                    .to_string(),
                ),
                legalities: HashMap::from([("commander".to_string(), "legal".to_string())]),
                prices: HashMap::new(),
                keywords: Vec::new(),
            }
        })
        .collect()
}

fn fallback_card_identity(name: &str, identity: &[String]) -> Vec<String> {
    let explicit: &[&str] = match name {
        "Swords to Plowshares"
        | "Path to Exile"
        | "Enlightened Tutor"
        | "Wrath of God"
        | "Austere Command"
        | "Farewell"
        | "Smothering Tithe"
        | "Teferi's Protection"
        | "Spectator Seating"
        | "Boros Charm"
        | "Anguished Unmaking"
        | "Avacyn's Pilgrim" => &["W"],
        "Cultivate"
        | "Kodama's Reach"
        | "Rampant Growth"
        | "Farseek"
        | "Nature's Lore"
        | "Three Visits"
        | "Sakura-Tribe Elder"
        | "Wood Elves"
        | "Exploration"
        | "Crop Rotation"
        | "Azusa, Lost but Seeking"
        | "Oracle of Mul Daya"
        | "Springbloom Druid"
        | "Wayfinder's Bauble"
        | "Migration Path"
        | "Harmonize"
        | "Shamanic Revelation"
        | "Beast Within"
        | "Generous Gift"
        | "Assassin's Trophy"
        | "Elvish Mystic"
        | "Mirari's Wake"
        | "Anointed Procession"
        | "Putrefy" => &["G"],
        "Lightning Bolt" | "Blasphemous Act" | "Terminate" | "Izzet Charm"
        | "Borne Upon a Wind" | "Mystic Monastery" => &["R"],
        "Arcane Signet"
        | "Commander's Sphere"
        | "Talisman of Dominance"
        | "Mind Stone"
        | "Fellwar Stone"
        | "Sky Diamond"
        | "Charcoal Diamond"
        | "Solemn Simulacrum"
        | "Swiftfoot Boots"
        | "Lightning Greaves"
        | "Worn Powerstone"
        | "Coalition Relic"
        | "Chromatic Lantern"
        | "Decanter of Endless Water"
        | "Thran Dynamo"
        | "Gilded Lotus"
        | "Everflowing Chalice"
        | "Thought Vessel"
        | "Reliquary Tower"
        | "Darksteel Ingot"
        | "Crashing Drawbridge"
        | "Dawnglade Regent"
        | "Ancient Tomb"
        | "Doubling Season"
        | "Parallel Lives" => &[],
        _ => return identity.to_vec(),
    };

    let result: Vec<String> = explicit
        .iter()
        .filter(|color| {
            identity
                .iter()
                .any(|owned| owned.eq_ignore_ascii_case(color))
        })
        .map(|color| (*color).to_string())
        .collect();

    if identity.is_empty() {
        explicit.iter().map(|color| (*color).to_string()).collect()
    } else if result.is_empty() {
        vec!["C".to_string()]
    } else {
        result
    }
}

fn dimir_fallback_cards() -> Vec<Card> {
    let entries = [
        ("Sol Ring", "C"),
        ("Arcane Signet", "C"),
        ("Commander's Sphere", "C"),
        ("Dimir Signet", "C"),
        ("Talisman of Dominance", "C"),
        ("Mind Stone", "C"),
        ("Fellwar Stone", "C"),
        ("Thought Vessel", "C"),
        ("Worn Powerstone", "C"),
        ("Solemn Simulacrum", "C"),
        ("Swiftfoot Boots", "C"),
        ("Lightning Greaves", "C"),
        ("Wayfarer's Bauble", "C"),
        ("Darksteel Ingot", "C"),
        ("Gilded Lotus", "C"),
        ("Sky Diamond", "U"),
        ("Charcoal Diamond", "B"),
        ("Reliquary Tower", "C"),
        ("Counterspell", "U"),
        ("Arcane Denial", "U"),
        ("Negate", "U"),
        ("Cancel", "U"),
        ("Brainstorm", "U"),
        ("Ponder", "U"),
        ("Preordain", "U"),
        ("Mystic Remora", "U"),
        ("Rhystic Study", "U"),
        ("Mulldrifter", "U"),
        ("Fact or Fiction", "U"),
        ("Ghostly Flicker", "U"),
        ("Cyclonic Rift", "U"),
        ("Baral, Chief of Compliance", "U"),
        ("Night's Whisper", "B"),
        ("Sign in Blood", "B"),
        ("Phyrexian Arena", "B"),
        ("Reanimate", "B"),
        ("Animate Dead", "B"),
        ("Living Death", "B"),
        ("Demonic Tutor", "B"),
        ("Grim Tutor", "B"),
        ("Vampiric Tutor", "B"),
        ("Profane Tutor", "B"),
        ("Hero's Downfall", "B"),
        ("Go for the Throat", "B"),
        ("Murder", "B"),
        ("Infernal Grasp", "B"),
        ("Toxic Deluge", "B"),
        ("Damnation", "B"),
        ("Thoughtseize", "B"),
        ("Diabolic Intent", "B"),
        ("Wishclaw Talisman", "B"),
        ("Drown in the Loch", "U"),
        ("Feed the Swarm", "B"),
        ("Duress", "B"),
        ("Inquisition of Kozilek", "B"),
        ("Fatal Push", "B"),
        ("Defile", "B"),
        ("Opposition Agent", "B"),
        ("Gray Merchant of Asphodel", "B"),
        ("Ravenform", "U"),
        ("Spell Pierce", "U"),
        ("Force of Negation", "U"),
        ("Daze", "U"),
        ("Mana Drain", "U"),
        ("Jace, the Mind Sculptor", "U"),
        ("Thief of Sanity", "U"),
        ("Ashiok, Nightmare Weaver", "U"),
        ("Ashiok, Nightmare Muse", "U"),
        ("Sheoldred, the Apocalypse", "B"),
        ("Sheoldred, Whispering One", "B"),
        ("Plague Engineer", "B"),
        ("Baleful Strix", "C"),
    ];

    entries
        .into_iter()
        .enumerate()
        .map(|(index, (name, color))| Card {
            name: name.to_string(),
            mana_cost: None,
            cmc: 3.0,
            color_identity: if color == "C" {
                Vec::new()
            } else {
                vec![color.to_string()]
            },
            type_line: if color == "C" {
                "Artifact".to_string()
            } else {
                "Instant or Sorcery".to_string()
            },
            oracle_text: Some(match index % 4 {
                0 => "Draw a card.".to_string(),
                1 => "Destroy or counter target spell or permanent.".to_string(),
                2 => "Search your library for a card.".to_string(),
                3 => "Tutor or win the game.".to_string(),
                _ => unreachable!(),
            }),
            legalities: HashMap::from([("commander".to_string(), "legal".to_string())]),
            prices: HashMap::new(),
            keywords: Vec::new(),
        })
        .collect()
}

pub fn normalize_bracket(bracket: u8) -> u8 {
    if bracket < 1 {
        1
    } else if bracket > 5 {
        5
    } else {
        bracket
    }
}

pub fn land_count(bracket: u8) -> usize {
    if normalize_bracket(bracket) == 5 {
        30
    } else {
        36
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DeckRequest;

    fn card(name: &str, identity: &[&str]) -> Card {
        Card {
            name: name.to_string(),
            mana_cost: Some("{1}".to_string()),
            cmc: 2.0,
            color_identity: identity.iter().map(|color| (*color).to_string()).collect(),
            type_line: "Instant".to_string(),
            oracle_text: Some("Draw a card.".to_string()),
            legalities: HashMap::from([("commander".to_string(), "legal".to_string())]),
            prices: HashMap::new(),
            keywords: Vec::new(),
        }
    }

    fn request(bracket: u8) -> DeckRequest {
        DeckRequest {
            commander: "Krenko, Mob Boss".to_string(),
            bracket,
            theme: None,
            win_condition: None,
            budget: None,
            include: Vec::new(),
            exclude: Vec::new(),
        }
    }

    fn valid_cards(count: usize) -> Vec<Card> {
        (0..count)
            .map(|index| card(&format!("Red Valid Card {index}"), &["R"]))
            .collect()
    }

    #[test]
    fn builds_exactly_100_cards_with_default_land_count() {
        let deck = build_with_cards(&request(3), valid_cards(100), false);

        assert_eq!(deck.total_card_count(), 100);
        assert_eq!(deck.cards.len(), 63);
        assert_eq!(land_count(deck.bracket), 36);
    }

    #[test]
    fn builds_exactly_100_cards_with_30_lands_at_bracket_5() {
        let deck = build_with_cards(&request(5), valid_cards(100), false);

        assert_eq!(deck.total_card_count(), 100);
        assert_eq!(deck.cards.len(), 69);
        assert_eq!(land_count(deck.bracket), 30);
    }

    #[test]
    fn dimir_fallback_refill_excludes_wrong_colors_and_placeholders() {
        let mut request = request(4);
        request.commander = "Jon Irenicus, Shattered One".to_string();
        let deck = build_with_cards(&request, Vec::new(), true);

        assert!(deck.cards.iter().all(|entry| {
            entry.card.color_identity.is_empty()
                || entry
                    .card
                    .color_identity
                    .iter()
                    .all(|color| color == "U" || color == "B")
        }));
        assert!(deck.cards.iter().all(|entry| {
            entry.card.name != "Stubbornness" && !entry.card.name.starts_with("Estimated Card")
        }));
    }

    #[test]
    fn dimir_fallback_excludes_green_cards() {
        let identity = vec!["U".to_string(), "B".to_string()];
        assert!(
            dimir_fallback_cards()
                .iter()
                .all(|card| card.name != "Abrupt Decay")
        );
        assert!(
            fallback_cards(&identity)
                .iter()
                .all(|card| card.name != "Abrupt Decay")
        );
    }

    #[test]
    fn unknown_forced_inclusion_is_not_manufactured() {
        let mut request = request(4);
        request.commander = "Jon Irenicus, Shattered One".to_string();
        request.include = vec!["Card That Does Not Exist".to_string()];
        let deck = build_with_cards(&request, dimir_fallback_cards(), true);
        assert!(deck.cards.iter().all(|entry| {
            !entry.card.name.starts_with("Estimated Card")
                && entry.card.name != "Card That Does Not Exist"
        }));
    }

    #[test]
    fn fallback_pool_excludes_invalid_stubbornness_card() {
        let identity = vec!["U".to_string(), "B".to_string()];
        assert!(
            fallback_cards(&identity)
                .iter()
                .all(|card| card.name != "Stubbornness")
        );
    }

    #[test]
    fn red_commander_excludes_blue_cards() {
        let mut cards = valid_cards(100);
        cards.push(card("Blue Card", &["U"]));
        let deck = build_with_cards(&request(3), cards, false);

        assert!(
            !deck
                .cards
                .iter()
                .any(|entry| entry.card.name == "Blue Card")
        );
        assert!(
            deck.cards
                .iter()
                .all(|entry| { entry.card.color_identity.iter().all(|color| color == "R") })
        );
    }

    #[test]
    fn excludes_cards_illegal_in_commander() {
        let mut cards = valid_cards(100);
        let mut banned = card("Commander Banned Card", &["R"]);
        banned
            .legalities
            .insert("commander".to_string(), "banned".to_string());
        cards.push(banned);
        let deck = build_with_cards(&request(3), cards, false);

        assert!(
            !deck
                .cards
                .iter()
                .any(|entry| entry.card.name == "Commander Banned Card")
        );
    }

    #[test]
    fn forced_exclusion_removes_matching_card() {
        let mut cards = valid_cards(100);
        cards.push(card("Forced Out", &["R"]));
        let mut request = request(3);
        request.exclude = vec!["Forced Out".to_string()];
        let deck = build_with_cards(&request, cards, false);

        assert!(
            !deck
                .cards
                .iter()
                .any(|entry| entry.card.name == "Forced Out")
        );
    }

    #[test]
    fn bracket_outside_1_to_5_is_normalized() {
        assert_eq!(normalize_bracket(0), 1);
        assert_eq!(normalize_bracket(6), 5);
        assert_eq!(land_count(0), 36);
        assert_eq!(land_count(6), 30);
    }

    #[test]
    fn forced_land_replaces_a_generated_land_slot() {
        let mut request = request(3);
        request.commander = "Jon Irenicus, Shattered One".to_string();
        request.include = vec!["Island".to_string()];
        let mut cards = valid_cards(100);
        let mut island = card("Island", &["U"]);
        island.type_line = "Basic Land".to_string();
        cards.push(island);

        let deck = build_with_cards(&request, cards, false);

        assert_eq!(
            deck.cards
                .iter()
                .filter(|entry| entry.card.name == "Island")
                .count(),
            1
        );
        assert_eq!(deck.total_card_count(), 100);
    }

    #[test]
    fn forced_inclusion_remains_in_otherwise_valid_deck() {
        let mut cards = valid_cards(100);
        cards.push(card("Forced In", &["R"]));
        let mut request = request(3);
        request.include = vec!["Forced In".to_string()];
        let deck = build_with_cards(&request, cards, false);

        assert_eq!(
            deck.cards
                .iter()
                .filter(|entry| entry.card.name == "Forced In")
                .count(),
            1
        );
        assert_eq!(deck.total_card_count(), 100);
    }
}
