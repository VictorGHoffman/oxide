//! Bruno import: a collection folder (`bruno.json` + one `.bru` file per
//! request, sub-folders as folders, `environments/*.bru`), loose `.bru`
//! files, or the JSON file of Bruno's "Export collection".
//!
//! `.bru` files are first turned into the same shape as the JSON export, so
//! both go through one parser. The first environment becomes the collection's
//! variables. What Oxide cannot represent is skipped and reported back
//! through [`Summary::warnings`].

use std::path::Path;

use serde_json::{json, Map, Value};

use crate::apidog::{self, Dir, Entry};
use crate::model::*;
use crate::postman::{self, Counter, Summary};

const CONFIG: &str = "bruno.json";
const COLLECTION_FILE: &str = "collection.bru";
const FOLDER_FILE: &str = "folder.bru";
const ENVIRONMENTS: &str = "environments";

/// Whether a file belongs to a Bruno collection.
pub fn is_bruno_file(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".bru") || name == CONFIG
}

/// Whether `path` is a Bruno collection folder.
pub fn is_bruno_folder(path: &Path) -> bool {
    if path.join(CONFIG).is_file() {
        return true;
    }
    std::fs::read_dir(path).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".bru"))
    })
}

/// Reads a Bruno collection folder.
pub fn read_dir(path: &Path) -> Result<Dir, String> {
    apidog::read_tree(path, is_bruno_file)?
        .ok_or_else(|| "the folder has no Bruno request files (.bru).".into())
}

fn new_counter() -> Counter {
    Counter {
        requests: 0,
        folders: 0,
        warnings: Vec::new(),
    }
}

fn finish(
    tree: &mut Tree,
    name: &str,
    fallback: &str,
    entries: Vec<Entry>,
    mut variables: Vec<KeyValue>,
    mut counter: Counter,
) -> Result<Summary, String> {
    if counter.requests == 0 {
        return Err(counter
            .warnings
            .first()
            .cloned()
            .unwrap_or_else(|| "no Bruno requests were found.".into()));
    }
    let name = if name.trim().is_empty() { fallback } else { name.trim() };
    let collection = tree.add_collection();
    apidog::add_to_tree(tree, collection, entries, &mut counter);
    if !variables.last().is_some_and(KeyValue::is_blank) {
        variables.push(KeyValue::empty());
    }
    if let Some(node) = tree.get_mut(collection) {
        node.name = name.to_string();
        node.variables = variables;
        node.expanded = true;
        postman::collapse_folders(&mut node.children);
    }
    Ok(Summary {
        collection,
        name: name.to_string(),
        requests: counter.requests,
        folders: counter.folders,
        warnings: counter.warnings,
    })
}

/// A request or folder with its position (`seq`) among its siblings.
struct Sorted {
    seq: f64,
    name: String,
    entry: Entry,
}

fn sorted(mut items: Vec<Sorted>) -> Vec<Entry> {
    items.sort_by(|a, b| a.seq.total_cmp(&b.seq).then_with(|| a.name.cmp(&b.name)));
    items.into_iter().map(|s| s.entry).collect()
}

// ───────────────────────────── .bru files ─────────────────────────────

/// A `name { ... }` (or `name [ ... ]`) section of a `.bru` file.
struct Block {
    name: String,
    lines: Vec<String>,
}

fn parse_bru(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    while let Some(line) = lines.next() {
        let header = line.trim_end();
        if header.starts_with(char::is_whitespace) {
            continue;
        }
        let (name, close) = if let Some(name) = header.strip_suffix('{') {
            (name, "}")
        } else if let Some(name) = header.strip_suffix('[') {
            (name, "]")
        } else if let Some(name) = header.strip_suffix("{}") {
            blocks.push(Block {
                name: name.trim().to_string(),
                lines: Vec::new(),
            });
            continue;
        } else {
            continue;
        };
        let mut body = Vec::new();
        for line in lines.by_ref() {
            if line.trim_end() == close {
                break;
            }
            body.push(line.to_string());
        }
        blocks.push(Block {
            name: name.trim().to_string(),
            lines: body,
        });
    }
    blocks
}

fn block<'a>(blocks: &'a [Block], name: &str) -> Option<&'a Block> {
    blocks.iter().find(|b| b.name == name)
}

/// `key: value` lines; `~key: value` is a disabled row. `(enabled, key, value)`.
fn dict(block: Option<&Block>) -> Vec<(bool, String, String)> {
    let Some(block) = block else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut lines = block.lines.iter();
    while let Some(line) = lines.next() {
        let line = line.trim();
        // `@number`, `@object`, ...: type annotations of the next value.
        if line.is_empty() || line.starts_with('@') {
            continue;
        }
        let (enabled, line) = match line.strip_prefix('~') {
            Some(rest) => (false, rest),
            None => (true, line),
        };
        let (key, value) = line.split_once(':').unwrap_or((line, ""));
        let mut value = value.trim().to_string();
        // A multi-line value: `key: '''`, the lines, then `'''`.
        if value == "'''" {
            let mut body = Vec::new();
            for line in lines.by_ref() {
                if line.trim() == "'''" {
                    break;
                }
                body.push(line.trim_start());
            }
            value = body.join("\n");
        }
        out.push((enabled, key.trim().to_string(), value));
    }
    out
}

fn get(dict: &[(bool, String, String)], key: &str) -> String {
    dict.iter()
        .find(|(_, k, _)| k == key)
        .map(|(_, _, v)| v.clone())
        .unwrap_or_default()
}

/// The text inside a block, without the two spaces of indentation Bruno adds.
fn text_of(block: Option<&Block>) -> Option<String> {
    let block = block?;
    let lines: Vec<&str> = block
        .lines
        .iter()
        .map(|l| l.strip_prefix("  ").unwrap_or(l))
        .collect();
    Some(lines.join("\n"))
}

fn rows_json(dict: &[(bool, String, String)]) -> Vec<Value> {
    dict.iter()
        .map(|(enabled, name, value)| json!({ "name": name, "value": value, "enabled": enabled }))
        .collect()
}

/// The `auth:<mode>` block as the JSON export's `auth` object.
fn bru_auth(blocks: &[Block], mode: &str) -> Value {
    let d = |name: &str| dict(block(blocks, name));
    let mut auth = Map::new();
    auth.insert("mode".into(), json!(mode));
    match mode {
        "bearer" => {
            auth.insert("bearer".into(), json!({ "token": get(&d("auth:bearer"), "token") }));
        }
        "basic" => {
            let b = d("auth:basic");
            auth.insert(
                "basic".into(),
                json!({ "username": get(&b, "username"), "password": get(&b, "password") }),
            );
        }
        "apikey" => {
            let a = d("auth:apikey");
            auth.insert(
                "apikey".into(),
                json!({ "key": get(&a, "key"), "value": get(&a, "value"), "placement": get(&a, "placement") }),
            );
        }
        "oauth2" => {
            let o = d("auth:oauth2");
            auth.insert(
                "oauth2".into(),
                json!({
                    "grantType": get(&o, "grant_type"),
                    "accessTokenUrl": get(&o, "access_token_url"),
                    "clientId": get(&o, "client_id"),
                    "clientSecret": get(&o, "client_secret"),
                    "scope": get(&o, "scope"),
                    "username": get(&o, "username"),
                    "password": get(&o, "password"),
                    "credentialsPlacement": get(&o, "credentials_placement"),
                }),
            );
        }
        _ => {}
    }
    Value::Object(auth)
}

/// The `auth { mode: ... }` of a `folder.bru` / `collection.bru`.
fn container_auth(blocks: &[Block]) -> Option<Value> {
    let mode = get(&dict(block(blocks, "auth")), "mode");
    (!mode.is_empty() && mode != "inherit").then(|| bru_auth(blocks, &mode))
}

const METHODS: [&str; 9] = [
    "get", "post", "put", "patch", "delete", "options", "head", "connect", "trace",
];

/// A request `.bru` file as the JSON export's `request` object (`None` when it has no method block).
fn bru_request(blocks: &[Block], counter: &mut Counter) -> Option<Value> {
    let (method, info) = METHODS
        .iter()
        .find_map(|m| block(blocks, m).map(|b| (*m, dict(Some(b)))))?;

    if blocks.iter().any(|b| {
        b.name.starts_with("script:") || b.name.starts_with("vars:") || b.name == "tests" || b.name == "assert"
    }) {
        counter.warn("scripts, tests, assertions and request variables are ignored");
    }

    let mut params = Vec::new();
    for (kind, name) in [("query", "params:query"), ("path", "params:path")] {
        for mut row in rows_json(&dict(block(blocks, name))) {
            row["type"] = json!(kind);
            params.push(row);
        }
    }

    let multipart: Vec<Value> = dict(block(blocks, "body:multipart-form"))
        .iter()
        .map(|(enabled, name, value)| {
            let kind = if value.starts_with("@file(") { "file" } else { "text" };
            json!({ "name": name, "value": value, "enabled": enabled, "type": kind })
        })
        .collect();

    let body = json!({
        "mode": get(&info, "body"),
        "json": text_of(block(blocks, "body:json")),
        "text": text_of(block(blocks, "body:text")),
        "xml": text_of(block(blocks, "body:xml")),
        "formUrlEncoded": rows_json(&dict(block(blocks, "body:form-urlencoded"))),
        "multipartForm": multipart,
        "file": rows_json(&dict(block(blocks, "body:file"))),
    });

    let auth_mode = get(&info, "auth");
    Some(json!({
        "method": method,
        "url": get(&info, "url"),
        "headers": rows_json(&dict(block(blocks, "headers"))),
        "params": params,
        "body": body,
        "auth": bru_auth(blocks, if auth_mode.is_empty() { "none" } else { &auth_mode }),
    }))
}

/// `get users.bru` → `get users`.
fn file_stem(file_name: &str) -> String {
    let stem = file_name.strip_suffix(".bru").unwrap_or(file_name).trim();
    if stem.is_empty() {
        "Request".to_string()
    } else {
        stem.to_string()
    }
}

/// Adds a Bruno collection folder (or loose `.bru` files) to `tree` as a new collection.
pub fn import_dir(tree: &mut Tree, dir: &Dir) -> Result<Summary, String> {
    let mut counter = new_counter();
    let file = |name: &str| dir.files.iter().find(|(n, _)| n == name).map(|(_, c)| c.as_str());

    let config: Value = file(CONFIG)
        .and_then(|c| serde_json::from_str(c.trim_start_matches('\u{feff}')).ok())
        .unwrap_or(Value::Null);
    let collection_blocks = file(COLLECTION_FILE).map(parse_bru).unwrap_or_default();
    if !dict(block(&collection_blocks, "headers")).is_empty() {
        counter.warn("collection-level headers are ignored");
    }
    let collection_auth = container_auth(&collection_blocks);

    let entries = parse_dir(dir, collection_auth.as_ref(), true, &mut counter);

    // The first environment (by file name) becomes the collection's variables.
    let mut variables = Vec::new();
    if let Some(environments) = dir.dirs.iter().find(|d| d.name == ENVIRONMENTS) {
        if let Some((first, content)) = environments.files.first() {
            let blocks = parse_bru(content);
            for (enabled, key, value) in dict(block(&blocks, "vars")) {
                variables.push(KeyValue { enabled, key, value });
            }
            if let Some(secret) = block(&blocks, "vars:secret") {
                for line in &secret.lines {
                    let (enabled, name) = match line.trim().trim_end_matches(',').strip_prefix('~') {
                        Some(name) => (false, name.trim()),
                        None => (true, line.trim().trim_end_matches(',').trim()),
                    };
                    if !name.is_empty() {
                        variables.push(KeyValue {
                            enabled,
                            key: name.to_string(),
                            value: String::new(),
                        });
                    }
                }
            }
            if environments.files.len() > 1 {
                counter.warn(&format!("only the environment \"{}\" was imported", file_stem(first)));
            }
        }
    }

    let name = postman::text(config.get("name"));
    let name = if name.trim().is_empty() { dir.name.clone() } else { name };
    finish(tree, &name, "Bruno Import", entries, variables, counter)
}

fn parse_dir(dir: &Dir, inherited_auth: Option<&Value>, root: bool, counter: &mut Counter) -> Vec<Entry> {
    // Folders first, then requests, each in their `seq` order.
    let mut folders = Vec::new();
    let mut items = Vec::new();
    for sub in &dir.dirs {
        if root && sub.name == ENVIRONMENTS {
            continue;
        }
        let folder_blocks = sub
            .files
            .iter()
            .find(|(n, _)| n == FOLDER_FILE)
            .map(|(_, c)| parse_bru(c))
            .unwrap_or_default();
        let meta = dict(block(&folder_blocks, "meta"));
        let name = get(&meta, "name");
        let name = if name.is_empty() { sub.name.clone() } else { name };
        let own = container_auth(&folder_blocks);
        let children = parse_dir(sub, own.as_ref().or(inherited_auth), false, counter);
        if !children.is_empty() {
            folders.push(Sorted {
                seq: get(&meta, "seq").parse().unwrap_or(f64::MAX),
                name: name.clone(),
                entry: Entry::Folder(name, children),
            });
        }
    }
    for (file_name, content) in &dir.files {
        if [CONFIG, COLLECTION_FILE, FOLDER_FILE].contains(&file_name.as_str()) {
            continue;
        }
        let blocks = parse_bru(content);
        let meta = dict(block(&blocks, "meta"));
        match get(&meta, "type").as_str() {
            "graphql" => {
                counter.warn("GraphQL requests are skipped");
                continue;
            }
            "grpc" | "ws" => {
                counter.warn("gRPC and WebSocket requests are skipped");
                continue;
            }
            _ => {}
        }
        let Some(request) = bru_request(&blocks, counter) else {
            counter.warn(&format!("{file_name} is not a request"));
            continue;
        };
        let name = get(&meta, "name");
        let name = if name.is_empty() { file_stem(file_name) } else { name };
        counter.requests += 1;
        items.push(Sorted {
            seq: get(&meta, "seq").parse().unwrap_or(f64::MAX),
            name: name.clone(),
            entry: Entry::Request(name, parse_request(&request, inherited_auth, counter)),
        });
    }
    let mut out = sorted(folders);
    out.extend(sorted(items));
    out
}

// ───────────────────────────── JSON export ─────────────────────────────

/// Whether `text` is the JSON of Bruno's "Export collection".
pub fn detect_json(text: &str) -> bool {
    let Ok(root) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else {
        return false;
    };
    root.get("items").is_some_and(Value::is_array)
        && root.get("info").is_none()
        && (root.get("brunoConfig").is_some() || root.get("version").and_then(Value::as_str) == Some("1"))
}

/// Adds a Bruno JSON export to `tree` as a new collection.
pub fn import_json(tree: &mut Tree, text: &str) -> Result<Summary, String> {
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("not a valid JSON file ({e})."))?;
    let mut counter = new_counter();

    if !postman::items(root.pointer("/root/request").unwrap_or(&Value::Null), "headers").is_empty() {
        counter.warn("collection-level headers are ignored");
    }
    let collection_auth = root.pointer("/root/request/auth").filter(|a| has_mode(a));
    let entries = json_items(postman::items(&root, "items"), collection_auth, &mut counter);

    let mut variables = Vec::new();
    let environments = postman::items(&root, "environments");
    if let Some(first) = environments.first() {
        for var in postman::items(first, "variables") {
            let key = postman::text(var.get("name"));
            if !key.is_empty() {
                variables.push(KeyValue {
                    enabled: var.get("enabled").and_then(Value::as_bool).unwrap_or(true),
                    key,
                    value: postman::text(var.get("value")),
                });
            }
        }
        if environments.len() > 1 {
            counter.warn(&format!(
                "only the environment \"{}\" was imported",
                postman::text(first.get("name"))
            ));
        }
    }

    finish(tree, &postman::text(root.get("name")), "Bruno Import", entries, variables, counter)
}

/// An auth that is set (not `none`-less / `inherit`).
fn has_mode(auth: &Value) -> bool {
    let mode = auth.get("mode").and_then(Value::as_str).unwrap_or("");
    !mode.is_empty() && mode != "inherit"
}

fn json_items(items: &[Value], inherited_auth: Option<&Value>, counter: &mut Counter) -> Vec<Entry> {
    let mut out = Vec::new();
    for item in items {
        let name = postman::text(item.get("name")).trim().to_string();
        let seq = item.get("seq").and_then(Value::as_f64).unwrap_or(f64::MAX);
        match item.get("type").and_then(Value::as_str).unwrap_or("") {
            "folder" => {
                let own = item.pointer("/root/request/auth").filter(|a| has_mode(a));
                let children = json_items(postman::items(item, "items"), own.or(inherited_auth), counter);
                if !children.is_empty() {
                    let name = if name.is_empty() { "Folder".to_string() } else { name };
                    out.push(Sorted {
                        seq,
                        name: name.clone(),
                        entry: Entry::Folder(name, children),
                    });
                }
            }
            "http-request" | "http" => {
                let Some(request) = item.get("request") else { continue };
                if !postman::text(item.pointer("/request/script/req")).is_empty()
                    || !postman::text(item.pointer("/request/script/res")).is_empty()
                    || !postman::text(item.pointer("/request/tests")).is_empty()
                {
                    counter.warn("scripts, tests, assertions and request variables are ignored");
                }
                let name = if name.is_empty() { "Request".to_string() } else { name };
                counter.requests += 1;
                out.push(Sorted {
                    seq,
                    name: name.clone(),
                    entry: Entry::Request(name, parse_request(request, inherited_auth, counter)),
                });
            }
            "graphql-request" | "graphql" => counter.warn("GraphQL requests are skipped"),
            _ => {}
        }
    }
    sorted(out)
}

// ───────────────────────────── requests ─────────────────────────────

fn enabled(row: &Value) -> bool {
    row.get("enabled").and_then(Value::as_bool).unwrap_or(true)
}

fn kv(row: &Value) -> Option<KeyValue> {
    let key = postman::text(row.get("name"));
    if key.trim().is_empty() {
        return None;
    }
    Some(KeyValue {
        enabled: enabled(row),
        key,
        value: postman::text(row.get("value")),
    })
}

/// Replaces the `:name` path parameter in `url` by `value`.
pub(crate) fn fill_path_param(url: &str, name: &str, value: &str) -> String {
    let pattern = format!("/:{name}");
    let mut out = String::with_capacity(url.len());
    let mut rest = url;
    while let Some(at) = rest.find(&pattern) {
        let after = &rest[at + pattern.len()..];
        let ends = after.is_empty() || after.starts_with(['/', '?', '#', '.', ';']);
        out.push_str(&rest[..at]);
        if ends {
            out.push('/');
            out.push_str(value);
        } else {
            out.push_str(&pattern);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// A request in the JSON export's shape.
fn parse_request(value: &Value, inherited_auth: Option<&Value>, counter: &mut Counter) -> Request {
    let mut req = Request::default();
    req.params.clear();
    req.headers.clear();
    req.cookies.clear();
    req.form_data.clear();
    req.url_encoded.clear();

    req.method = postman::parse_method(&postman::text(value.get("method")), counter);

    let params = postman::items(value, "params");
    let kind = |p: &Value| postman::text(p.get("type"));
    let mut url = postman::text(value.get("url")).trim().to_string();
    for param in params.iter().filter(|p| kind(p) == "path") {
        let value = postman::text(param.get("value"));
        if !value.is_empty() {
            url = fill_path_param(&url, &postman::text(param.get("name")), &value);
        }
    }
    postman::set_url_from_string(&mut req, &url);
    // The list also has the disabled query params, which the URL leaves out.
    let query: Vec<KeyValue> = params
        .iter()
        .filter(|p| kind(p) == "query")
        .filter_map(kv)
        .collect();
    if !query.is_empty() {
        req.params = query;
    }

    req.headers.extend(postman::items(value, "headers").iter().filter_map(kv));

    if let Some(body) = value.get("body") {
        parse_body(&mut req, body, counter);
    }

    if let Some(auth) = value.get("auth").filter(|a| has_mode(a)).or(inherited_auth) {
        apply_auth(&mut req, auth, counter);
    }

    postman::finish_all(&mut req);
    req.sync_query();
    req
}

fn parse_body(req: &mut Request, body: &Value, counter: &mut Counter) {
    let text = |key: &str| postman::text(body.get(key));
    match postman::text(body.get("mode")).as_str() {
        "json" => {
            req.body_kind = BodyKind::Json;
            req.body_text = text("json");
        }
        "xml" => {
            req.body_kind = BodyKind::Xml;
            req.body_text = text("xml");
        }
        "text" | "sparql" => {
            req.body_kind = BodyKind::Text;
            req.body_text = text("text");
        }
        "formUrlEncoded" => {
            req.body_kind = BodyKind::UrlEncoded;
            req.url_encoded
                .extend(postman::items(body, "formUrlEncoded").iter().filter_map(kv));
        }
        "multipartForm" => {
            req.body_kind = BodyKind::FormData;
            for row in postman::items(body, "multipartForm") {
                if postman::text(row.get("type")) == "file" {
                    counter.warn("file uploads in form-data are skipped");
                } else if let Some(kv) = kv(row) {
                    req.form_data.push(kv);
                }
            }
        }
        "file" => {
            // `body:file { file: @file(path) @contentType(...) }`, or the export's list.
            let file = postman::items(body, "file")
                .iter()
                .find(|f| enabled(f))
                .map(|f| {
                    let v = postman::text(f.get("value").or(f.get("filePath")));
                    v.strip_prefix("@file(")
                        .and_then(|r| r.split_once(')'))
                        .map_or(v.clone(), |(path, _)| path.to_string())
                })
                .unwrap_or_default();
            req.body_kind = BodyKind::Binary;
            req.body_file = file;
        }
        "graphql" => counter.warn("GraphQL bodies are not supported"),
        _ => {}
    }
}

fn apply_auth(req: &mut Request, auth: &Value, counter: &mut Counter) {
    let mode = postman::text(auth.get("mode"));
    let field = |section: &str, key: &str| postman::text(auth.get(section).and_then(|s| s.get(key)));
    match mode.as_str() {
        "" | "none" | "inherit" => {}
        "bearer" => {
            req.auth_kind = AuthKind::Bearer;
            req.bearer_token = field("bearer", "token");
        }
        "basic" => {
            req.auth_kind = AuthKind::Basic;
            req.basic_user = field("basic", "username");
            req.basic_password = field("basic", "password");
        }
        "apikey" => {
            req.auth_kind = AuthKind::ApiKey;
            req.api_key_name = field("apikey", "key");
            req.api_key_value = field("apikey", "value");
            req.api_key_in = if field("apikey", "placement").eq_ignore_ascii_case("queryparams") {
                ApiKeyLocation::Query
            } else {
                ApiKeyLocation::Header
            };
        }
        "oauth2" => {
            let grant = field("oauth2", "grantType");
            if grant == "client_credentials" || grant == "password" {
                req.auth_kind = AuthKind::OAuth2;
                req.oauth_grant = if grant == "password" {
                    OAuthGrant::Password
                } else {
                    OAuthGrant::ClientCredentials
                };
                req.oauth_token_url = field("oauth2", "accessTokenUrl");
                req.oauth_client_id = field("oauth2", "clientId");
                req.oauth_client_secret = field("oauth2", "clientSecret");
                req.oauth_scope = field("oauth2", "scope");
                req.oauth_username = field("oauth2", "username");
                req.oauth_password = field("oauth2", "password");
                req.oauth_client_auth = if field("oauth2", "credentialsPlacement") == "body" {
                    OAuthClientAuth::Body
                } else {
                    OAuthClientAuth::BasicHeader
                };
            } else {
                counter.warn(&format!("OAuth 2.0 grant \"{grant}\" is not supported"));
            }
        }
        other => counter.warn(&format!("auth type \"{other}\" is not supported")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST_USERS: &str = "meta {
  name: List users
  type: http
  seq: 2
}

get {
  url: {{baseUrl}}/users/:org?page=1
  body: none
  auth: inherit
}

params:query {
  page: 1
  ~limit: 10
}

params:path {
  org: acme
}

headers {
  Accept: application/json
  ~X-Debug: 1
}

script:pre-request {
  console.log('hi')
}
";

    const CREATE_USER: &str = "meta {
  name: Create user
  type: http
  seq: 1
}

post {
  url: {{baseUrl}}/users
  body: json
  auth: basic
}

auth:basic {
  username: admin
  password: {{pass}}
}

body:json {
  {
    \"name\": \"Ana\",
    \"tags\": [\"a\"]
  }
}
";

    fn collection() -> Dir {
        Dir {
            name: "folder-name".into(),
            files: vec![
                ("bruno.json".into(), r#"{"version":"1","name":"My API","type":"collection"}"#.into()),
                (
                    "collection.bru".into(),
                    "auth {\n  mode: bearer\n}\n\nauth:bearer {\n  token: {{token}}\n}\n".into(),
                ),
                ("health.bru".into(), "meta {\n  name: Health\n  seq: 1\n}\n\nget {\n  url: https://x.test/health\n}\n".into()),
            ],
            dirs: vec![
                Dir {
                    name: "users".into(),
                    files: vec![
                        ("Create user.bru".into(), CREATE_USER.into()),
                        ("List users.bru".into(), LIST_USERS.into()),
                    ],
                    dirs: Vec::new(),
                },
                Dir {
                    name: "environments".into(),
                    files: vec![
                        ("Dev.bru".into(), "vars {\n  baseUrl: https://dev.x.test\n  ~old: 1\n}\nvars:secret [\n  token,\n  pass\n]\n".into()),
                        ("Prod.bru".into(), "vars {\n  baseUrl: https://x.test\n}\n".into()),
                    ],
                    dirs: Vec::new(),
                },
            ],
        }
    }

    #[test]
    fn imports_a_collection_folder() {
        let mut tree = Tree::new();
        let summary = import_dir(&mut tree, &collection()).unwrap();
        assert_eq!(summary.name, "My API");
        assert_eq!(summary.requests, 3);
        assert_eq!(summary.folders, 1);
        assert!(summary.warnings.iter().any(|w| w.contains("scripts")));
        assert!(summary.warnings.iter().any(|w| w.contains("Dev")));

        let collection = tree.get(summary.collection).unwrap();
        let keys: Vec<&str> = collection.variables.iter().map(|v| v.key.as_str()).collect();
        assert_eq!(keys, ["baseUrl", "old", "token", "pass", ""]);
        assert!(!collection.variables[1].enabled);

        let users = &collection.children[0];
        assert_eq!(users.name, "users");
        // Sorted by seq.
        assert_eq!(users.children[0].name, "Create user");
        let create = users.children[0].request().unwrap();
        assert_eq!(create.method, Method::Post);
        assert_eq!(create.body_kind, BodyKind::Json);
        assert!(create.body_text.starts_with("{\n  \"name\": \"Ana\""));
        assert_eq!(create.auth_kind, AuthKind::Basic);
        assert_eq!(create.basic_password, "{{pass}}");

        let list = users.children[1].request().unwrap();
        assert_eq!(list.url, "{{baseUrl}}/users/acme?page=1");
        assert_eq!(list.params.len(), 3); // page, ~limit, blank row
        assert!(!list.params[1].enabled);
        assert!(!list.headers[1].enabled);
        // Inherited from collection.bru.
        assert_eq!(list.auth_kind, AuthKind::Bearer);
        assert_eq!(list.bearer_token, "{{token}}");

        let health = collection.children[1].request().unwrap();
        assert_eq!(health.url, "https://x.test/health");
    }

    #[test]
    fn imports_the_json_export() {
        let text = r#"{
          "name": "Exported", "version": "1",
          "items": [
            {"type": "folder", "name": "F", "seq": 1,
             "root": {"request": {"auth": {"mode": "apikey", "apikey": {"key": "k", "value": "v", "placement": "queryparams"}}}},
             "items": [
               {"type": "http-request", "name": "R", "seq": 1,
                "request": {"url": "{{h}}/r/:id", "method": "PUT",
                  "params": [{"name": "id", "value": "9", "type": "path", "enabled": true}],
                  "headers": [{"name": "A", "value": "1", "enabled": false}],
                  "body": {"mode": "formUrlEncoded", "formUrlEncoded": [{"name": "x", "value": "y", "enabled": true}]},
                  "auth": {"mode": "inherit"}}}
             ]},
            {"type": "graphql-request", "name": "G"}
          ],
          "environments": [{"name": "Local", "variables": [{"name": "h", "value": "http://localhost", "enabled": true}]}]
        }"#;
        assert!(detect_json(text));
        assert!(!detect_json(r#"{"info": {}, "item": []}"#));

        let mut tree = Tree::new();
        let summary = import_json(&mut tree, text).unwrap();
        assert_eq!(summary.requests, 1);
        assert!(summary.warnings.iter().any(|w| w.contains("GraphQL")));
        let collection = tree.get(summary.collection).unwrap();
        assert_eq!(collection.variables[0].key, "h");
        let r = collection.children[0].children[0].request().unwrap();
        assert_eq!(r.method, Method::Put);
        assert_eq!(r.url, "{{h}}/r/9");
        assert!(!r.headers[0].enabled);
        assert_eq!(r.body_kind, BodyKind::UrlEncoded);
        assert_eq!(r.auth_kind, AuthKind::ApiKey);
        assert_eq!(r.api_key_in, ApiKeyLocation::Query);
    }

    #[test]
    fn fills_colon_path_params() {
        assert_eq!(fill_path_param("/a/:id/b/:idx", "id", "7"), "/a/7/b/:idx");
        assert_eq!(fill_path_param("/a/:id?x=1", "id", "7"), "/a/7?x=1");
    }
}
