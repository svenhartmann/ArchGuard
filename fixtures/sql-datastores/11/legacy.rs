#[macro_use]
extern crate diesel;

table! {
    /// Items.
    items {
        id -> Integer,
    }
}

mod inner {
    table! { Sales.Lines (id) { id -> Integer, } }
}
