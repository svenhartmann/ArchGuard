import org.springframework.jdbc.core.JdbcTemplate; class R {
    @Update(value = {"UPDATE a", "SET x = 1"})
    fun a()
    fun b() { val x = listOf(1)[0]; val y = arrayOf("SELECT * FROM t")[0] }
}
