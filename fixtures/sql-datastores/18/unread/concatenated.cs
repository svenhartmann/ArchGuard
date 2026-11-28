class A {
    object Q(string t) =>
        conn.Query("SELECT * FROM " +
        t + " WHERE id = 1");
}
