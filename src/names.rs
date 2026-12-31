//! People's full names, which the merges don't have.

use std::collections::HashMap;

use serde_json::Value;

use crate::forge::{Forge, Problem, parse, run};

/// How many people to ask about at once.
pub const BATCH: usize = 50;

/// The full name of everyone who was asked about, by login. Nothing for bots and people without one.
pub type Names = HashMap<String, Option<String>>;

pub fn fetch(forge: Forge, host: &str, logins: &[String]) -> Result<Names, Problem> {
    let query = match forge {
        Forge::GitLab => {
            let who = serde_json::to_string(logins).map_err(|e| e.to_string())?;
            format!(
                "query={{ users(usernames: {who}, first: {BATCH}) {{ nodes {{ login: username name bot }} }} }}"
            )
        }
        Forge::GitHub => {
            let who: Vec<_> = logins.iter().map(|l| format!("user:{l}")).collect();
            let who = serde_json::to_string(&who.join(" ")).map_err(|e| e.to_string())?;
            format!(
                "query={{ users: search(type: USER, query: {who}, first: {BATCH}) {{ nodes {{ ... on User {{ login name }} }} }} }}"
            )
        }
    };
    let args = ["api", "graphql", "--hostname", host, "-f", &query];
    let found = decode(&run(forge.cli(), &args)?)?;
    let name = |login: &String| found.get(&login.to_lowercase()).cloned();
    Ok(logins.iter().map(|l| (l.clone(), name(l))).collect())
}

/// Full names by login in lower case.
fn decode(body: &[u8]) -> Result<HashMap<String, String>, String> {
    let data = parse::<Value>(body)?.unwrap_or_default();
    let nodes = data.pointer("/users/nodes").and_then(Value::as_array);
    let nodes = nodes.ok_or("unexpected response")?;
    let named = |node: &Value| {
        let login = node["login"].as_str()?.to_lowercase();
        let name = node["name"].as_str()?.trim();
        let person = node["bot"] != true && !name.is_empty() && name.to_lowercase() != login;
        person.then(|| (login, name.to_string()))
    };
    Ok(nodes.iter().filter_map(named).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_people_with_a_full_name_count() {
        let body = br#"{"data":{"users":{"nodes":[
            {"login":"Ada","name":" Ada Lovelace ","bot":false},
            {"login":"cleaner","name":"Clean Bot","bot":true},
            {"login":"grace","name":"Grace"},
            {"login":"linus","name":null},
            {"login":"empty","name":""},
            {}]}}}"#;
        let expected = HashMap::from([("ada".to_string(), "Ada Lovelace".to_string())]);
        assert_eq!(decode(body), Ok(expected));
        assert!(decode(b"{}").is_err());
    }
}
