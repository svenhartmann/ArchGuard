class Repo {
    object All(IDbConnection conn) => conn.Query("SELECT * FROM orders WHERE id = 1");
}
