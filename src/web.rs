use crate::data;
use crate::model::{Deck, DeckRequest};
use crate::{deck, export, facts};
use axum::{
    Form, Router,
    response::Html,
    routing::{get, post},
};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::io;

#[derive(Clone, Deserialize)]
struct BuildForm {
    commander: String,
    bracket: u8,
    theme: String,
    win_condition: String,
    include: String,
    exclude: String,
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn split(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn bracket_options(selected: u8) -> String {
    [
        (1, "1 Exhibition"),
        (2, "2 Core"),
        (3, "3 Upgraded"),
        (4, "4 Optimized"),
        (5, "5 cEDH"),
    ]
    .iter()
    .map(|(value, label)| {
        let selected_attr = if *value == selected { " selected" } else { "" };
        format!("<option value='{value}'{selected_attr}>{label}</option>")
    })
    .collect()
}

fn page(
    deck: Option<&Deck>,
    error: Option<&str>,
    form: Option<&BuildForm>,
    facts_html: &str,
) -> Html<String> {
    let commander = form.map(|v| v.commander.as_str()).unwrap_or("");
    let bracket = form.map(|v| v.bracket).unwrap_or(3);
    let theme = form.map(|v| v.theme.as_str()).unwrap_or("");
    let win_condition = form.map(|v| v.win_condition.as_str()).unwrap_or("");
    let include = form.map(|v| v.include.as_str()).unwrap_or("");
    let exclude = form.map(|v| v.exclude.as_str()).unwrap_or("");

    let mut rows = String::new();
    let mut export_text = String::new();
    if let Some(deck) = deck {
        export_text = export::archidekt_text(deck);
        let gaps = deck.gaps();
        if !gaps.is_empty() {
            rows.push_str(&format!(
                "<tr><td><strong>Deck review gap</strong></td><td>!</td><td>{}</td></tr>",
                escape(&gaps.join(" · "))
            ))
        }
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong></td><td>1</td><td>Commander</td></tr>",
            escape(&deck.commander)
        ));
        for entry in &deck.cards {
            rows.push_str(&format!(
                "<tr><td>{}</td><td>1</td><td>{}</td></tr>",
                escape(&entry.card.name),
                escape(&entry.role)
            ));
        }
        let mut land_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for land in export::land_names(deck) {
            *land_counts.entry(land).or_insert(0) += 1;
        }
        for (land, count) in land_counts {
            rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>Land</td></tr>",
                escape(land),
                count
            ));
        }
    }

    let error_html = error
        .map(|message| format!("<div class='error'>{}</div>", escape(message)))
        .unwrap_or_default();
    let cache_status =
        if fs::metadata(crate::data::CACHE_PATH).is_ok_and(|metadata| metadata.len() > 0) {
            "Scryfall cache available".to_string()
        } else {
            "Using demo/fallback cards. Refresh Scryfall for real data.".to_string()
        };

    Html(format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Commander Deck Builder</title>
<style>
:root{{color-scheme:dark;--bg:#101412;--panel:#181d1a;--line:#303a35;--ink:#edf1ef;--muted:#a9b3af;--accent:#f2c14e;--green:#77a88e}}
*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--ink);font-family:"Avenir Next",Avenir,"Segoe UI",sans-serif}}header{{height:64px;border-bottom:1px solid var(--line);display:flex;align-items:center;padding:0 24px}}main{{display:grid;grid-template-columns:340px 1fr;height:calc(100vh - 64px)}}aside{{border-right:1px solid var(--line);padding:20px;overflow:auto}}section{{overflow:auto;padding:20px}}label{{display:block;margin:14px 0 6px;color:var(--muted);font-size:13px}}input,select{{width:100%;height:42px;border:1px solid var(--line);border-radius:6px;background:#111512;color:var(--ink);padding:0 10px;font:inherit}}.actions{{display:flex;gap:8px;margin-top:18px}}button{{height:42px;border:0;border-radius:6px;background:var(--accent);color:#17150d;font-weight:800;padding:0 16px;cursor:pointer}}.copy{{background:var(--green);color:#08100b}}table{{width:100%;border-collapse:collapse}}th{{text-align:left;color:var(--muted);font-size:12px;border-bottom:1px solid var(--line);padding:8px}}td{{border-bottom:1px solid #242b27;padding:8px}}td:nth-child(2){{width:70px;text-align:center}}td:nth-child(3){{width:140px;color:var(--muted)}}.error{{margin-top:12px;border:1px solid #bd6a64;background:#35201e;padding:10px;border-radius:6px}}.facts{{margin-top:10px;border-top:1px solid var(--line);padding-top:10px;color:var(--muted);font-size:13px}}textarea{{position:absolute;left:-9999px}}@media(max-width:800px){{main{{grid-template-columns:1fr;height:auto}}aside{{border-right:0;border-bottom:1px solid var(--line)}}}}
</style></head><body>
<header><strong>Commander Deck Builder</strong></header>
<main><aside>
<form method="post" action="/build">
<label for="commander">Commander</label><input id="commander" name="commander" value="{}" required placeholder="Example: Jon Irenicus, Shattered One">
<label for="bracket">Bracket</label><select id="bracket" name="bracket">{}</select>
<label for="theme">Theme</label><input id="theme" name="theme" value="{}" placeholder="Optional">
<label for="win_condition">Win condition</label><input id="win_condition" name="win_condition" value="{}" placeholder="Optional">
<label for="include">Forced includes</label><input id="include" name="include" value="{}" placeholder="Comma-separated">
<label for="exclude">Forced excludes</label><input id="exclude" name="exclude" value="{}" placeholder="Comma-separated">
<div class="actions"><button type="submit">Generate deck</button><button type="button" class="copy" onclick="copyDeck()">Copy Archidekt list</button></div>
</form>
<div class="cache-status"><strong>Data:</strong> {}</div>
<form method="post" action="/refresh" style="margin-top:8px"><button type="submit">Refresh Scryfall</button></form>
{}\n
{}\n
<textarea id="deck-export">{}</textarea>
</aside><section><table><thead><tr><th>Card</th><th>Qty</th><th>Role</th></tr></thead><tbody>{}</tbody></table></section>
</main><script>function copyDeck(){{const box=document.getElementById('deck-export');box.select();navigator.clipboard.writeText(box.value);}}</script>
</body></html>"#,
        escape(commander),
        bracket_options(bracket),
        escape(theme),
        escape(win_condition),
        escape(include),
        escape(exclude),
        escape(&cache_status),
        error_html,
        facts_html,
        escape(&export_text),
        rows
    ))
}

async fn refresh_cache() -> Html<String> {
    let result = tokio::task::spawn_blocking(|| {
        data::refresh()
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
    .await
    .unwrap_or_else(|error| Err(error.to_string()));
    match result {
        Ok(_) => page(None, None, None, ""),
        Err(error) => page(
            None,
            Some(&format!("Scryfall refresh failed: {error}")),
            None,
            "",
        ),
    }
}

async fn home() -> Html<String> {
    page(None, None, None, "")
}

async fn build(Form(form): Form<BuildForm>) -> Html<String> {
    if form.commander.trim().is_empty() {
        return page(None, Some("A commander is required."), Some(&form), "");
    }

    let request = DeckRequest {
        commander: form.commander.trim().to_string(),
        bracket: form.bracket.clamp(1, 5),
        theme: (!form.theme.trim().is_empty()).then(|| form.theme.trim().to_string()),
        win_condition: (!form.win_condition.trim().is_empty())
            .then(|| form.win_condition.trim().to_string()),
        budget: None,
        include: split(&form.include),
        exclude: split(&form.exclude),
    };

    let work = tokio::task::spawn_blocking({
        let commander = request.commander.clone();
        move || {
            let fact_summary = facts::for_commander(&commander);
            let deck = deck::build(&request);
            (deck, fact_summary)
        }
    })
    .await;
    let (deck, fact_summary) = match work {
        Ok(value) => value,
        Err(_) => {
            return page(
                None,
                Some("Deck generation failed in the background worker."),
                Some(&form),
                "",
            );
        }
    };

    let mut facts_html = String::new();
    if !fact_summary.edhrec_tags.is_empty() {
        facts_html.push_str("<div class='facts'><strong>EDHREC themes</strong><br>");
        facts_html.push_str(&escape(&fact_summary.edhrec_tags.join(" · ")));
        facts_html.push_str("</div>");
    }
    if !fact_summary.edhrec_cards.is_empty() {
        facts_html.push_str("<div class='facts'><strong>EDHREC popular/synergy</strong><br>");
        for (name, synergy) in fact_summary.edhrec_cards.iter().take(8) {
            facts_html.push_str(&escape(name));
            facts_html.push_str(&format!(" ({:+.2})<br>", synergy));
        }
        facts_html.push_str("</div>");
    }
    if fact_summary.spellbook_count > 0 {
        facts_html.push_str(&format!(
            "<div class='facts'><strong>Commander Spellbook</strong><br>{} variants found<br>{}</div>",
            fact_summary.spellbook_count,
            escape(&fact_summary.spellbook_cards.join(" · "))
        ));
    }

    page(Some(&deck), None, Some(&form), &facts_html)
}

pub async fn run() -> io::Result<()> {
    let app = Router::new()
        .route("/", get(home))
        .route("/build", post(build))
        .route("/refresh", post(refresh_cache));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .map_err(io::Error::other)?;

    println!("Commander Deck Builder: http://127.0.0.1:3000");
    axum::serve(listener, app).await.map_err(io::Error::other)
}
