//! Hard JSON response-size budget enforcement for MCP tool replies.

use serde_json::{Value, json};

fn size_of(value: &Value) -> usize {
    serde_json::to_string(value)
        .expect("JSON values always serialize")
        .len()
}

/// Shrink `doc` in place so its compact JSON serialization fits within `max_bytes`.
pub(crate) fn enforce(doc: &mut Value, max_bytes: usize) {
    if size_of(doc) <= max_bytes {
        return;
    }
    if let Value::Object(map) = doc {
        map.insert("truncated".to_string(), json!(true));
    }
    if let Value::Array(items) = doc {
        shrink_array_root(items, max_bytes);
        return;
    }
    while size_of(doc) > max_bytes {
        let Some(key) = next_array_key(doc) else {
            break;
        };
        shrink_object_array(doc, &key, max_bytes);
    }
    if size_of(doc) > max_bytes {
        shrink_largest_string(doc, max_bytes);
    }
}

fn shrink_array_root(items: &mut Vec<Value>, max_bytes: usize) {
    let full = std::mem::take(items);
    let (mut lo, mut hi) = (0usize, full.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if size_of(&Value::Array(full[..mid].to_vec())) <= max_bytes {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    *items = full[..lo].to_vec();
}

fn next_array_key(doc: &Value) -> Option<String> {
    let Value::Object(map) = doc else {
        return None;
    };
    if matches!(map.get("rows"), Some(Value::Array(a)) if !a.is_empty()) {
        return Some("rows".to_string());
    }
    let non_column = map
        .iter()
        .filter(|(k, v)| *k != "columns" && matches!(v, Value::Array(a) if !a.is_empty()))
        .max_by_key(|(_, v)| size_of(v))
        .map(|(k, _)| k.clone());
    non_column.or_else(|| {
        map.iter()
            .find_map(|(k, v)| matches!(v, Value::Array(a) if !a.is_empty()).then(|| k.clone()))
    })
}

fn shrink_object_array(doc: &mut Value, key: &str, max_bytes: usize) {
    let full: Vec<Value> = match doc {
        Value::Object(map) => map
            .get_mut(key)
            .and_then(Value::as_array_mut)
            .map(std::mem::take)
            .unwrap_or_default(),
        _ => return,
    };
    let (mut lo, mut hi) = (0usize, full.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if let Value::Object(map) = doc
            && let Some(slot) = map.get_mut(key)
        {
            *slot = Value::Array(full[..mid].to_vec());
        }
        if size_of(doc) <= max_bytes {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if let Value::Object(map) = doc
        && let Some(slot) = map.get_mut(key)
    {
        *slot = Value::Array(full[..lo].to_vec());
    }
}

fn shrink_largest_string(doc: &mut Value, max_bytes: usize) {
    for _ in 0..8 {
        if size_of(doc) <= max_bytes {
            return;
        }
        let Some((outer, inner)) = find_largest_string_path(doc) else {
            return;
        };
        let orig = extract_string_clone(doc, &outer, inner.as_deref());
        let (mut lo, mut hi) = (0usize, orig.len());
        while lo < hi {
            let mut mid = (lo + hi).div_ceil(2);
            while mid > lo && !orig.is_char_boundary(mid) {
                mid -= 1;
            }
            if mid == lo {
                break;
            }
            set_string(doc, &outer, inner.as_deref(), format!("{}…", &orig[..mid]));
            if size_of(doc) <= max_bytes {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        set_string(doc, &outer, inner.as_deref(), format!("{}…", &orig[..lo]));
    }
}

fn find_largest_string_path(doc: &Value) -> Option<(String, Option<String>)> {
    let Value::Object(map) = doc else {
        return None;
    };
    let mut best: Option<(usize, String, Option<String>)> = None;
    for (k, v) in map {
        if let Value::String(s) = v
            && s.len() > 32
            && best.as_ref().is_none_or(|b| s.len() > b.0)
        {
            best = Some((s.len(), k.clone(), None));
        } else if let Value::Object(sub) = v {
            for (sk, sv) in sub {
                if let Value::String(s) = sv
                    && s.len() > 32
                    && best.as_ref().is_none_or(|b| s.len() > b.0)
                {
                    best = Some((s.len(), k.clone(), Some(sk.clone())));
                }
            }
        }
    }
    best.map(|(_, k, sk)| (k, sk))
}

fn extract_string_clone(doc: &Value, outer: &str, inner: Option<&str>) -> String {
    match (doc.get(outer), inner) {
        (Some(Value::String(s)), None) => s.clone(),
        (Some(Value::Object(sub)), Some(sk)) => sub
            .get(sk)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
    }
}

fn set_string(doc: &mut Value, outer: &str, inner: Option<&str>, val: String) {
    match (doc.get_mut(outer), inner) {
        (Some(slot @ Value::String(_)), None) => *slot = Value::String(val),
        (Some(Value::Object(sub)), Some(sk)) => {
            if let Some(slot @ Value::String(_)) = sub.get_mut(sk) {
                *slot = Value::String(val);
            }
        }
        _ => {}
    }
}
