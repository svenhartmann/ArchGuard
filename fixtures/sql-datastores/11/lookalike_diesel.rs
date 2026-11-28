use diesel::prelude::*;

/// table! { ghost (id) { id -> Int4, } }
// table! { ghost2 (id) { id -> Int4, } }
/* /* nested */ table! { ghost3 (id) { id -> Int4, } } */
const S: &str = "table! { ghost4 (id) { id -> Int4, } }";
const R: &str = r#"diesel::table! { ghost5 (id) { } }"#;

my_table! { ghost6 (id) { id -> Int4, } }
other::table! { ghost7 (id) { id -> Int4, } }

struct table;
fn f(table: i32) -> bool { table != 3 }
