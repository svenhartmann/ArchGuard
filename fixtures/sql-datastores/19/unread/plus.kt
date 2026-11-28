class A {
    fun f() {
        jdbc.query("""
            SELECT * FROM a WHERE x = 
            """.trimIndent() + x, m)
    }
}
