//! Insomnia import: v4 exports (JSON or YAML, `"_type": "export"`) and the v5
//! YAML files of Insomnia 10+ (`type: collection.insomnia.rest/5.0`, or `spec.`…
//! for design documents, which hold a collection too).
//!
//! Each workspace becomes a collection; its base environment (plus the first
//! sub-environment) becomes the collection's variables. Insomnia's
//! `{{ _.name }}` variables become Oxide's `{{name}}`. What Oxide cannot
//! represent is skipped and reported back through [`Summary::warnings`].

use std::collections::HashMap;

use serde_json::Value;

use crate::apidog::{self, Entry};
use crate::model::*;
use crate::postman::{self, Counter, Summary};

/// Parses JSON, or YAML when it is not JSON.
fn parse_any(text: &str) -> Option<Value> {
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text)
        .ok()
        .or_else(|| serde_norway::from_str(text).ok())
}

fn is_v5(root: &Value) -> bool {
    root.get("type")
        .and_then(Value::as_str)
        .is_some_and(|t| t.contains(".insomnia.rest/"))
}

fn is_v4(root: &Value) -> bool {
    root.get("_type").and_then(Value::as_str) == Some("export")
        || root.get("__export_format").is_some()
}

/// Whether `text` is an Insomnia export.
pub fn detect(text: &str) -> bool {
    parse_any(text).is_some_and(|root| is_v4(&root) || is_v5(&root))
}

/// Adds every workspace of an Insomnia export to `tree`, one collection each.
pub fn import(tree: &mut Tree, text: &str) -> Result<Vec<Summary>, String> {
    let root = parse_any(text).ok_or("not a valid JSON or YAML file.")?;
    let collections = if is_v5(&root) {
        vec![parse_v5(&root)]
    } else if is_v4(&root) {
        parse_v4(&root)
    } else {
        return Err("this file is not an Insomnia export.".into());
    };

    let mut out = Vec::new();
    for parsed in collections {
        if parsed.counter.requests == 0 {
            continue;
        }
        out.push(add_collection(tree, parsed));
    }
    if out.is_empty() {
        return Err("the export has no HTTP requests.".into());
    }
    Ok(out)
}

/// A workspace, parsed but not yet in the tree.
struct Parsed {
    name: String,
    entries: Vec<Entry>,
    variables: Vec<KeyValue>,
    counter: Counter,
}

fn new_counter() -> Counter {
    Counter {
        requests: 0,
        folders: 0,
        warnings: Vec::new(),
    }
}

fn add_collection(tree: &mut Tree, parsed: Parsed) -> Summary {
    let Parsed {
        name,
        entries,
        mut variables,
        mut counter,
    } = parsed;
    let name = if name.trim().is_empty() {
        "Insomnia Import".to_string()
    } else {
        name.trim().to_string()
    };
    let collection = tree.add_collection();
    apidog::add_to_tree(tree, collection, entries, &mut counter);
    if !variables.last().is_some_and(KeyValue::is_blank) {
        variables.push(KeyValue::empty());
    }
    if let Some(node) = tree.get_mut(collection) {
        node.name = name.clone();
        node.variables = variables;
        node.expanded = true;
        postman::collapse_folders(&mut node.children);
    }
    Summary {
        collection,
        name,
        requests: counter.requests,
        folders: counter.folders,
        warnings: counter.warnings,
    }
}

// ───────────────────────────── v4 ─────────────────────────────

fn parse_v4(root: &Value) -> Vec<Parsed> {
    let resources = postman::items(root, "resources");
    let mut children: HashMap<&str, Vec<&Value>> = HashMap::new();
    for resource in resources {
        let parent = resource.get("parentId").and_then(Value::as_str).unwrap_or("");
        children.entry(parent).or_default().push(resource);
    }
    for list in children.values_mut() {
        list.sort_by(|a, b| sort_key(a).total_cmp(&sort_key(b)));
    }

    let kind = |r: &Value| r.get("_type").and_then(Value::as_str).unwrap_or("").to_string();
    let id = |r: &Value| r.get("_id").and_then(Value::as_str).unwrap_or("").to_string();

    let workspaces: Vec<&Value> = resources.iter().filter(|r| kind(r) == "workspace").collect();
    let mut out = Vec::new();
    if workspaces.is_empty() {
        // A partial export: everything whose parent is not in the file goes in one collection.
        let known: std::collections::HashSet<String> = resources.iter().map(id).collect();
        let mut counter = new_counter();
        let mut entries = Vec::new();
        for (parent, _) in children.iter().filter(|(p, _)| !known.contains(**p)) {
            entries.extend(v4_entries(&children, parent, None, &mut counter));
        }
        out.push(Parsed {
            name: String::new(),
            entries,
            variables: Vec::new(),
            counter,
        });
        return out;
    }

    for workspace in workspaces {
        let ws_id = id(workspace);
        let mut counter = new_counter();
        let entries = v4_entries(&children, &ws_id, None, &mut counter);

        // The base environment and, on top of it, its first sub-environment.
        let mut data = Vec::new();
        let environments = children.get(ws_id.as_str()).cloned().unwrap_or_default();
        if let Some(base) = environments.iter().find(|r| kind(r) == "environment") {
            if let Some(d) = base.get("data") {
                data.push(d.clone());
            }
            let subs: Vec<&&Value> = children
                .get(id(base).as_str())
                .map(|l| l.iter().filter(|r| kind(r) == "environment").collect())
                .unwrap_or_default();
            if let Some(first) = subs.first() {
                if let Some(d) = first.get("data") {
                    data.push(d.clone());
                }
                if subs.len() > 1 {
                    counter.warn(&format!(
                        "only the environment \"{}\" was imported",
                        postman::text(first.get("name"))
                    ));
                }
            }
        }

        out.push(Parsed {
            name: postman::text(workspace.get("name")),
            entries,
            variables: variables(&data),
            counter,
        });
    }
    out
}

fn sort_key(resource: &Value) -> f64 {
    resource
        .get("metaSortKey")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

fn v4_entries(
    children: &HashMap<&str, Vec<&Value>>,
    parent: &str,
    inherited_auth: Option<&Value>,
    counter: &mut Counter,
) -> Vec<Entry> {
    let mut out = Vec::new();
    for resource in children.get(parent).map(Vec::as_slice).unwrap_or(&[]) {
        let name = postman::text(resource.get("name")).trim().to_string();
        match resource.get("_type").and_then(Value::as_str).unwrap_or("") {
            "request_group" => {
                let id = resource.get("_id").and_then(Value::as_str).unwrap_or("");
                let auth = own_auth(resource).or(inherited_auth);
                let entries = v4_entries(children, id, auth, counter);
                out.push(Entry::Folder(or(name, "Folder"), entries));
            }
            "request" => {
                counter.requests += 1;
                let request = parse_request(resource, inherited_auth, counter);
                out.push(Entry::Request(or(name, "Request"), request));
            }
            "grpc_request" => counter.warn("gRPC requests are skipped"),
            "websocket_request" | "websocket_payload" => counter.warn("WebSocket requests are skipped"),
            _ => {}
        }
    }
    out
}

// ───────────────────────────── v5 ─────────────────────────────

fn parse_v5(root: &Value) -> Parsed {
    let mut counter = new_counter();
    let entries = v5_entries(postman::items(root, "collection"), None, &mut counter);

    let mut data = Vec::new();
    if let Some(environments) = root.get("environments") {
        if let Some(d) = environments.get("data") {
            data.push(d.clone());
        }
        let subs = postman::items(environments, "subEnvironments");
        if let Some(first) = subs.first() {
            if let Some(d) = first.get("data") {
                data.push(d.clone());
            }
            if subs.len() > 1 {
                counter.warn(&format!(
                    "only the environment \"{}\" was imported",
                    postman::text(first.get("name"))
                ));
            }
        }
    }

    Parsed {
        name: postman::text(root.get("name")),
        entries,
        variables: variables(&data),
        counter,
    }
}

fn v5_entries(items: &[Value], inherited_auth: Option<&Value>, counter: &mut Counter) -> Vec<Entry> {
    let mut sorted: Vec<&Value> = items.iter().collect();
    sorted.sort_by(|a, b| {
        let key = |v: &Value| v.pointer("/meta/sortKey").and_then(Value::as_f64).unwrap_or(0.0);
        key(a).total_cmp(&key(b))
    });

    let mut out = Vec::new();
    for item in sorted {
        let name = postman::text(item.get("name")).trim().to_string();
        if let Some(children) = item.get("children").and_then(Value::as_array) {
            let auth = own_auth(item).or(inherited_auth);
            let entries = v5_entries(children, auth, counter);
            out.push(Entry::Folder(or(name, "Folder"), entries));
        } else if item.get("url").is_some() || item.get("method").is_some() {
            if item.get("protoFileId").is_some() || item.get("protoMethodName").is_some() {
                counter.warn("gRPC requests are skipped");
                continue;
            }
            counter.requests += 1;
            out.push(Entry::Request(or(name, "Request"), parse_request(item, inherited_auth, counter)));
        }
    }
    out
}

// ───────────────────────────── requests ─────────────────────────────

fn or(name: String, fallback: &str) -> String {
    if name.is_empty() {
        fallback.to_string()
    } else {
        name
    }
}

/// The auth set on a request or folder itself (`None` = inherit from the parent).
fn own_auth(value: &Value) -> Option<&Value> {
    let auth = value.get("authentication")?;
    let kind = auth.get("type").and_then(Value::as_str).unwrap_or("");
    (!kind.is_empty() && kind != "inherit").then_some(auth)
}

/// `{{ _.name }}` / `{{name}}` → `{{name}}`. Template tags (`{% ... %}`) are kept as typed.
pub(crate) fn convert_vars(text: &str, counter: &mut Counter) -> String {
    if text.contains("{%") {
        counter.warn("template tags ({% ... %}) are not supported");
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(len) = rest[start + 2..].find("}}") else {
            break;
        };
        let inner = rest[start + 2..start + 2 + len].trim();
        let inner = inner.strip_prefix("_.").unwrap_or(inner).trim();
        out.push_str(&rest[..start]);
        out.push_str("{{");
        out.push_str(inner);
        out.push_str("}}");
        rest = &rest[start + 2 + len + 2..];
    }
    out.push_str(rest);
    out
}

/// A `{ name, value, disabled }` row; rows without a name are dropped.
fn row(value: &Value, counter: &mut Counter) -> Option<KeyValue> {
    let key = convert_vars(&postman::text(value.get("name")), counter);
    if key.trim().is_empty() {
        return None;
    }
    Some(KeyValue {
        enabled: !value.get("disabled").and_then(Value::as_bool).unwrap_or(false),
        key,
        value: convert_vars(&postman::text(value.get("value")), counter),
    })
}

fn rows(value: &Value, key: &str, counter: &mut Counter) -> Vec<KeyValue> {
    postman::items(value, key)
        .iter()
        .filter_map(|r| row(r, counter))
        .collect()
}

fn parse_request(value: &Value, inherited_auth: Option<&Value>, counter: &mut Counter) -> Request {
    let mut req = Request::default();
    req.params.clear();
    req.headers.clear();
    req.cookies.clear();
    req.form_data.clear();
    req.url_encoded.clear();

    if let Some(method) = value.get("method").and_then(Value::as_str) {
        req.method = postman::parse_method(method, counter);
    }

    let mut url = convert_vars(&postman::text(value.get("url")), counter);
    for param in postman::items(value, "pathParameters") {
        let name = postman::text(param.get("name"));
        let param_value = convert_vars(&postman::text(param.get("value")), counter);
        if !name.is_empty() && !param_value.is_empty() {
            url = crate::bruno::fill_path_param(&url, &name, &param_value);
        }
    }
    postman::set_url_from_string(&mut req, url.trim());
    req.params.extend(rows(value, "parameters", counter));
    req.headers.extend(rows(value, "headers", counter));

    if let Some(body) = value.get("body").filter(|b| b.is_object()) {
        parse_body(&mut req, body, counter);
    }

    if let Some(auth) = own_auth(value).or(inherited_auth) {
        apply_auth(&mut req, auth, counter);
    }

    postman::finish_all(&mut req);
    req.sync_query();
    req
}

fn parse_body(req: &mut Request, body: &Value, counter: &mut Counter) {
    let mime = postman::text(body.get("mimeType")).to_ascii_lowercase();
    let text = convert_vars(&postman::text(body.get("text")), counter);
    match mime.as_str() {
        "" => {
            if !text.is_empty() {
                req.body_kind = BodyKind::Text;
                req.body_text = text;
            }
        }
        m if m.contains("graphql") => counter.warn("GraphQL bodies are not supported"),
        m if m.contains("json") => {
            req.body_kind = BodyKind::Json;
            req.body_text = text;
        }
        m if m.contains("xml") => {
            req.body_kind = BodyKind::Xml;
            req.body_text = text;
        }
        "application/x-www-form-urlencoded" => {
            req.body_kind = BodyKind::UrlEncoded;
            req.url_encoded.extend(rows(body, "params", counter));
        }
        "multipart/form-data" => {
            req.body_kind = BodyKind::FormData;
            for param in postman::items(body, "params") {
                if param.get("type").and_then(Value::as_str) == Some("file") {
                    counter.warn("file uploads in form-data are skipped");
                } else if let Some(kv) = row(param, counter) {
                    req.form_data.push(kv);
                }
            }
        }
        "application/octet-stream" => {
            req.body_kind = BodyKind::Binary;
            req.body_file = postman::text(body.get("fileName"));
        }
        _ => {
            req.body_kind = BodyKind::Text;
            req.body_text = text;
        }
    }
}

fn apply_auth(req: &mut Request, auth: &Value, counter: &mut Counter) {
    if auth.get("disabled").and_then(Value::as_bool).unwrap_or(false) {
        return;
    }
    let mut field = |key: &str| convert_vars(&postman::text(auth.get(key)), counter);
    match auth.get("type").and_then(Value::as_str).unwrap_or("") {
        "" | "none" | "inherit" => {}
        "bearer" => {
            let prefix = field("prefix");
            let token = field("token");
            if prefix.trim().is_empty() || prefix.trim().eq_ignore_ascii_case("bearer") {
                req.auth_kind = AuthKind::Bearer;
                req.bearer_token = token;
            } else {
                // A custom prefix: send it as a header, which says exactly the same thing.
                req.headers.push(KeyValue {
                    enabled: true,
                    key: "Authorization".into(),
                    value: format!("{} {token}", prefix.trim()),
                });
            }
        }
        "basic" => {
            req.auth_kind = AuthKind::Basic;
            req.basic_user = field("username");
            req.basic_password = field("password");
        }
        "apikey" => {
            let key = field("key");
            let value = field("value");
            match postman::text(auth.get("addTo")).as_str() {
                "cookie" => req.cookies.push(KeyValue {
                    enabled: true,
                    key,
                    value,
                }),
                place => {
                    req.auth_kind = AuthKind::ApiKey;
                    req.api_key_name = key;
                    req.api_key_value = value;
                    req.api_key_in = if place == "queryParams" {
                        ApiKeyLocation::Query
                    } else {
                        ApiKeyLocation::Header
                    };
                }
            }
        }
        "oauth2" => {
            let grant = postman::text(auth.get("grantType"));
            if grant == "client_credentials" || grant == "password" {
                req.auth_kind = AuthKind::OAuth2;
                req.oauth_grant = if grant == "password" {
                    OAuthGrant::Password
                } else {
                    OAuthGrant::ClientCredentials
                };
                req.oauth_token_url = field("accessTokenUrl");
                req.oauth_client_id = field("clientId");
                req.oauth_client_secret = field("clientSecret");
                req.oauth_scope = field("scope");
                req.oauth_username = field("username");
                req.oauth_password = field("password");
                req.oauth_client_auth = if auth.get("credentialsInBody").and_then(Value::as_bool) == Some(true) {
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

/// Environment data (later ones win) as variables; nested objects become `a.b`.
fn variables(data: &[Value]) -> Vec<KeyValue> {
    fn flatten(prefix: &str, value: &Value, out: &mut Vec<KeyValue>) {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    let name = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    flatten(&name, value, out);
                }
            }
            other => {
                let text = match other {
                    Value::Array(_) => other.to_string(),
                    _ => postman::text(Some(other)),
                };
                match out.iter_mut().find(|kv| kv.key == prefix) {
                    Some(kv) => kv.value = text,
                    None => out.push(KeyValue {
                        enabled: true,
                        key: prefix.to_string(),
                        value: text,
                    }),
                }
            }
        }
    }
    let mut out = Vec::new();
    for d in data {
        if d.is_object() {
            flatten("", d, &mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const V4: &str = r#"{
      "_type": "export", "__export_format": 4,
      "resources": [
        {"_id": "wrk_1", "_type": "workspace", "parentId": null, "name": "Shop API"},
        {"_id": "env_1", "_type": "environment", "parentId": "wrk_1", "data": {"base": "https://x.test", "auth": {"token": "t0"}}},
        {"_id": "env_2", "_type": "environment", "parentId": "env_1", "name": "Dev", "data": {"base": "https://dev.x.test"}},
        {"_id": "fld_1", "_type": "request_group", "parentId": "wrk_1", "name": "Users",
         "authentication": {"type": "bearer", "token": "{{ _.auth.token }}"}},
        {"_id": "req_2", "_type": "request", "parentId": "fld_1", "name": "Create", "metaSortKey": 2,
         "method": "POST", "url": "{{ _.base }}/users?x=1",
         "parameters": [{"name": "page", "value": "2"}, {"name": "off", "value": "1", "disabled": true}],
         "headers": [{"name": "X-Id", "value": "7"}],
         "body": {"mimeType": "application/json", "text": "{\"a\": 1}"},
         "authentication": {}},
        {"_id": "req_1", "_type": "request", "parentId": "fld_1", "name": "List", "metaSortKey": 1,
         "method": "GET", "url": "{{base}}/users",
         "authentication": {"type": "basic", "username": "u", "password": "p"}},
        {"_id": "req_3", "_type": "request", "parentId": "wrk_1", "name": "Form",
         "method": "PUT", "url": "https://x.test/f",
         "body": {"mimeType": "multipart/form-data", "params": [{"name": "a", "value": "1"}, {"name": "f", "type": "file", "fileName": "/x"}]}},
        {"_id": "grpc_1", "_type": "grpc_request", "parentId": "wrk_1", "name": "g"}
      ]
    }"#;

    #[test]
    fn detects_insomnia() {
        assert!(detect(V4));
        assert!(detect("type: collection.insomnia.rest/5.0\nname: x\n"));
        assert!(!detect(r#"{"info": {}, "item": []}"#));
        assert!(!detect("method: get\nurl: x\n"));
    }

    #[test]
    fn imports_a_v4_export() {
        let mut tree = Tree::new();
        let summaries = import(&mut tree, V4).unwrap();
        assert_eq!(summaries.len(), 1);
        let summary = &summaries[0];
        assert_eq!(summary.name, "Shop API");
        assert_eq!(summary.requests, 3);
        assert_eq!(summary.folders, 1);
        assert!(summary.warnings.iter().any(|w| w.contains("gRPC")));
        assert!(summary.warnings.iter().any(|w| w.contains("file uploads")));

        let collection = tree.get(summary.collection).unwrap();
        let var = |k: &str| collection.variables.iter().find(|v| v.key == k).map(|v| v.value.clone());
        assert_eq!(var("base").as_deref(), Some("https://dev.x.test"));
        assert_eq!(var("auth.token").as_deref(), Some("t0"));

        let users = &collection.children[0];
        assert_eq!(users.name, "Users");
        assert_eq!(users.children[0].name, "List");
        let list = users.children[0].request().unwrap();
        assert_eq!(list.auth_kind, AuthKind::Basic);

        let create = users.children[1].request().unwrap();
        assert_eq!(create.method, Method::Post);
        assert_eq!(create.url, "{{base}}/users?x=1&page=2");
        assert!(!create.params.iter().find(|p| p.key == "off").unwrap().enabled);
        assert_eq!(create.headers[0].key, "X-Id");
        assert_eq!(create.body_kind, BodyKind::Json);
        // Inherited from the folder.
        assert_eq!(create.auth_kind, AuthKind::Bearer);
        assert_eq!(create.bearer_token, "{{auth.token}}");

        let form = collection.children[1].request().unwrap();
        assert_eq!(form.body_kind, BodyKind::FormData);
        assert_eq!(form.form_data[0].key, "a");
    }

    #[test]
    fn imports_a_v5_collection() {
        let yaml = r#"type: collection.insomnia.rest/5.0
name: Demo
collection:
  - name: Folder
    children:
      - url: "{{ _.host }}/a"
        name: A
        method: DELETE
        headers:
          - name: X
            value: "1"
  - url: https://x.test/b/:id
    pathParameters:
      - name: id
        value: "5"
    name: B
    method: POST
    body:
      mimeType: application/x-www-form-urlencoded
      params:
        - name: k
          value: v
    authentication:
      type: apikey
      key: api_key
      value: secret
      addTo: queryParams
environments:
  name: Base Environment
  data:
    host: https://x.test
"#;
        let mut tree = Tree::new();
        let summaries = import(&mut tree, yaml).unwrap();
        let collection = tree.get(summaries[0].collection).unwrap();
        assert_eq!(collection.name, "Demo");
        assert_eq!(collection.variables[0].key, "host");
        let a = collection.children[0].children[0].request().unwrap();
        assert_eq!(a.method, Method::Delete);
        assert_eq!(a.url, "{{host}}/a");
        let b = collection.children[1].request().unwrap();
        assert_eq!(b.url, "https://x.test/b/5");
        assert_eq!(b.body_kind, BodyKind::UrlEncoded);
        assert_eq!(b.url_encoded[0].key, "k");
        assert_eq!(b.auth_kind, AuthKind::ApiKey);
        assert_eq!(b.api_key_in, ApiKeyLocation::Query);
    }

    #[test]
    fn converts_variables() {
        let mut c = new_counter();
        assert_eq!(convert_vars("{{ _.a }}/{{b}}/{{ _.c.d }}", &mut c), "{{a}}/{{b}}/{{c.d}}");
        assert_eq!(convert_vars("no vars {{ open", &mut c), "no vars {{ open");
    }
}
