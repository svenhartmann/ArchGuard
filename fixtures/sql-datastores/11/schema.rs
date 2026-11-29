// @generated automatically by Diesel CLI.

diesel::table! {
    posts (id) {
        id -> Int4,
        title -> Varchar,
    }
}

diesel::table! {
    use diesel::sql_types::*;

    #[sql_name = "user_accounts"]
    users (id) {
        id -> Int4,
        name -> Varchar,
    }
}

diesel::table! {
    sales.invoices (id) {
        id -> Int4,
    }
}

diesel::joinable!(posts -> users (id));

diesel::allow_tables_to_appear_in_same_query!(
    posts,
    users,
);
