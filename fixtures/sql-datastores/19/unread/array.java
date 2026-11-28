interface M {
    @Select({"SELECT * FROM a", "WHERE x = " + x})
    A find();
}
