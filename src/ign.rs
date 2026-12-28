//! IGN: informações e imagens pelo nome do jogo, só em inglês. Portado do Hatband.
use crate::{
    http,
    media::{Details, plain_text},
    t,
};
use anyhow::{Result, bail};
use serde_json::{Value, json};

const ENDPOINT: &str = "https://mollusk.apis.ign.com/graphql";
const SEARCH: &str = "e1c2e012a21b4a98aaa618ef1b43eb0cafe9136303274a34f5d9ea4f2446e884";
const GALLERY: &str = "06204b0f0871f8382e3adab7d1c59399e6c17ac94bff575c20a12ebf9d880b86";
const DETAILS: &str = "query ObjectSelectByTypeAndSlug($objectType: ObjectType!, $slug: String!, $state: State) { \
    objectSelectByTypeAndSlug(type: $objectType, slug: $slug, state: $state) { \
    metadata { descriptions { long short } } genres { name } producers { name } publishers { name } \
    objectRegions { region releases { date } } } }";

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub slug: String,
    pub name: String,
    pub image: Option<String>,
}

enum Query<'a> {
    /// Consulta que o servidor já conhece, pelo hash.
    Known(&'a str),
    Text(&'a str),
}

fn call(operation: &str, variables: Value, query: Query) -> Result<Value> {
    let variables = variables.to_string();
    let known;
    let last = match query {
        Query::Known(hash) => {
            known = json!({ "persistedQuery": { "version": 1, "sha256Hash": hash } }).to_string();
            ("extensions", known.as_str())
        }
        Query::Text(text) => ("query", text),
    };
    let headers = [
        ("Referer", "https://www.ign.com/reviews/games"),
        ("Accept", "application/json"),
        ("apollographql-client-name", "kraken"),
        ("apollographql-client-version", "v0.67.0"),
        ("apollo-require-preflight", "true"),
    ];
    let body =
        http::get_with(ENDPOINT, &[("operationName", operation), ("variables", &variables), last], &headers)?.ok()?;
    if body["errors"].as_array().is_some_and(|errors| !errors.is_empty()) {
        bail!(t!("a IGN recusou a consulta"));
    }
    Ok(body)
}

pub fn search(title: &str) -> Result<Vec<Entry>> {
    let variables = json!({ "term": title.trim(), "count": 20, "objectType": "Game" });
    Ok(parse_search(&call("SearchObjectsByName", variables, Query::Known(SEARCH))?))
}

fn parse_search(body: &Value) -> Vec<Entry> {
    let list = body["data"]["searchObjectsByName"]["objects"].as_array();
    list.into_iter()
        .flatten()
        .filter_map(|item| {
            Some(Entry {
                slug: item["slug"].as_str()?.into(),
                name: item["metadata"]["names"]["name"].as_str()?.trim().into(),
                image: item["primaryImage"]["url"].as_str().map(Into::into),
            })
        })
        .collect()
}

pub fn details(entry: &Entry) -> Result<Details> {
    let variables = json!({ "slug": entry.slug, "objectType": "Game", "state": "Published" });
    let body = call("ObjectSelectByTypeAndSlug", variables, Query::Text(DETAILS))?;
    Ok(parse_details(&body, &entry.name))
}

fn parse_details(body: &Value, name: &str) -> Details {
    let game = &body["data"]["objectSelectByTypeAndSlug"];
    let names = |key: &str| {
        let list = game[key].as_array().into_iter().flatten();
        list.filter_map(|item| item["name"].as_str()).collect::<Vec<_>>().join(", ")
    };
    let descriptions = &game["metadata"]["descriptions"];
    let description = descriptions["long"].as_str().or(descriptions["short"].as_str()).unwrap_or_default();
    let regions = game["objectRegions"].as_array();
    let region =
        regions.and_then(|list| list.iter().find(|region| region["region"].as_str() == Some("US")).or(list.first()));
    let dates = region.and_then(|region| region["releases"].as_array()).into_iter().flatten();
    Details {
        source: "IGN",
        name: name.into(),
        description: plain_text(description),
        developer: names("producers"),
        publisher: names("publishers"),
        genres: names("genres"),
        released: dates.filter_map(|release| release["date"].as_str()).min().unwrap_or_default().into(),
        appid: None,
    }
}

pub fn gallery(entry: &Entry) -> Result<Vec<String>> {
    let variables = json!({ "slug": entry.slug, "objectType": "Game", "count": 10 });
    let body = call("ObjectImageGallery", variables, Query::Known(GALLERY))?;
    let list = body["data"]["objectSelectByTypeAndSlug"]["imageGallery"]["images"].as_array();
    let urls = list.into_iter().flatten().filter_map(|image| image["url"].as_str());
    Ok(urls.filter(|url| url.starts_with("https://")).map(Into::into).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_busca_e_detalhes() {
        let body = json!({ "data": { "searchObjectsByName": { "objects": [
            { "slug": "hades", "metadata": { "names": { "name": "Hades" } }, "primaryImage": { "url": "https://x/a.png" } },
            { "slug": null }
        ] } } });
        let found = parse_search(&body);
        assert_eq!(
            found,
            [Entry { slug: "hades".into(), name: "Hades".into(), image: Some("https://x/a.png".into()) }]
        );
        let body = json!({ "data": { "objectSelectByTypeAndSlug": {
            "metadata": { "descriptions": { "long": "Defy &amp; fight.\n<p>Again</p>" } },
            "genres": [{ "name": "Action" }, { "name": "RPG" }],
            "producers": [{ "name": "Supergiant" }], "publishers": null,
            "objectRegions": [
                { "region": "UK", "releases": [{ "date": "2010-01-01" }] },
                { "region": "US", "releases": [{ "date": "2021-08-13" }, { "date": "2018-12-06" }] }]
        } } });
        let details = parse_details(&body, "Hades");
        assert_eq!(details.description, "Defy & fight. Again");
        assert_eq!((details.genres.as_str(), details.released.as_str()), ("Action, RPG", "2018-12-06"));
    }
}
